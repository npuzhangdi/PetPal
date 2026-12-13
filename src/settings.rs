use crate::{
    pet::Action,
    pictures,
    state::{CLOTHES_NAMES, Config, PET_NAMES, Result, Values},
    win::*,
    work::{self, Job},
};
use std::{path::PathBuf, ptr::null_mut, rc::Rc};

const THEME: u16 = 201;
const CLOSE: u16 = 202;
const PRIVACY_TAB: u16 = 203;
const PET_TAB: u16 = 204;
const COLOR: u16 = 205;
const MODE: u16 = 206;
const GALLERY: u16 = 207;
const IMPORT: u16 = 208;
const PASSWORD: u16 = 209;
const ACTIVATE_PRIVACY: u16 = 210;
const PROTECT: u16 = 211;
const ENABLE_PET: u16 = 212;
const PET: u16 = 213;
const SIZE: u16 = 214;
const TBM_GETPOS: u32 = WM_USER;
const SHOW_PET: u16 = 215;
const WANDER: u16 = 216;
const CLOTHING: u16 = 217;
const MOOD: u16 = 218;
const FIRST_PET_ACTION: u16 = 219;
const QUIT: u16 = 223;
const UPDATE: u16 = 224;
const APPLY: u16 = 225;
const SAVE: u16 = 226;

pub enum Request {
    Activate,
    Password,
    Quit,
    Update,
    Pet(Action),
    Applied,
}

struct Entry {
    control: HWND,
    rect: BoxAt,
    visible_height: i32,
    requires_pet: bool,
}

pub struct Settings {
    pub window: Window,
    page: usize,
    scroll: i32,
    scroll_max: i32,
    page_entries: [Vec<Entry>; 2],
    theme: HWND,
    close: HWND,
    tabs: [HWND; 2],
    scroll_bar: HWND,
    status: HWND,
    quit: HWND,
    update: HWND,
    cancel: HWND,
    apply: HWND,
    save: HWND,
    bg: HWND,
    palette: HWND,
    gallery: HWND,
    import: HWND,
    image_name: HWND,
    password: HWND,
    protect: HWND,
    pet_enabled: HWND,
    pet: HWND,
    size: HWND,
    size_label: HWND,
    pet_visible: HWND,
    wander: HWND,
    clothing: HWND,
    mood: HWND,
    pet_actions: [HWND; 4],
    listed: Vec<PathBuf>,
    rgb: String,
    selected: Option<PathBuf>,
    logo: Option<Rc<Dib>>,
    pet_preview: Option<Rc<Dib>>,
    preview_pet: Option<usize>,
    preview: Option<Rc<Dib>>,
    loaded_preview: Option<PathBuf>,
    pending_preview: Option<PathBuf>,
    preview_job: Job<Option<image::RgbaImage>>,
    save_job: Job<String>,
    pending_save: Option<(Values, bool)>,
}

