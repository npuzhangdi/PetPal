use crate::{
    pictures,
    state::{Config, Password, Result},
    win::*,
    work::{self, Job},
};
use std::{
    path::PathBuf,
    ptr::{null, null_mut},
    rc::Rc,
    time::{Duration, Instant},
};

const CHALLENGE: &str = "按 Esc 收起，隐私屏继续保持开启";
fn retry(until: Instant) -> String {
    let duration = until.saturating_duration_since(Instant::now());
    format!(
        "密码错误，{} 秒后可重试",
        duration.as_millis().div_ceil(1000)
    )
}
fn active(until: Option<Instant>) -> bool {
    until.is_some_and(|time| Instant::now() < time)
}
fn delay(failures: u64) -> Instant {
    Instant::now() + Duration::from_secs(failures.min(10))
}
enum Check {
    Accepted(Option<Password>),
    Wrong,
    Invalid(&'static str),
}

pub struct Auth {
    pub window: Window,
    pub owner: HWND,
    theme: usize,
    heading: String,
    fields: Vec<HWND>,
    has_password: bool,
    edit_password: bool,
    hint: HWND,
    cancel: HWND,
    yes: HWND,
    failures: u64,
    until: Option<Instant>,
    job: Job<Check>,
    cancelled: bool,
}

impl Auth {
    pub fn new(config: &Config, owner: HWND, title: &str, edit: bool) -> Result<Self> {
        let has_password = config.values.password.exists();
        let edit_password = edit || !has_password;
        let window = Window::new(
            "PetPal.Password",
            &format!("PetPal · {title}"),
            WS_POPUP | WS_CLIPCHILDREN,
            WS_EX_TOPMOST | WS_EX_CONTROLPARENT,
            380,
            200,
            owner,
        )?;
        let theme = config.values.theme;
        window.themed(theme, None, false);
        let heading = if !has_password {
            "设置隐私密码"
        } else if edit {
            "修改密码"
        } else {
            title
        }
        .to_owned();
        let mut fields = Vec::new();
        if has_password {
            fields.push(window.edit(
                if edit_password {
                    "当前密码"
                } else {
                    "输入隐私密码"
                },
                101,
            ));
        }
        if edit_password {
            fields.push(window.edit("新密码（4–128 个字符）", 102));
            fields.push(window.edit("再次输入新密码", 103));
        }
        let hint = window.label(if edit_password {
            "密码仅保存在本机，忘记后无法找回。"
        } else {
            "验证后继续"
        });
        let cancel = window.button("取消", IDCANCEL as u16);
        let yes = window.button(
            if edit_password {
                "保存密码"
            } else {
                "验证"
            },
            IDOK as u16,
        );
        let result = Self {
            window,
            owner,
            theme,
            heading,
            fields,
            has_password,
            edit_password,
            hint,
            cancel,
            yes,
            failures: 0,
            until: None,
            job: None,
            cancelled: false,
        };
        result
            .window
            .center(380, 166 + 44 * result.fields.len() as i32, owner);
        result.layout(false);
        if !owner.is_null() {
            enabled(owner, false);
        }
        result.window.show();
        focus(result.fields[0]);
        Ok(result)
    }

    fn layout(&self, dpi: bool) {
        if dpi {
            self.window.themed(self.theme, None, false);
        }
        self.window.round();
        let mut y = 58;
        for &field in &self.fields {
            self.window.place(field, BoxAt(24, y, 332, 30));
            y += 44;
        }
        self.window.place(self.hint, BoxAt(24, y, 332, 33));
        self.window.place(self.cancel, BoxAt(24, y + 46, 159, 34));
        self.window.place(self.yes, BoxAt(197, y + 46, 159, 34));
        self.window.shapes(vec![Shape::Text(
            BoxAt(24, 20, 332, 29),
            self.heading.clone(),
            THEMES[self.theme].fg,
            20,
            true,
            false,
        )]);
    }

    fn busy(&self, value: bool) {
        for &field in &self.fields {
            set_read_only(field, value);
        }
        enabled(self.cancel, !value);
        enabled(self.yes, !value && !active(self.until));
    }

    fn submit(&mut self, pw: Password) {
        if self.job.is_some() || active(self.until) {
            return;
        }
        let old = self.has_password.then(|| text(self.fields[0]));
        let fields = self.edit_password.then(|| {
            let first = usize::from(self.has_password);
            (text(self.fields[first]), text(self.fields[first + 1]))
        });
        self.job = work::start(move || {
            if let Some(current) = old
                && !pw.verify(&current)?
            {
                return Ok(Check::Wrong);
            }
            let Some((next, confirmation)) = fields else {
                return Ok(Check::Accepted(None));
            };
            if !(4..=128).contains(&next.chars().count()) {
                return Ok(Check::Invalid("密码须为 4–128 个字符"));
            }
            if next != confirmation {
                return Ok(Check::Invalid("两次新密码不一致"));
            }
            Ok(Check::Accepted(Some(Password::create(&next)?)))
        });
        self.busy(true);
        set_text(self.hint, "正在处理密码…");
    }

