#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod pet;
mod pictures;
mod privacy;
mod settings;
mod state;
mod update;
mod win;
mod work;

use pet::{Action, Pet};
use privacy::{Auth, Privacy, PrivacyEvent};
use settings::{Request, Settings};
use state::{Config, Result, wide};
use std::{
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use win::*;

#[derive(Clone, Copy)]
enum AuthFor {
    Activate,
    Change,
    Quit,
}

struct App {
    config: Config,
    controller: Window,
    settings: Option<Settings>,
    privacy: Privacy,
    pet: Option<Pet>,
    auth: Option<(Auth, AuthFor)>,
    tray: NOTIFYICONDATAW,
    tray_added: bool,
    tray_failures: u32,
    tray_due: Instant,
    done: bool,
}

impl App {
    fn new(root: PathBuf, key: &str) -> Result<Self> {
        let config = Config::load(root)?;
        let controller = Window::new(
            "PetPal.Controller",
            key,
            WS_POPUP,
            WS_EX_TOOLWINDOW,
            0,
            0,
            null_mut(),
        )?;
        let mut tray = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: controller.hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: TRAY,
            hIcon: unsafe { LoadIconW(GetModuleHandleW(null()), 1 as *const u16) },
            ..Default::default()
        };
        if tray.hIcon.is_null() {
            tray.hIcon = unsafe { LoadIconW(null_mut(), IDI_APPLICATION) };
        }
        for (slot, value) in tray.szTip.iter_mut().zip("PetPal".encode_utf16()) {
            *slot = value;
        }
        let mut app = Self {
            config,
            controller,
            settings: None,
            privacy: Privacy::new(),
            pet: None,
            auth: None,
            tray,
            tray_added: false,
            tray_failures: 0,
            tray_due: Instant::now(),
            done: false,
        };
        if unsafe { SetTimer(app.controller.hwnd, 1, 16, None) } == 0 {
            return Err(format!(
                "无法启动窗口定时器：{}",
                std::io::Error::last_os_error()
            ));
        }
        app.sync_pet()?;
        app.config.log("PetPal Rust 程序已启动");
        Ok(app)
    }

    fn update_tray(&mut self) -> Result<()> {
        self.tray_due = Instant::now() + Duration::from_secs(3);
        if self.tray_added && unsafe { Shell_NotifyIconW(NIM_MODIFY, &self.tray) } != 0 {
            return Ok(());
        }
        self.tray_added = unsafe { Shell_NotifyIconW(NIM_ADD, &self.tray) } != 0;
        if self.tray_added {
            if self.tray_failures > 0 {
                self.config.log("通知区图标已恢复");
            }
            self.tray_failures = 0;
        } else {
            self.tray_failures += 1;
            if self.tray_failures == 1 {
                self.config.log("通知区图标注册失败，正在重试");
            }
            if self.tray_failures == 3 && !self.privacy.active && self.auth.is_none() {
                self.open()?;
                self.note("通知区图标暂时无法显示。可在此窗口操作，PetPal 会继续尝试恢复。");
            }
        }
        Ok(())
    }

    fn owner(&self) -> HWND {
        self.settings
            .as_ref()
            .filter(|s| s.window.visible())
            .map_or(null_mut(), |s| s.window.hwnd)
    }

    fn note(&self, note: &str) {
        if let Some(s) = &self.settings {
            s.note(note);
        }
    }

    fn open(&mut self) -> Result<()> {
        if let Some((auth, _)) = &self.auth {
            auth.window.show();
            return Ok(());
        }
        if self.privacy.active {
            self.privacy.unlock(None);
            return Ok(());
        }
        if self.settings.is_none() {
            self.settings = Some(Settings::new(&self.config)?);
        }
        let settings = self.settings.as_mut().unwrap();
        settings.show(&self.config);
        Ok(())
    }

    fn sync_pet(&mut self) -> Result<()> {
        let values = &self.config.values;
        if !values.enabled {
            self.pet = None;
            return Ok(());
        }
        let shown = values.visible && !self.privacy.active;
        if shown && self.pet.is_none() {
            self.pet = Some(Pet::new(&self.config)?);
        }
        if let Some(pet) = &mut self.pet {
            pet.show(shown);
        }
        Ok(())
    }

    fn toggle_pet(&mut self) -> Result<()> {
        if self.privacy.active || !self.config.values.enabled {
            return Ok(());
        }
        let mut draft = self.config.values.clone();
        draft.visible = !draft.visible;
        self.config.save(draft)?;
        self.sync_pet()?;
        if let Some(settings) = &self.settings {
            settings.pet_visibility(&self.config);
        }
        Ok(())
    }

    fn prompt(&mut self, action: AuthFor, title: &str, edit: bool) -> Result<()> {
        if self.auth.is_none() && !self.settings.as_ref().is_some_and(Settings::saving) {
            self.auth = Some((Auth::new(&self.config, self.owner(), title, edit)?, action));
        }
        Ok(())
    }

    fn activate(&mut self) -> Result<()> {
        if !self.privacy.active {
            self.prompt(AuthFor::Activate, "开启隐私屏", false)?;
        }
        Ok(())
    }

    fn enter_privacy(&mut self) -> Result<()> {
        self.privacy.show(&self.config)?;
        if self.privacy.active {
            if let Some(settings) = &self.settings {
                settings.window.hide();
            }
            if let Some(pet) = &mut self.pet {
                pet.privacy(true);
            }
            self.sync_pet()?;
        }
        Ok(())
    }

    fn quit(&mut self) -> Result<()> {
        if self.auth.is_some() || self.settings.as_ref().is_some_and(Settings::saving) {
            return Ok(());
        }
        if self.privacy.active
            || (self.config.values.protect_quit && self.config.values.password.exists())
        {
            self.prompt(AuthFor::Quit, "退出程序", false)
        } else {
            self.done = true;
            Ok(())
        }
    }

    fn authenticated(&mut self, accepted: bool) -> Result<()> {
        let Some((auth, action)) = self.auth.take() else {
            return Ok(());
        };
        let owner = auth.owner;
        drop(auth);
        if !owner.is_null() && unsafe { IsWindowVisible(owner) } != 0 {
            unsafe {
                SetForegroundWindow(owner);
            }
        }
        if !accepted {
            return Ok(());
        }
        match action {
            AuthFor::Activate => self.enter_privacy(),
            AuthFor::Change => {
                if let Some(settings) = &self.settings {
                    settings.refresh_password(&self.config);
                }
                self.note("隐私密码已更新");
                Ok(())
            }
            AuthFor::Quit => {
                self.done = true;
                Ok(())
            }
        }
    }

    fn privacy_event(&mut self, event: PrivacyEvent) -> Result<()> {
        match event {
            PrivacyEvent::Unlocked => {
                self.privacy.hide();
                if let Some(pet) = &mut self.pet {
                    pet.accepted();
                    pet.privacy(false);
                }
                self.sync_pet()?;
            }
            PrivacyEvent::Rejected(attempt) => {
                if let Some(pet) = &mut self.pet {
                    pet.wrong(attempt);
                }
            }
            PrivacyEvent::Activity => {
                if let Some(pet) = &mut self.pet {
                    pet.activity();
                }
            }
        }
        Ok(())
    }

    fn settings_request(&mut self, request: Request) -> Result<()> {
        match request {
            Request::Activate => self.activate(),
            Request::Password => self.prompt(AuthFor::Change, "修改密码", true),
            Request::Quit => self.quit(),
            Request::Update => {
                browse(self.owner(), update::RELEASES);
                Ok(())
            }
            Request::Pet(action) => self.perform(action),
            Request::Applied => {
                if self.config.values.enabled
                    && let Some(pet) = &mut self.pet
                {
                    pet.apply(&self.config);
                }
                self.sync_pet()
            }
        }
    }

    fn perform(&mut self, action: Action) -> Result<()> {
        if self.config.values.enabled && !self.privacy.active {
            if !self.config.values.visible {
                self.toggle_pet()?;
            }
            if let Some(pet) = &mut self.pet {
                pet.perform(action);
            }
        }
        Ok(())
    }

    fn tray_menu(&mut self) -> Result<()> {
        let menu = unsafe { CreatePopupMenu() };
        let locked = if self.privacy.active { MF_GRAYED } else { 0 };
        let data = &self.config.values;
        if data.enabled {
            menu_item(
                menu,
                301,
                "显示 / 隐藏 桌面宠物",
                MF_STRING | locked | if data.visible { MF_CHECKED } else { 0 },
            );
            menu_item(menu, 0, "", MF_SEPARATOR);
        }
        menu_item(menu, 302, "开启隐私屏（需密码）", MF_STRING | locked);
        menu_item(
            menu,
            303,
            "关闭隐私屏（需密码）",
            MF_STRING | if self.privacy.active { 0 } else { MF_GRAYED },
        );
        menu_item(menu, 0, "", MF_SEPARATOR);
        menu_item(menu, 304, "⚙ 设置", MF_STRING | locked);
        menu_item(menu, 305, "修改密码", MF_STRING | locked);
        menu_item(menu, 0, "", MF_SEPARATOR);
        menu_item(menu, 306, "退出", MF_STRING);
        match popup(self.controller.hwnd, menu) {
            301 => self.toggle_pet(),
            302 => self.activate(),
            303 => {
                self.privacy.unlock(None);
                Ok(())
            }
            304 => self.open(),
            305 => self.prompt(AuthFor::Change, "修改密码", true),
            306 => self.quit(),
            _ => {
                if self.privacy.active {
                    self.privacy.unlock(None);
                }
                Ok(())
            }
        }
    }

    fn handle(&mut self, event: Event) -> Result<()> {
        if event.window == self.controller.hwnd {
            match event.msg {
                ACTIVATE => self.open()?,
                WM_CLOSE => self.quit()?,
                TASKBAR => {
                    self.tray_added = false;
                    self.tray_due = Instant::now();
                }
                WM_DISPLAYCHANGE => {
                    self.privacy.displays()?;
                    if !self.privacy.active
                        && let Some(pet) = &mut self.pet
                    {
                        pet.perform(Action::Home);
                    }
                }
                TRAY => {
                    if let Some((auth, _)) = &self.auth {
                        auth.window.show();
                    } else if !self.settings.as_ref().is_some_and(Settings::saving) {
                        match event.l as u32 {
                            WM_RBUTTONUP | WM_CONTEXTMENU => self.tray_menu()?,
                            WM_LBUTTONUP | WM_LBUTTONDBLCLK | NIN_SELECT => self.open()?,
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        } else if let Some((auth, _)) = &mut self.auth
            && event.window == auth.window.hwnd
        {
            auth.input(event, &self.config);
        } else if self.privacy.owns(event.window) {
            if self.auth.is_none()
                && let Some(request) = self.privacy.input(event, &self.config)
            {
                self.privacy_event(request)?;
            }
        } else if self.auth.is_none() && !self.privacy.active {
            if let Some(settings) = &mut self.settings
                && event.window == settings.window.hwnd
            {
                if let Some(request) = settings.event(event, &mut self.config) {
                    self.settings_request(request)?;
                }
            } else if let Some(pet) = &mut self.pet
                && event.window == pet.window.hwnd
            {
                pet.event(event, &mut self.config)?;
            }
        }
        Ok(())
    }

    fn tick(&mut self) -> Result<()> {
        if Instant::now() >= self.tray_due {
            self.update_tray()?;
        }
        if let Some(settings) = &mut self.settings
            && let Some(action) = settings.tick(&mut self.config)
        {
            self.settings_request(action)?;
        }
        if let Some((auth, _)) = &mut self.auth
            && let Some(accepted) = auth.tick(&mut self.config)
        {
            self.authenticated(accepted)?;
        }
        if self.done {
            return Ok(());
        }
        if let Some(event) = self.privacy.tick() {
            self.privacy_event(event)?;
        }
        if let Some(pet) = &mut self.pet {
            pet.tick();
        }
        if self.auth.is_none()
            && !self.privacy.active
            && !self.settings.as_ref().is_some_and(Settings::saving)
        {
        }
        Ok(())
    }

    fn navigate(&self, msg: &mut MSG) -> bool {
        if msg.message != WM_KEYDOWN {
            return false;
        }
        let root = unsafe { GetAncestor(msg.hwnd, GA_ROOT) };
        let password = self
            .auth
            .as_ref()
            .is_some_and(|(a, _)| a.window.hwnd == root);
        let cover = self.privacy.owns(root);
        let settings = self
            .settings
            .as_ref()
            .is_some_and(|s| s.window.hwnd == root);
        if !password && !cover && !settings {
            return false;
        }
        match msg.wParam as u16 {
            VK_ESCAPE => {
                if class(msg.hwnd) == "ComboBox" && send(msg.hwnd, CB_GETDROPPEDSTATE, 0, 0) != 0 {
                    return false;
                }
                send(root, WM_COMMAND, IDCANCEL as usize, 0);
                true
            }
            VK_RETURN if (password || cover) && class(msg.hwnd) == "Edit" => {
                send(root, WM_COMMAND, IDOK as usize, 0);
                true
            }
            VK_TAB if settings || password || msg.hwnd != root => unsafe {
                IsDialogMessageW(root, msg) != 0
            },
            _ => false,
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        unsafe {
            KillTimer(self.controller.hwnd, 1);
            if self.tray_added {
                Shell_NotifyIconW(NIM_DELETE, &self.tray);
            }
        }
    }
}

fn run(root: &Path, cleanup: Option<&str>) -> Result<()> {
    let key = update::instance_key(root)?;
    let mut instance = update::Instance::open(root)?;
    for retry in 0..40 {
        if instance.acquire(if retry == 0 { 0 } else { 75 }) {
            break;
        }
        unsafe {
            let controller = FindWindowW(wide("PetPal.Controller").as_ptr(), wide(&key).as_ptr());
            if !controller.is_null() {
                let mut pid = 0;
                GetWindowThreadProcessId(controller, &mut pid);
                AllowSetForegroundWindow(pid);
                PostMessageW(controller, ACTIVATE, 0, 0);
                return Ok(());
            }
        }
    }
    if !instance.held {
        return Err("PetPal 正在启动或更新，请稍后再试".into());
    }
    let controls = INITCOMMONCONTROLSEX {
        dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_STANDARD_CLASSES | ICC_BAR_CLASSES | ICC_WIN95_CLASSES,
    };
    unsafe {
        InitCommonControlsEx(&controls);
    }
    let mut app = App::new(root.to_owned(), &key)?;
    if let Some(stage) = cleanup {
        update::cleanup(root, stage);
    }
    while !app.done {
        let mut message = MSG::default();
        let status = unsafe { GetMessageW(&mut message, null_mut(), 0, 0) };
        if status < 0 {
            return Err(format!(
                "无法读取窗口消息：{}",
                std::io::Error::last_os_error()
            ));
        }
        if status == 0 {
            break;
        }
        if !app.navigate(&mut message) {
            unsafe {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        while let Some(event) = win::event() {
            if let Err(error) = app.handle(event) {
                warn(app.owner(), &error);
            }
            if app.done {
                break;
            }
        }
        if !app.done
            && let Err(error) = app.tick()
        {
            warn(app.owner(), &error);
        }
    }
    Ok(())
}

fn start() -> Result<()> {
    let executable = std::env::current_exe().map_err(|e| e.to_string())?;
    let root = executable.parent().ok_or("无法读取 PetPal 软件目录")?;
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    match arguments.as_slice() {
        [flag, name] if flag == "--cleanup-update" => run(root, name.to_str()),
        _ => run(root, None),
    }
}

fn main() {
    if let Err(error) = start() {
        warn(null_mut(), &error);
        std::process::exit(1);
    }
}