impl Settings {
    pub fn new(config: &Config) -> Result<Self> {
        let window = Window::new(
            "PetPal.Settings",
            "PetPal · 设置",
            WS_POPUP | WS_CLIPCHILDREN | WS_SYSMENU,
            WS_EX_APPWINDOW | WS_EX_CONTROLPARENT,
            600,
            720,
            null_mut(),
        )?;
        window.themed(config.values.theme, None, true);
        let theme = window.combo(THEME, &["深色", "浅色", "薄荷", "海洋"]);
        let close = window.button("×", CLOSE);
        let tabs = [
            window.button("隐私屏", PRIVACY_TAB),
            window.button("桌面宠物", PET_TAB),
        ];
        let bg = window.combo(MODE, &["纯色背景", "图片背景"]);
        let palette = window.button("选择颜色", COLOR);
        let gallery = window.combo(GALLERY, &[]);
        let import = window.button("导入图片…", IMPORT);
        let image_name = window.label("");
        let password = window.button("设置隐私密码", PASSWORD);
        let activate = window.button("开启隐私屏", ACTIVATE_PRIVACY);
        let protect = window.checkbox("平时退出也验证密码（隐私屏开启时始终验证）", PROTECT);
        let pet_enabled = window.checkbox("启用桌面宠物", ENABLE_PET);
        let pet = window.combo(PET, &PET_NAMES);
        let size = window.child(
            "msctls_trackbar32",
            "",
            WS_TABSTOP | TBS_HORZ | TBS_NOTICKS,
            SIZE,
        );
        send(size, TBM_SETRANGE, 1, (260 << 16) | 80);
        let size_label = window.label("160 px");
        let pet_visible = window.checkbox("显示桌宠，下次启动时恢复此状态", SHOW_PET);
        let wander = window.checkbox("自由走动（关闭后仍可吃饭、玩耍和睡觉）", WANDER);
        let clothing = window.combo(CLOTHING, &CLOTHES_NAMES);
        let mood = window.combo(MOOD, &["开心", "酷酷的", "派对"]);
        let pet_actions = std::array::from_fn(|i| {
            window.button(
                ["喂饭", "玩球", "睡觉", "回窝"][i],
                FIRST_PET_ACTION + i as u16,
            )
        });
        let scroll_bar = window.child("ScrollBar", "", SBS_VERT as u32, 0);
        let status = window.label("设置只保存在此软件目录");
        let quit = window.button("退出程序", QUIT);
        let update = window.button("检查更新", UPDATE);
        let cancel = window.button("取消", IDCANCEL as u16);
        let apply = window.button("应用", APPLY);
        let save = window.button("保存并关闭", SAVE);
        let mut page_entries = [Vec::new(), Vec::new()];
        let mut add = |page: usize, control: HWND, rect: BoxAt, requires_pet: bool| {
            page_entries[page].push(Entry {
                control,
                rect,
                visible_height: if rect.3 > 100 { 29 } else { rect.3 },
                requires_pet,
            });
        };
        add(0, window.label("背景方式"), BoxAt(45, 163, 92, 23), false);
        add(0, bg, BoxAt(148, 155, 396, 240), false);
        add(0, window.label("纯色"), BoxAt(45, 207, 92, 23), false);
        add(0, palette, BoxAt(148, 199, 396, 33), false);
        add(0, window.label("图片库"), BoxAt(45, 252, 92, 23), false);
        add(0, gallery, BoxAt(148, 244, 275, 260), false);
        add(0, import, BoxAt(432, 244, 112, 33), false);
        add(0, image_name, BoxAt(45, 291, 499, 27), false);
        add(
            0,
            window.label(
                "自动覆盖所有显示器。开启和关闭均需密码；点击屏幕即可解锁，Esc 仅收起密码面板。",
            ),
            BoxAt(45, 330, 499, 43),
            false,
        );
        add(0, window.label("密码管理"), BoxAt(45, 386, 92, 23), false);
        add(0, password, BoxAt(148, 378, 396, 33), false);
        add(0, activate, BoxAt(45, 423, 499, 33), false);
        add(0, protect, BoxAt(45, 469, 499, 25), false);
        add(1, pet_enabled, BoxAt(45, 2, 499, 24), false);
        add(1, window.label("选择伙伴"), BoxAt(45, 159, 92, 22), true);
        add(1, pet, BoxAt(148, 151, 396, 200), true);
        add(1, window.label("显示大小"), BoxAt(45, 204, 92, 22), true);
        add(1, size, BoxAt(148, 196, 325, 34), true);
        add(1, size_label, BoxAt(478, 204, 66, 22), true);
        add(1, pet_visible, BoxAt(45, 245, 499, 25), true);
        add(1, wander, BoxAt(45, 282, 499, 25), true);
        add(1, window.label("穿搭"), BoxAt(45, 330, 92, 22), true);
        add(1, clothing, BoxAt(148, 322, 396, 240), true);
        add(1, window.label("心情"), BoxAt(45, 376, 92, 22), true);
        add(1, mood, BoxAt(148, 368, 396, 200), true);
        add(1, window.label("陪它一会儿"), BoxAt(45, 422, 92, 24), true);
        for (i, &button) in pet_actions.iter().enumerate() {
            add(1, button, BoxAt(148 + i as i32 * 100, 414, 96, 33), true);
        }
        add(
            1,
            window
                .label("拖动桌宠可改变位置，右键可切换伙伴与穿搭。隐私屏开启时，桌宠会暂时休息。"),
            BoxAt(45, 464, 499, 42),
            true,
        );
        let logo = pictures::preview(&config.root.join("assets/petpal_icon.png"), 40, 40)
            .map(|p| Rc::new(Dib::new(p)));
        let mut settings = Self {
            window,
            page: 0,
            scroll: 0,
            scroll_max: 0,
            page_entries,
            theme,
            close,
            tabs,
            scroll_bar,
            status,
            quit,
            update,
            cancel,
            apply,
            save,
            bg,
            palette,
            gallery,
            import,
            image_name,
            password,
            protect,
            pet_enabled,
            pet,
            size,
            size_label,
            pet_visible,
            wander,
            clothing,
            mood,
            pet_actions,
            listed: Vec::new(),
            rgb: String::new(),
            selected: None,
            logo,
            pet_preview: None,
            preview_pet: None,
            preview: None,
            loaded_preview: None,
            pending_preview: None,
            preview_job: None,
            save_job: None,
            pending_save: None,
        };
        let bounds = work_area(settings.window.hwnd);
        let available = logical(settings.window.hwnd, bounds.bottom - bounds.top);
        settings
            .window
            .center(600, (available - 48).clamp(320, 720), null_mut());
        settings.load(config);
        Ok(settings)
    }