    pub fn input(&mut self, event: Event, config: &Config) {
        match event.msg {
            WM_DPICHANGED => self.layout(true),
            WM_CLOSE => {
                if self.job.is_none() {
                    self.cancelled = true;
                }
            }
            WM_COMMAND => match low(event.w) as i32 {
                IDOK => self.submit(config.values.password.clone()),
                IDCANCEL => {
                    if self.job.is_none() {
                        self.cancelled = true;
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }

    pub fn tick(&mut self, config: &mut Config) -> Option<bool> {
        if self.cancelled {
            return Some(false);
        }
        if let Some(answer) = work::poll(&mut self.job) {
            if matches!(&answer, Ok(Check::Wrong)) {
                self.failures += 1;
                self.until = Some(delay(self.failures));
            }
            self.busy(false);
            match answer {
                Ok(Check::Accepted(record)) => {
                    if let Some(record) = record {
                        let mut next = config.values.clone();
                        next.password = record;
                        if let Err(error) = config.save(next) {
                            set_text(self.hint, &error);
                            return None;
                        }
                    }
                    return Some(true);
                }
                Ok(Check::Wrong) => {
                    set_text(self.fields[0], "");
                    focus(self.fields[0]);
                }
                Ok(Check::Invalid(error)) => set_text(self.hint, error),
                Err(error) => set_text(self.hint, &error),
            }
        }
        if let Some(until) = self.until {
            if active(Some(until)) {
                set_text(self.hint, &retry(until));
            } else {
                self.until = None;
                enabled(self.yes, true);
                set_text(self.hint, "请重新输入密码");
            }
        }
        None
    }
}
impl Drop for Auth {
    fn drop(&mut self) {
        self.window.hide();
        if !self.owner.is_null() {
            enabled(self.owner, true);
        }
    }
}

#[derive(Clone, Copy)]
struct Monitor {
    handle: HMONITOR,
    bounds: RECT,
}
fn monitors() -> Vec<Monitor> {
    unsafe extern "system" fn collect(
        handle: HMONITOR,
        _dc: HDC,
        bounds: *mut RECT,
        data: LPARAM,
    ) -> i32 {
        unsafe {
            (*(data as *mut Vec<Monitor>)).push(Monitor {
                handle,
                bounds: *bounds,
            });
        }
        1
    }
    let mut list = Vec::new();
    unsafe {
        EnumDisplayMonitors(
            null_mut(),
            null(),
            Some(collect),
            &mut list as *mut _ as LPARAM,
        );
    }
    list
}
struct Cover {
    window: Window,
    monitor: Monitor,
    theme: usize,
    panel: bool,
    edit: HWND,
    hint: HWND,
    yes: HWND,
    cancel: HWND,
    background: Option<Rc<Dib>>,
    loading: Job<Option<image::RgbaImage>>,
    rgb: [u8; 3],
}
impl Cover {
    fn new(screen: Monitor, theme: usize, rgb: [u8; 3], path: Option<PathBuf>) -> Result<Self> {
        let window = Window::new(
            "PetPal.Cover",
            "PetPal · 隐私屏",
            WS_POPUP | WS_CLIPCHILDREN,
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_CONTROLPARENT,
            1,
            1,
            null_mut(),
        )?;
        window.themed(theme, Some(THEMES[theme].card), false);
        let edit = window.edit("输入隐私密码", 104);
        let hint = window.label(CHALLENGE);
        let cancel = window.button("取消", IDCANCEL as u16);
        let yes = window.button("解锁", IDOK as u16);
        for control in [edit, hint, cancel, yes] {
            visible(control, false);
        }
        let mut cover = Self {
            window,
            monitor: screen,
            theme,
            panel: false,
            edit,
            hint,
            yes,
            cancel,
            background: None,
            loading: None,
            rgb,
        };
        cover.resize(screen, path);
        Ok(cover)
    }
    fn resize(&mut self, screen: Monitor, path: Option<PathBuf>) {
        self.monitor = screen;
        let RECT {
            left,
            top,
            right,
            bottom,
        } = screen.bounds;
        let (w, h) = ((right - left).max(1), (bottom - top).max(1));
        unsafe {
            SetWindowPos(
                self.window.hwnd,
                HWND_TOPMOST,
                left,
                top,
                w,
                h,
                SWP_SHOWWINDOW | SWP_NOACTIVATE,
            );
        }
        self.background = None;
        self.layout();
        unsafe {
            UpdateWindow(self.window.hwnd);
        }
        let rgb = self.rgb;
        self.loading = path.and_then(|path| {
            work::start(move || Ok(pictures::cover(&path, w as u32, h as u32, rgb)))
        });
    }
    fn panel_bounds(&self) -> BoxAt {
        let bounds = client(self.window.hwnd);
        let w = logical(self.window.hwnd, bounds.right);
        let h = logical(self.window.hwnd, bounds.bottom);
        let width = (w - 12).clamp(60, 360);
        BoxAt((w - width) / 2, (h - 196) / 2, width, 196)
    }
    fn draw(&self) {
        let bounds = client(self.window.hwnd);
        let mut shapes = vec![if let Some(image) = &self.background {
            Shape::Full(image.clone())
        } else {
            Shape::Fill(
                BoxAt(
                    0,
                    0,
                    logical(self.window.hwnd, bounds.right) + 1,
                    logical(self.window.hwnd, bounds.bottom) + 1,
                ),
                color(self.rgb),
                0,
            )
        }];
        if self.panel {
            let panel = self.panel_bounds();
            let BoxAt(x, y, width, _) = panel;
            let t = THEMES[self.theme];
            shapes.push(Shape::Fill(panel, t.card, 12));
            shapes.push(Shape::Text(
                BoxAt(x + 24, y + 20, width - 48, 29),
                "解锁隐私屏".into(),
                t.fg,
                22,
                true,
                false,
            ));
        }
        self.window.shapes(shapes);
    }
    fn layout(&self) {
        if self.panel {
            let BoxAt(x, y, width, _) = self.panel_bounds();
            self.window
                .place(self.edit, BoxAt(x + 24, y + 61, width - 48, 30));
            self.window
                .place(self.hint, BoxAt(x + 24, y + 105, width - 48, 28));
            let halves = (width - 60) / 2;
            self.window
                .place(self.cancel, BoxAt(x + 24, y + 144, halves, 31));
            self.window
                .place(self.yes, BoxAt(x + 36 + halves, y + 144, halves, 31));
        }
        self.draw();
    }
    fn open(&mut self) {
        if !self.panel {
            self.panel = true;
            self.layout();
            for control in [self.edit, self.hint, self.cancel, self.yes] {
                visible(control, true);
            }
        }
        self.window.show();
        focus(self.edit);
    }
    fn close(&mut self) {
        if !self.panel {
            return;
        }
        self.panel = false;
        for control in [self.edit, self.hint, self.cancel, self.yes] {
            visible(control, false);
        }
        set_text(self.edit, "");
        self.draw();
    }
    fn status(&self, busy: bool, failures: u64, until: Option<Instant>) {
        if !self.panel {
            return;
        }
        enabled(self.yes, !busy && !active(until));
        set_read_only(self.edit, busy);
        let hint = if busy {
            "正在验证密码…".into()
        } else if let Some(time) = until.filter(|_| active(until)) {
            retry(time)
        } else if failures > 0 {
            "请重新输入密码 · Esc 收起".into()
        } else {
            CHALLENGE.into()
        };
        set_text(self.hint, &hint);
    }
}
#[derive(Clone, Copy)]
pub enum PrivacyEvent {
    Activity,
    Unlocked,
    Rejected(u64),
}
pub struct Privacy {
    covers: Vec<Cover>,
    pub active: bool,
    job: Job<bool>,
    failures: u64,
    until: Option<Instant>,
    path: Option<PathBuf>,
    theme: usize,
    rgb: [u8; 3],
}
impl Privacy {
    pub fn new() -> Self {
        Self {
            covers: Vec::new(),
            active: false,
            job: None,
            failures: 0,
            until: None,
            path: None,
            theme: 0,
            rgb: [16, 24, 39],
        }
    }
    pub fn show(&mut self, config: &Config) -> Result<()> {
        if self.active || !config.values.password.exists() {
            return Ok(());
        }
        self.theme = config.values.theme;
        self.rgb = pictures::rgb(&config.values.color);
        self.path = if config.values.image_mode {
            config.photo().or_else(|| {
                ["terminal_ai.png", "ai_working.png"]
                    .into_iter()
                    .map(|name| config.root.join("photos").join(name))
                    .find(|p| p.is_file())
            })
        } else {
            None
        };
        self.until = None;
        self.failures = 0;
        self.active = true;
        if let Err(error) = self.displays() {
            self.hide();
            return Err(error);
        }
        if let Some(first) = self.covers.first() {
            first.window.show();
            focus(first.window.hwnd);
        }
        Ok(())
    }
    pub fn hide(&mut self) {
        self.active = false;
        self.job = None;
        self.covers.clear();
    }
    pub fn displays(&mut self) -> Result<()> {
        if !self.active {
            return Ok(());
        }
        let screens = monitors();
        if screens.is_empty() {
            return Err("无法读取显示器配置".into());
        }
        for screen in &screens {
            if let Some(cover) = self
                .covers
                .iter_mut()
                .find(|c| c.monitor.handle == screen.handle)
            {
                let before = cover.monitor.bounds;
                let next = screen.bounds;
                if (before.left, before.top, before.right, before.bottom)
                    != (next.left, next.top, next.right, next.bottom)
                {
                    cover.resize(*screen, self.path.clone());
                }
            } else {
                self.covers.push(Cover::new(
                    *screen,
                    self.theme,
                    self.rgb,
                    self.path.clone(),
                )?);
            }
        }
        self.covers
            .retain(|c| screens.iter().any(|s| s.handle == c.monitor.handle));
        Ok(())
    }
    pub fn owns(&self, hwnd: HWND) -> bool {
        self.covers.iter().any(|c| c.window.hwnd == hwnd)
    }
    pub fn unlock(&mut self, target: Option<HWND>) {
        let near = unsafe { MonitorFromPoint(cursor(), MONITOR_DEFAULTTOPRIMARY) };
        let index = self
            .covers
            .iter()
            .position(|c| target.map_or(c.monitor.handle == near, |hwnd| c.window.hwnd == hwnd))
            .unwrap_or(0);
        for (i, cover) in self.covers.iter_mut().enumerate() {
            if i != index {
                cover.close();
            }
        }
        if let Some(cover) = self.covers.get_mut(index) {
            cover.open();
            cover.status(self.job.is_some(), self.failures, self.until);
        }
    }
    pub fn input(&mut self, event: Event, config: &Config) -> Option<PrivacyEvent> {
        let cover = self
            .covers
            .iter_mut()
            .find(|c| c.window.hwnd == event.window)?;
        match event.msg {
            WM_CLOSE | WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
                self.unlock(Some(event.window));
                return Some(PrivacyEvent::Activity);
            }
            WM_KEYDOWN => {
                if event.w == VK_ESCAPE as usize {
                    cover.close();
                    focus(cover.window.hwnd);
                } else if !cover.panel {
                    self.unlock(Some(event.window));
                }
                return Some(PrivacyEvent::Activity);
            }
            WM_DPICHANGED => {
                cover
                    .window
                    .themed(self.theme, Some(THEMES[self.theme].card), false);
                cover.resize(cover.monitor, self.path.clone());
            }
            WM_SIZE if event.w == SIZE_MINIMIZED as usize => cover.window.show(),
            WM_SHOWWINDOW if event.w == 0 && !cover.window.visible() => {
                let area = cover.monitor.bounds;
                unsafe {
                    SetWindowPos(
                        cover.window.hwnd,
                        HWND_TOPMOST,
                        area.left,
                        area.top,
                        area.right - area.left,
                        area.bottom - area.top,
                        SWP_SHOWWINDOW | SWP_NOACTIVATE,
                    );
                }
            }
            WM_COMMAND if low(event.w) as i32 == IDCANCEL => {
                cover.close();
                focus(cover.window.hwnd);
            }
            WM_COMMAND
                if low(event.w) as i32 == IDOK && self.job.is_none() && !active(self.until) =>
            {
                let candidate = text(cover.edit);
                set_text(cover.edit, "");
                let password = config.values.password.clone();
                self.job = work::start(move || password.verify(&candidate));
            }
            _ => {}
        }
        None
    }
    pub fn tick(&mut self) -> Option<PrivacyEvent> {
        if !self.active {
            return None;
        }
        let mut event = None;
        if let Some(answer) = work::poll(&mut self.job) {
            if matches!(answer, Ok(true)) {
                return Some(PrivacyEvent::Unlocked);
            }
            self.failures += 1;
            self.until = Some(delay(self.failures));
            event = Some(PrivacyEvent::Rejected(self.failures));
        }
        for cover in &mut self.covers {
            if let Some(Ok(image)) = work::poll(&mut cover.loading) {
                cover.background = image.map(|rgba| Rc::new(Dib::new(rgba)));
                cover.draw();
            }
            cover.status(self.job.is_some(), self.failures, self.until);
        }
        event
    }
}