    fn load(&mut self, config: &Config) {
        if self.saving() {
            return;
        }
        let values = &config.values;
        select(self.theme, values.theme);
        select(self.bg, usize::from(values.image_mode));
        select(self.pet, values.pet);
        select(self.clothing, values.clothing);
        select(self.mood, values.mood);
        send(self.size, TBM_SETPOS, 1, values.size as isize);
        set_check(self.pet_enabled, values.enabled);
        set_check(self.pet_visible, !values.enabled || values.visible);
        set_check(self.wander, values.wander);
        set_check(self.protect, values.protect_quit);
        self.rgb = values.color.clone();
        self.selected = config.photo();
        self.list(config);
        self.refresh_password(config);
        self.note(if config.recovered {
            "已备份损坏的配置，当前使用默认设置。"
        } else {
            "设置只保存在此软件目录"
        });
        self.window.themed(values.theme, None, true);
        self.sync(config);
        self.layout();
    }

    pub fn show(&mut self, config: &Config) {
        if !self.window.visible() {
            self.load(config);
        }
        self.window.show();
    }

    pub fn note(&self, notice: &str) {
        set_text(self.status, notice);
    }
    pub fn saving(&self) -> bool {
        self.save_job.is_some()
    }
    pub fn pet_visibility(&self, config: &Config) {
        set_check(self.pet_visible, config.values.visible);
    }
    pub fn refresh_password(&self, config: &Config) {
        set_text(
            self.password,
            if config.values.password.exists() {
                "修改隐私密码"
            } else {
                "设置隐私密码"
            },
        );
    }
    fn list(&mut self, config: &Config) {
        self.listed = pictures::gallery(&config.root);
        send(self.gallery, CB_RESETCONTENT, 0, 0);
        combo_add(self.gallery, "选择 photos/ 中的图片");
        for path in &self.listed {
            combo_add(
                self.gallery,
                &path.file_name().unwrap_or_default().to_string_lossy(),
            );
        }
        let selected = self
            .selected
            .as_ref()
            .and_then(|p| self.listed.iter().position(|q| q == p))
            .map_or(0, |n| n + 1);
        select(self.gallery, selected);
    }

    fn preview(&mut self) {
        if selected(self.bg) != 1
            || self.selected == self.loaded_preview
            || self.preview_job.is_some()
        {
            return;
        }
        let Some(path) = self.selected.clone() else {
            return;
        };
        self.pending_preview = Some(path.clone());
        self.preview = None;
        self.preview_job = work::start(move || Ok(pictures::preview(&path, 390, 140)));
    }

    fn sync(&mut self, config: &Config) {
        let image = selected(self.bg) == 1;
        enabled(self.palette, !image);
        enabled(self.gallery, image);
        enabled(self.import, image);
        set_text(
            self.palette,
            &format!("选择颜色 · {}", self.rgb.to_uppercase()),
        );
        let name = self
            .selected
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|p| p.to_string_lossy());
        set_text(
            self.image_name,
            name.as_deref()
                .unwrap_or("导入的图片会复制到 photos/，便于移动软件。"),
        );
        self.size_label();
        for control in self.pet_actions {
            enabled(control, config.values.enabled);
        }
        let pet = selected(self.pet);
        if checked(self.pet_enabled) && self.preview_pet != Some(pet) {
            self.preview_pet = Some(pet);
            let path = config
                .root
                .join("assets/pets")
                .join(crate::state::PETS[pet])
                .join("standing.png");
            self.pet_preview = pictures::preview(&path, 120, 120).map(|p| Rc::new(Dib::new(p)));
        }
        self.preview();
        self.draw_page();
    }

    fn size_label(&self) {
        set_text(
            self.size_label,
            &format!("{} px", send(self.size, TBM_GETPOS, 0, 0)),
        );
    }

    fn layout(&mut self) {
        self.window.round();
        let rect = client(self.window.hwnd);
        let w = logical(self.window.hwnd, rect.right);
        let h = logical(self.window.hwnd, rect.bottom);
        for (control, at) in [
            (self.theme, BoxAt(w - 164, 24, 96, 180)),
            (self.close, BoxAt(w - 58, 22, 34, 34)),
            (self.tabs[0], BoxAt(24, 77, 82, 34)),
            (self.tabs[1], BoxAt(110, 77, 100, 34)),
            (self.status, BoxAt(24, h - 86, w - 48, 31)),
            (self.quit, BoxAt(24, h - 53, 88, 34)),
            (self.update, BoxAt(120, h - 53, 88, 34)),
            (self.cancel, BoxAt(w - 262, h - 53, 60, 34)),
            (self.apply, BoxAt(w - 194, h - 53, 60, 34)),
            (self.save, BoxAt(w - 126, h - 53, 102, 34)),
        ] {
            self.window.place(control, at);
        }
        self.draw_page();
    }

    fn draw_page(&mut self) {
        let hwnd = self.window.hwnd;
        let rect = client(hwnd);
        let width = logical(hwnd, rect.right);
        let height = logical(hwnd, rect.bottom);
        let theme = THEMES[selected(self.theme)];
        let expanded = checked(self.pet_enabled);
        let top = 127;
        let available = (height - 101 - top).max(1);
        let content = if self.page == 0 {
            504
        } else if expanded {
            515
        } else {
            39
        };
        self.scroll_max = (content - available).max(0);
        self.scroll = self.scroll.clamp(0, self.scroll_max);
        self.window
            .place(self.scroll_bar, BoxAt(width - 48, top, 17, available));
        visible(self.scroll_bar, self.scroll_max > 0);
        if self.scroll_max > 0 {
            let scroll = SCROLLINFO {
                cbSize: size_of::<SCROLLINFO>() as u32,
                fMask: SIF_RANGE | SIF_PAGE | SIF_POS,
                nMin: 0,
                nMax: content - 1,
                nPage: available as u32,
                nPos: self.scroll,
                nTrackPos: 0,
            };
            unsafe {
                SetScrollInfo(self.scroll_bar, SB_CTL, &scroll, 1);
            }
        }
        for (page, entries) in self.page_entries.iter().enumerate() {
            for entry in entries {
                let BoxAt(x, y, w, h) = entry.rect;
                let offset = y - self.scroll;
                let show = page == self.page
                    && (!entry.requires_pet || expanded)
                    && offset >= 0
                    && offset + entry.visible_height <= available;
                if show {
                    self.window
                        .place(entry.control, BoxAt(x, top + offset, w, h));
                }
                visible(entry.control, show);
            }
        }
        for i in 0..self.tabs.len() {
            tab_style(self.tabs[i], i == self.page);
        }
        let mut shapes = vec![
            Shape::Text(
                BoxAt(76, 24, 210, 36),
                "PetPal".into(),
                theme.fg,
                24,
                true,
                false,
            ),
            Shape::Fill(BoxAt(24, 110, width - 48, height - 209), theme.accent, 10),
            Shape::Fill(BoxAt(25, 111, width - 50, height - 211), theme.bg, 9),
        ];
        if let Some(logo) = &self.logo {
            shapes.push(Shape::Picture(BoxAt(24, 22, 40, 40), logo.clone(), true));
        }
        if self.page == 0 && self.scroll == 0 && available >= 140 {
            shapes.push(Shape::Fill(
                BoxAt(45, top, 499, 140),
                color(pictures::rgb(&self.rgb)),
                12,
            ));
            if let Some(preview) = self
                .preview
                .as_ref()
                .filter(|_| selected(self.bg) == 1 && self.selected == self.loaded_preview)
            {
                shapes.push(Shape::Picture(
                    BoxAt(99, top, 390, 140),
                    preview.clone(),
                    true,
                ));
            } else {
                let label = if selected(self.bg) != 1 || self.selected.is_none() {
                    "隐私屏背景预览"
                } else if self.loaded_preview == self.selected {
                    "无法读取这张图片"
                } else {
                    "正在加载图片…"
                };
                shapes.push(Shape::Text(
                    BoxAt(45, top, 499, 140),
                    label.into(),
                    0xffffff,
                    13,
                    false,
                    true,
                ));
            }
        } else if self.page == 1
            && expanded
            && self.scroll <= 33
            && available >= 145
            && let Some(preview) = &self.pet_preview
        {
            shapes.push(Shape::Picture(
                BoxAt(234, top + 30 - self.scroll, 120, 112),
                preview.clone(),
                true,
            ));
        } else if self.page == 1 && expanded && self.scroll <= 33 && available >= 145 {
            let label = if self.preview_pet.is_none() {
                "开启桌面宠物后显示"
            } else {
                "宠物素材缺失，请检查 assets/pets 目录"
            };
            shapes.push(Shape::Text(
                BoxAt(45, top + 30 - self.scroll, 499, 112),
                label.into(),
                0xffffff,
                13,
                false,
                true,
            ));
        }
        self.window.shapes(shapes);
    }

    fn collect(&mut self, config: &mut Config, close: bool) -> Option<Request> {
        if self.saving() {
            return None;
        }
        let mut draft = config.values.clone();
        draft.enabled = checked(self.pet_enabled);
        draft.visible = checked(self.pet_visible);
        draft.wander = checked(self.wander);
        draft.protect_quit = checked(self.protect);
        draft.pet = selected(self.pet);
        draft.size = send(self.size, TBM_GETPOS, 0, 0) as i32;
        draft.clothing = selected(self.clothing);
        draft.mood = selected(self.mood);
        draft.theme = selected(self.theme);
        draft.image_mode = selected(self.bg) == 1;
        draft.color = self.rgb.clone();
        if draft.image_mode && self.selected.is_none() {
            self.note("请先选择一张可读取的背景图片");
            return None;
        }
        if self.selected.is_none() {
            draft.photo.clear();
        } else if self.selected != config.photo() || (draft.image_mode && !config.values.image_mode)
        {
            let path = self.selected.clone().unwrap();
            let root = config.root.clone();
            let mode = draft.image_mode;
            self.save_job = work::start(move || pictures::import(&path, &root, mode));
            self.pending_save = Some((draft, close));
            self.note("正在检查并保存背景图片…");
            enabled(self.window.hwnd, false);
            return None;
        }
        self.commit(config, draft, close)
    }

    fn commit(&mut self, config: &mut Config, mut draft: Values, close: bool) -> Option<Request> {
        draft.password = config.values.password.clone();
        if let Err(error) = config.save(draft) {
            self.note(&error);
            config.log(&format!("设置保存失败：{error}"));
            return None;
        }
        if self.loaded_preview == self.selected {
            self.loaded_preview = config.photo();
        }
        self.selected = config.photo();
        self.list(config);
        self.sync(config);
        self.note("设置已保存并应用");
        if close {
            self.window.hide();
        }
        Some(Request::Applied)
    }

    pub fn tick(&mut self, config: &mut Config) -> Option<Request> {
        if let Some(result) = work::poll(&mut self.preview_job) {
            self.preview = result.ok().flatten().map(|p| Rc::new(Dib::new(p)));
            self.loaded_preview = self.pending_preview.take();
            self.preview();
            self.draw_page();
        }
        let result = work::poll(&mut self.save_job)?;
        enabled(self.window.hwnd, true);
        let (mut draft, close) = self.pending_save.take()?;
        match result {
            Ok(photo) => {
                draft.photo = photo;
                self.commit(config, draft, close)
            }
            Err(error) => {
                self.note(&error);
                None
            }
        }
    }

    pub fn event(&mut self, event: Event, config: &mut Config) -> Option<Request> {
        if self.saving() {
            return None;
        }
        match event.msg {
            WM_DPICHANGED => {
                self.window.themed(selected(self.theme), None, true);
                self.layout();
            }
            WM_SIZE => self.layout(),
            WM_CLOSE => self.window.hide(),
            WM_HSCROLL => self.size_label(),
            WM_MOUSEWHEEL => {
                self.scroll -= i32::from(high(event.w) as i16) * 48 / 120;
                self.draw_page();
            }
            WM_VSCROLL => {
                let mut scroll = SCROLLINFO {
                    cbSize: size_of::<SCROLLINFO>() as u32,
                    fMask: SIF_PAGE | SIF_TRACKPOS,
                    ..Default::default()
                };
                unsafe {
                    GetScrollInfo(self.scroll_bar, SB_CTL, &mut scroll);
                }
                self.scroll = match low(event.w) as i32 {
                    SB_LINEUP => self.scroll - 32,
                    SB_LINEDOWN => self.scroll + 32,
                    SB_PAGEUP => self.scroll - scroll.nPage as i32,
                    SB_PAGEDOWN => self.scroll + scroll.nPage as i32,
                    SB_THUMBTRACK | SB_THUMBPOSITION => scroll.nTrackPos,
                    SB_TOP => 0,
                    SB_BOTTOM => self.scroll_max,
                    _ => self.scroll,
                };
                self.draw_page();
            }
            WM_COMMAND if high(event.w) as u32 == CBN_SELCHANGE => {
                let id = low(event.w);
                if id == THEME {
                    self.window.themed(selected(self.theme), None, true);
                }
                if id == GALLERY && selected(self.gallery) > 0 {
                    self.selected = self.listed.get(selected(self.gallery) - 1).cloned();
                }
                self.sync(config);
            }
            WM_COMMAND if high(event.w) as u32 == BN_CLICKED => match low(event.w) {
                id if id == IDCANCEL as u16 || id == CLOSE => self.window.hide(),
                PRIVACY_TAB | PET_TAB => {
                    self.page = usize::from(low(event.w) == PET_TAB);
                    self.scroll = 0;
                    self.draw_page();
                }
                COLOR => {
                    if let Some(chosen) =
                        pick_color(self.window.hwnd, color(pictures::rgb(&self.rgb)))
                    {
                        self.rgb = format!(
                            "#{:02x}{:02x}{:02x}",
                            chosen & 255,
                            (chosen >> 8) & 255,
                            (chosen >> 16) & 255
                        );
                        self.sync(config);
                    }
                }
                IMPORT => {
                    if let Some(path) = pick_image(self.window.hwnd, &config.root.join("photos")) {
                        self.selected = Some(path);
                        self.loaded_preview = None;
                        self.list(config);
                        self.sync(config);
                    }
                }
                ENABLE_PET | SHOW_PET | WANDER | PROTECT => {
                    let control = match low(event.w) {
                        ENABLE_PET => self.pet_enabled,
                        SHOW_PET => self.pet_visible,
                        WANDER => self.wander,
                        _ => self.protect,
                    };
                    set_check(control, !checked(control));
                    self.sync(config);
                }
                APPLY | SAVE => return self.collect(config, low(event.w) == SAVE),
                PASSWORD => return Some(Request::Password),
                ACTIVATE_PRIVACY => return Some(Request::Activate),
                QUIT => return Some(Request::Quit),
                UPDATE => return Some(Request::Update),
                id @ FIRST_PET_ACTION..=222 => {
                    return Some(Request::Pet(
                        [Action::Eat, Action::Play, Action::Sleep, Action::Home]
                            [(id - FIRST_PET_ACTION) as usize],
                    ));
                }
                _ => {}
            },
            _ => {}
        }
        None
    }
}
