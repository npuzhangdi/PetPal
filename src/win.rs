use crate::state::{Result, wide};
use image::RgbaImage;
use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},
    ffi::OsString,
    mem::transmute,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    sync::OnceLock,
};
use windows_sys::Win32::System::LibraryLoader::GetProcAddress;
pub use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::Dialogs::*, Controls::*, Input::KeyboardAndMouse::*, Shell::*,
        WindowsAndMessaging::*,
    },
};

pub const TRAY: u32 = WM_APP + 1;
pub const ACTIVATE: u32 = WM_APP + 2;
pub const TASKBAR: u32 = WM_APP + 3;
static TASKBAR_CREATED: OnceLock<u32> = OnceLock::new();

#[derive(Clone, Copy)]
pub struct Theme {
    pub bg: u32,
    pub card: u32,
    pub fg: u32,
    pub accent: u32,
    pub secondary: u32,
    pub input: u32,
}
const fn rgb(n: u32) -> u32 {
    (n & 0xff) << 16 | n & 0xff00 | n >> 16
}
pub const fn color(c: [u8; 3]) -> u32 {
    c[0] as u32 | (c[1] as u32) << 8 | (c[2] as u32) << 16
}
pub const THEMES: [Theme; 4] = [
    Theme {
        bg: rgb(0x111322),
        card: rgb(0x1b1f31),
        fg: rgb(0xe8f0ff),
        accent: rgb(0x4fc3f7),
        secondary: rgb(0x222944),
        input: rgb(0x232a44),
    },
    Theme {
        bg: rgb(0xf6f8fc),
        card: rgb(0xffffff),
        fg: rgb(0x202331),
        accent: rgb(0x2c82c9),
        secondary: rgb(0xe9eef7),
        input: rgb(0xffffff),
    },
    Theme {
        bg: rgb(0xeefaf5),
        card: rgb(0xffffff),
        fg: rgb(0x183a34),
        accent: rgb(0x13b7a3),
        secondary: rgb(0xdff5ef),
        input: rgb(0xffffff),
    },
    Theme {
        bg: rgb(0x0d1726),
        card: rgb(0x111f33),
        fg: rgb(0xeaf6ff),
        accent: rgb(0x38a8d8),
        secondary: rgb(0x16293d),
        input: rgb(0x101d2d),
    },
];

#[derive(Clone, Copy)]
pub struct BoxAt(pub i32, pub i32, pub i32, pub i32);

impl BoxAt {
    fn rect(self, hwnd: HWND) -> RECT {
        let Self(x, y, w, h) = self;
        RECT {
            left: px(hwnd, x),
            top: px(hwnd, y),
            right: px(hwnd, x + w),
            bottom: px(hwnd, y + h),
        }
    }
}

pub struct Dib {
    w: i32,
    h: i32,
    pixels: Vec<u8>,
}

impl Dib {
    pub fn new(image: RgbaImage) -> Self {
        let (w, h) = image.dimensions();
        let mut pixels = image.into_raw();
        for rgba in pixels.chunks_exact_mut(4) {
            let a = rgba[3] as u16;
            rgba.swap(0, 2);
            for channel in &mut rgba[..3] {
                *channel = ((u16::from(*channel) * a + 127) / 255) as u8;
            }
        }
        Self {
            w: w as i32,
            h: h as i32,
            pixels,
        }
    }

    fn with_dc(&self, callback: impl FnOnce(HDC)) {
        with_bitmap(self.w, self.h, |dc, bits| {
            bits.copy_from_slice(&self.pixels);
            callback(dc);
        });
    }

    fn draw(&self, dc: HDC, rect: RECT, fit: bool) {
        let (mut w, mut h) = (rect.right - rect.left, rect.bottom - rect.top);
        if w <= 0 || h <= 0 {
            return;
        }
        let (mut x, mut y) = (rect.left, rect.top);
        if fit {
            let ratio = (w as f64 / self.w as f64).min(h as f64 / self.h as f64);
            let (scaled_w, scaled_h) = (
                (self.w as f64 * ratio).round() as i32,
                (self.h as f64 * ratio).round() as i32,
            );
            x += (w - scaled_w) / 2;
            y += (h - scaled_h) / 2;
            (w, h) = (scaled_w, scaled_h);
        }
        self.with_dc(|source| unsafe {
            AlphaBlend(dc, x, y, w, h, source, 0, 0, self.w, self.h, blend());
        });
    }

    pub fn layered(&self, window: HWND) {
        self.with_dc(|source| unsafe {
            UpdateLayeredWindow(
                window,
                null_mut(),
                null(),
                &SIZE {
                    cx: self.w,
                    cy: self.h,
                },
                source,
                &POINT { x: 0, y: 0 },
                0,
                &blend(),
                ULW_ALPHA,
            );
        });
    }
}

fn blend() -> BLENDFUNCTION {
    BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    }
}

fn with_bitmap(w: i32, h: i32, callback: impl FnOnce(HDC, &mut [u8])) {
    if w <= 0 || h <= 0 {
        return;
    }
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            return;
        }
        let mut pixels = null_mut();
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut pixels, null_mut(), 0);
        if !bitmap.is_null() && !pixels.is_null() {
            let previous = SelectObject(dc, bitmap);
            let contents = std::slice::from_raw_parts_mut(
                pixels.cast::<u8>(),
                (w as usize) * (h as usize) * 4,
            );
            callback(dc, contents);
            SelectObject(dc, previous);
        }
        if !bitmap.is_null() {
            DeleteObject(bitmap);
        }
        DeleteDC(dc);
    }
}

// Draw into an opaque mask first so GDI text can be composited into transparent pet sprites.
pub fn text_mask(text: &str, w: i32, h: i32, size: i32, rgb: [u8; 3]) -> RgbaImage {
    let mut result = RgbaImage::new(w.max(0) as u32, h.max(0) as u32);
    with_bitmap(w, h, |dc, mask| unsafe {
        mask.fill(0);
        let font = font(size, false);
        let old = SelectObject(dc, font);
        let mut rect = RECT {
            left: 2,
            top: 0,
            right: w - 2,
            bottom: h,
        };
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, 0xffffff);
        let text = wide(text);
        // Measure twoline labels and place them vertically in the bubble.
        let mut measured = rect;
        DrawTextW(
            dc,
            text.as_ptr(),
            -1,
            &mut measured,
            DT_CALCRECT | DT_CENTER | DT_WORDBREAK | DT_NOPREFIX,
        );
        rect.top = (h - (measured.bottom - measured.top)).max(0) / 2;
        DrawTextW(
            dc,
            text.as_ptr(),
            -1,
            &mut rect,
            DT_CENTER | DT_WORDBREAK | DT_NOPREFIX,
        );
        GdiFlush();
        for (pixel, source) in result.pixels_mut().zip(mask.chunks_exact(4)) {
            *pixel = image::Rgba([
                rgb[0],
                rgb[1],
                rgb[2],
                source[0].max(source[1]).max(source[2]),
            ]);
        }
        SelectObject(dc, old);
        DeleteObject(font);
    });
    result
}

pub enum Shape {
    Fill(BoxAt, u32, i32),
    Text(BoxAt, String, u32, i32, bool, bool),
    Picture(BoxAt, std::rc::Rc<Dib>, bool),
    Full(std::rc::Rc<Dib>),
}

struct Visual {
    theme: Theme,
    background: u32,
    brush: HBRUSH,
    input: HBRUSH,
    font: HFONT,
    shapes: Vec<Shape>,
    draggable: bool,
}

impl Drop for Visual {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.brush);
            DeleteObject(self.input);
            DeleteObject(self.font);
        }
    }
}

#[derive(Clone, Copy)]
pub struct Event {
    pub window: HWND,
    pub msg: u32,
    pub w: WPARAM,
    pub l: LPARAM,
}

thread_local! {
    static VISUALS: RefCell<HashMap<HWND, Visual>> = RefCell::new(HashMap::new());
    static EVENTS: RefCell<VecDeque<Event>> = const { RefCell::new(VecDeque::new()) };
}

fn post_event(window: HWND, msg: u32, w: WPARAM, l: LPARAM) {
    EVENTS.with_borrow_mut(|events| events.push_back(Event { window, msg, w, l }));
}

pub fn event() -> Option<Event> {
    EVENTS.with_borrow_mut(VecDeque::pop_front)
}

fn window_dpi(hwnd: HWND) -> i32 {
    type GetWindowDpi = unsafe extern "system" fn(HWND) -> u32;
    static GET_WINDOW_DPI: OnceLock<Option<GetWindowDpi>> = OnceLock::new();
    let get_dpi = GET_WINDOW_DPI.get_or_init(|| unsafe {
        let user32 = GetModuleHandleW(wide("user32.dll").as_ptr());
        // This export first appeared in Windows 10 Anniversary Update.
        if user32.is_null() {
            return None;
        }
        GetProcAddress(user32, c"GetDpiForWindow".as_ptr().cast())
            .map(|address| transmute::<unsafe extern "system" fn() -> isize, GetWindowDpi>(address))
    });
    if let Some(get_dpi) = get_dpi {
        let dpi = unsafe { get_dpi(hwnd) };
        if dpi != 0 {
            return dpi.max(96) as i32;
        }
    }
    unsafe {
        let screen = GetDC(null_mut());
        if screen.is_null() {
            return 96;
        }
        let dpi = GetDeviceCaps(screen, LOGPIXELSX as i32);
        ReleaseDC(null_mut(), screen);
        dpi.max(96)
    }
}

pub fn px(hwnd: HWND, n: i32) -> i32 {
    let dpi = window_dpi(hwnd);
    (n * dpi + n.signum() * 48) / 96
}

pub fn logical(hwnd: HWND, n: i32) -> i32 {
    let dpi = window_dpi(hwnd);
    (n * 96 + n.signum() * dpi / 2) / dpi
}

fn font(size: i32, bold: bool) -> HFONT {
    unsafe {
        CreateFontW(
            -size,
            0,
            0,
            0,
            if bold { 700 } else { 400 },
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            ANTIALIASED_QUALITY as u32,
            0,
            wide("Microsoft YaHei UI").as_ptr(),
        )
    }
}

fn fill(dc: HDC, rect: RECT, color: u32, radius: i32) {
    unsafe {
        let brush = CreateSolidBrush(color);
        if radius > 0 {
            let old = SelectObject(dc, brush);
            let old_pen = SelectObject(dc, GetStockObject(NULL_PEN));
            RoundRect(
                dc,
                rect.left,
                rect.top,
                rect.right,
                rect.bottom,
                radius * 2,
                radius * 2,
            );
            SelectObject(dc, old_pen);
            SelectObject(dc, old);
        } else {
            FillRect(dc, &rect, brush);
        }
        DeleteObject(brush);
    }
}

fn paint(window: HWND) {
    unsafe {
        let mut state = PAINTSTRUCT::default();
        let dc = BeginPaint(window, &mut state);
        VISUALS.with_borrow(|layers| {
            let Some(visual) = layers.get(&window) else {
                return;
            };
            let bounds = client(window);
            FillRect(dc, &bounds, visual.brush);
            for shape in &visual.shapes {
                match shape {
                    Shape::Fill(rect, c, radius) => {
                        fill(dc, rect.rect(window), *c, px(window, *radius))
                    }
                    Shape::Picture(rect, image, fit) => image.draw(dc, rect.rect(window), *fit),
                    Shape::Full(image) => image.draw(dc, bounds, false),
                    Shape::Text(rect, text, c, sz, bold, center) => {
                        let heading = font(px(window, *sz), *bold);
                        let old = SelectObject(dc, heading);
                        let mut rect = rect.rect(window);
                        SetTextColor(dc, *c);
                        SetBkMode(dc, TRANSPARENT as i32);
                        let flags = DT_NOPREFIX
                            | DT_SINGLELINE
                            | DT_VCENTER
                            | if *center { DT_CENTER } else { 0 };
                        DrawTextW(dc, wide(text).as_ptr(), -1, &mut rect, flags);
                        SelectObject(dc, old);
                        DeleteObject(heading);
                    }
                }
            }
        });
        EndPaint(window, &state);
    }
}

fn draw_button(window: HWND, item: &DRAWITEMSTRUCT) {
    VISUALS.with_borrow(|layers| {
        let Some(visual) = layers.get(&window) else {
            return;
        };
        let t = visual.theme;
        let mut rect = item.rcItem;
        let dc = item.hDC;
        let text = wide(text(item.hwndItem));
        unsafe {
            let flag = GetWindowLongPtrW(item.hwndItem, GWLP_USERDATA);
            let old = SelectObject(dc, visual.font);
            SetBkMode(dc, TRANSPARENT as i32);
            fill(dc, rect, visual.background, 0);
            let centered = if flag == 1 || flag == 2 {
                let y = rect.top + (rect.bottom - rect.top - px(window, 15)) / 2;
                let mut mark = RECT {
                    left: rect.left,
                    top: y,
                    right: rect.left + px(window, 15),
                    bottom: y + px(window, 15),
                };
                fill(dc, mark, t.accent, px(window, 3));
                if flag == 2 {
                    SetTextColor(dc, 0x201710);
                    DrawTextW(
                        dc,
                        wide("✓").as_ptr(),
                        -1,
                        &mut mark,
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                    );
                } else {
                    InflateRect(&mut mark, -1, -1);
                    fill(dc, mark, t.input, px(window, 2));
                }
                rect.left += px(window, 22);
                SetTextColor(dc, t.fg);
                false
            } else {
                let selected = item.itemState & (ODS_SELECTED | ODS_DISABLED) != 0;
                let c = if flag == 4 {
                    t.card
                } else if selected || flag == 3 {
                    t.secondary
                } else {
                    t.accent
                };
                fill(dc, rect, c, px(window, 8));
                SetTextColor(
                    dc,
                    if flag == 4 {
                        t.accent
                    } else if selected || flag == 3 {
                        t.fg
                    } else {
                        0x000000
                    },
                );
                true
            };
            DrawTextW(
                dc,
                text.as_ptr(),
                -1,
                &mut rect,
                DT_SINGLELINE
                    | DT_VCENTER
                    | DT_NOPREFIX
                    | DT_END_ELLIPSIS
                    | if centered { DT_CENTER } else { 0 },
            );
            if item.itemState & ODS_FOCUS != 0 {
                let mut focus = item.rcItem;
                InflateRect(&mut focus, -2, -2);
                DrawFocusRect(dc, &focus);
            }
            SelectObject(dc, old);
        }
    });
}

pub fn point(l: isize) -> POINT {
    POINT {
        x: l as i16 as i32,
        y: (l >> 16) as i16 as i32,
    }
}
pub fn low(w: usize) -> u16 {
    w as u16
}
pub fn high(w: usize) -> u16 {
    (w >> 16) as u16
}

unsafe extern "system" fn procedure(window: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            paint(window);
            return 0;
        }
        WM_ERASEBKGND => return 1,
        WM_DRAWITEM if l != 0 => {
            let item = unsafe { &*(l as *const DRAWITEMSTRUCT) };
            if item.CtlType == ODT_BUTTON {
                draw_button(window, item);
                return 1;
            }
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            let brush = VISUALS.with_borrow(|layers| {
                layers.get(&window).map(|visual| {
                    let input = msg != WM_CTLCOLORSTATIC || class(l as HWND) == "Edit";
                    unsafe {
                        SetTextColor(w as HDC, visual.theme.fg);
                        SetBkMode(w as HDC, if input { OPAQUE } else { TRANSPARENT } as i32);
                        if input {
                            SetBkColor(w as HDC, visual.theme.input);
                            visual.input
                        } else {
                            visual.brush
                        }
                    }
                })
            });
            if let Some(brush) = brush {
                return brush as LRESULT;
            }
        }
        WM_NCHITTEST => {
            let drag =
                VISUALS.with_borrow(|layers| layers.get(&window).is_some_and(|v| v.draggable));
            if drag {
                let mut p = point(l);
                unsafe {
                    ScreenToClient(window, &mut p);
                }
                if p.y >= 0 && p.y < px(window, 72) && p.x < client(window).right - px(window, 175)
                {
                    return HTCAPTION as isize;
                }
            }
        }
        WM_DPICHANGED => {
            let rect = unsafe { *(l as *const RECT) };
            unsafe {
                SetWindowPos(
                    window,
                    null_mut(),
                    rect.left,
                    rect.top,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            post_event(window, msg, w, 0);
            return 0;
        }
        WM_COMMAND | WM_CLOSE | WM_MOUSEWHEEL | WM_HSCROLL | WM_VSCROLL | WM_KEYDOWN
        | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONDOWN | WM_RBUTTONUP | WM_MOUSEMOVE
        | WM_MOUSELEAVE | WM_CAPTURECHANGED | WM_DISPLAYCHANGE | WM_SIZE | WM_SHOWWINDOW | TRAY
        | ACTIVATE => {
            post_event(window, msg, w, l);
            if msg != WM_SIZE && msg != WM_SHOWWINDOW {
                return 0;
            }
        }
        WM_MOUSEACTIVATE if class(window) == "PetPal.Pet" => return MA_NOACTIVATE as isize,
        WM_TIMER => return 0,
        _ => {
            let taskbar = *TASKBAR_CREATED
                .get_or_init(|| unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) });
            if taskbar != 0 && msg == taskbar {
                post_event(window, TASKBAR, w, l);
                return 0;
            }
        }
    }
    unsafe { DefWindowProcW(window, msg, w, l) }
}

pub struct Window {
    pub hwnd: HWND,
}

impl Window {
    pub fn new(
        class: &str,
        title: &str,
        style: u32,
        extended: u32,
        w: i32,
        h: i32,
        owner: HWND,
    ) -> Result<Self> {
        let class = wide(class);
        let title = wide(title);
        unsafe {
            let m = GetModuleHandleW(null());
            let kind = WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: m,
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                hIcon: LoadIconW(m, 1 as *const u16),
                lpszClassName: class.as_ptr(),
                ..Default::default()
            };
            RegisterClassW(&kind);
            let hwnd = CreateWindowExW(
                extended,
                class.as_ptr(),
                title.as_ptr(),
                style,
                0,
                0,
                w,
                h,
                owner,
                null_mut(),
                m,
                null(),
            );
            if hwnd.is_null() {
                return Err("无法创建 PetPal 窗口".into());
            }
            Ok(Self { hwnd })
        }
    }

    pub fn themed(&self, theme: usize, custom: Option<u32>, drag: bool) {
        let t = THEMES[theme];
        let background = custom.unwrap_or(t.bg);
        unsafe {
            let next_font = font(px(self.hwnd, 13), false);
            let mut child = GetWindow(self.hwnd, GW_CHILD);
            while !child.is_null() {
                SendMessageW(child, WM_SETFONT, next_font as usize, 1);
                child = GetWindow(child, GW_HWNDNEXT);
            }
            let brush = CreateSolidBrush(background);
            let input = CreateSolidBrush(t.input);
            VISUALS.with_borrow_mut(|layers| {
                let shapes = layers
                    .get_mut(&self.hwnd)
                    .map(|v| std::mem::take(&mut v.shapes))
                    .unwrap_or_default();
                layers.insert(
                    self.hwnd,
                    Visual {
                        theme: t,
                        background,
                        brush,
                        input,
                        font: next_font,
                        shapes,
                        draggable: drag,
                    },
                );
            });
            RedrawWindow(
                self.hwnd,
                null(),
                null_mut(),
                RDW_INVALIDATE | RDW_ALLCHILDREN,
            );
        }
    }

    pub fn shapes(&self, shapes: Vec<Shape>) {
        VISUALS.with_borrow_mut(|layers| {
            if let Some(v) = layers.get_mut(&self.hwnd) {
                v.shapes = shapes;
            }
        });
        unsafe {
            InvalidateRect(self.hwnd, null(), 0);
        }
    }

    pub fn child(&self, class: &str, text: &str, styles: u32, id: u16) -> HWND {
        unsafe {
            let hwnd = CreateWindowExW(
                0,
                wide(class).as_ptr(),
                wide(text).as_ptr(),
                WS_CHILD | WS_VISIBLE | styles,
                0,
                0,
                0,
                0,
                self.hwnd,
                id as HMENU,
                null_mut(),
                null(),
            );
            if let Some(font) = VISUALS.with_borrow(|layers| layers.get(&self.hwnd).map(|v| v.font))
            {
                SendMessageW(hwnd, WM_SETFONT, font as usize, 0);
            }
            hwnd
        }
    }

    pub fn label(&self, text: &str) -> HWND {
        self.child("Static", text, 0, 0)
    }

    pub fn button(&self, text: &str, id: u16) -> HWND {
        self.child("Button", text, WS_TABSTOP | BS_OWNERDRAW as u32, id)
    }

    pub fn edit(&self, hint: &str, id: u16) -> HWND {
        let control = self.child(
            "Edit",
            "",
            WS_TABSTOP | WS_BORDER | ES_PASSWORD as u32 | ES_AUTOHSCROLL as u32,
            id,
        );
        unsafe {
            SendMessageW(control, EM_SETCUEBANNER, 1, wide(hint).as_ptr() as isize);
            SendMessageW(control, EM_SETLIMITTEXT, 128, 0);
            SendMessageW(
                control,
                EM_SETMARGINS,
                (EC_LEFTMARGIN | EC_RIGHTMARGIN) as usize,
                (px(self.hwnd, 7) | px(self.hwnd, 7) << 16) as isize,
            );
        }
        control
    }

    pub fn checkbox(&self, text: &str, id: u16) -> HWND {
        let child = self.button(text, id);
        set_check(child, false);
        child
    }

    pub fn combo(&self, id: u16, values: &[&str]) -> HWND {
        let control = self.child(
            "ComboBox",
            "",
            WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32 | CBS_HASSTRINGS as u32,
            id,
        );
        for value in values {
            combo_add(control, value);
        }
        select(control, 0);
        control
    }

    pub fn place(&self, child: HWND, at: BoxAt) {
        let rect = at.rect(self.hwnd);
        unsafe {
            MoveWindow(
                child,
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
                1,
            );
        }
    }

    pub fn center(&self, width: i32, height: i32, relative: HWND) {
        let monitor = work_area(if relative.is_null() {
            self.hwnd
        } else {
            relative
        });
        let (w, h) = (px(self.hwnd, width), px(self.hwnd, height));
        unsafe {
            SetWindowPos(
                self.hwnd,
                null_mut(),
                (monitor.left + monitor.right - w) / 2,
                (monitor.top + monitor.bottom - h) / 2,
                w,
                h,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }

    pub fn round(&self) {
        let rect = client(self.hwnd);
        let radius = px(self.hwnd, 36);
        unsafe {
            let region = CreateRoundRectRgn(0, 0, rect.right + 1, rect.bottom + 1, radius, radius);
            if !region.is_null() && SetWindowRgn(self.hwnd, region, 1) == 0 {
                DeleteObject(region);
            }
        }
    }

    pub fn show(&self) {
        unsafe {
            ShowWindow(self.hwnd, SW_SHOWNORMAL);
            SetForegroundWindow(self.hwnd);
            BringWindowToTop(self.hwnd);
        }
    }
    pub fn hide(&self) {
        visible(self.hwnd, false);
    }
    pub fn visible(&self) -> bool {
        unsafe { IsWindowVisible(self.hwnd) != 0 }
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.hwnd);
        }
        VISUALS.with_borrow_mut(|layers| {
            layers.remove(&self.hwnd);
        });
    }
}

pub fn client(window: HWND) -> RECT {
    let mut rect = RECT::default();
    unsafe {
        GetClientRect(window, &mut rect);
    }
    rect
}

pub fn work_area(window: HWND) -> RECT {
    let mut monitor = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        GetMonitorInfoW(
            MonitorFromWindow(window, MONITOR_DEFAULTTOPRIMARY),
            &mut monitor,
        );
    }
    monitor.rcWork
}

pub fn class(window: HWND) -> String {
    let mut text = [0; 64];
    let size = unsafe { GetClassNameW(window, text.as_mut_ptr(), text.len() as i32) };
    String::from_utf16_lossy(&text[..size.max(0) as usize])
}

pub fn visible(window: HWND, visible: bool) {
    unsafe {
        ShowWindow(window, if visible { SW_SHOWNA } else { SW_HIDE });
    }
}
pub fn enabled(window: HWND, enabled: bool) {
    unsafe {
        if (IsWindowEnabled(window) != 0) != enabled {
            EnableWindow(window, enabled.into());
        }
    }
}
pub fn set_read_only(window: HWND, read_only: bool) {
    unsafe {
        let current = GetWindowLongPtrW(window, GWL_STYLE) & ES_READONLY as isize != 0;
        if current != read_only {
            SendMessageW(window, EM_SETREADONLY, read_only.into(), 0);
        }
    }
}
pub fn focus(window: HWND) {
    unsafe {
        SetFocus(window);
    }
}

pub fn text(window: HWND) -> String {
    unsafe {
        let size = GetWindowTextLengthW(window).max(0);
        let mut data = vec![0; size as usize + 1];
        let length = GetWindowTextW(window, data.as_mut_ptr(), data.len() as i32).max(0);
        String::from_utf16_lossy(&data[..length as usize])
    }
}

pub fn set_text(window: HWND, value: &str) {
    if text(window) != value {
        unsafe {
            SetWindowTextW(window, wide(value).as_ptr());
        }
    }
}

pub fn cursor() -> POINT {
    let mut p = POINT::default();
    unsafe {
        GetCursorPos(&mut p);
    }
    p
}

pub fn send(window: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { SendMessageW(window, msg, w, l) }
}

pub fn selected(control: HWND) -> usize {
    send(control, CB_GETCURSEL, 0, 0).max(0) as usize
}
pub fn select(control: HWND, index: usize) {
    send(control, CB_SETCURSEL, index, 0);
}
pub fn combo_add(control: HWND, value: &str) {
    send(control, CB_ADDSTRING, 0, wide(value).as_ptr() as isize);
}

pub fn set_check(control: HWND, value: bool) {
    unsafe {
        SetWindowLongPtrW(control, GWLP_USERDATA, if value { 2 } else { 1 });
        InvalidateRect(control, null(), 0);
    }
}
pub fn checked(control: HWND) -> bool {
    unsafe { GetWindowLongPtrW(control, GWLP_USERDATA) == 2 }
}
pub fn tab_style(control: HWND, value: bool) {
    unsafe {
        SetWindowLongPtrW(control, GWLP_USERDATA, if value { 4 } else { 3 });
        InvalidateRect(control, null(), 0);
    }
}

pub fn question(owner: HWND, title: &str, text: &str, flags: u32) -> i32 {
    unsafe {
        MessageBoxW(
            owner,
            wide(text).as_ptr(),
            wide(title).as_ptr(),
            flags | if owner.is_null() { MB_TOPMOST } else { 0 },
        )
    }
}

pub fn warn(owner: HWND, text: &str) {
    question(owner, "PetPal", text, MB_OK | MB_ICONWARNING);
}

pub fn browse(owner: HWND, url: &str) {
    let result = unsafe {
        ShellExecuteW(
            owner,
            wide("open").as_ptr(),
            wide(url).as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    if result as usize <= 32 {
        warn(owner, "无法打开默认浏览器");
    }
}

pub fn pick_image(owner: HWND, folder: &Path) -> Option<PathBuf> {
    let mut name = vec![0u16; 32768];
    let filter = wide("图片 (*.png;*.jpg;*.jpeg;*.bmp;*.webp)\0*.png;*.jpg;*.jpeg;*.bmp;*.webp\0");
    let directory = wide(folder);
    let title = wide("导入隐私屏图片");
    let mut dialog = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: filter.as_ptr(),
        lpstrFile: name.as_mut_ptr(),
        nMaxFile: name.len() as u32,
        lpstrInitialDir: directory.as_ptr(),
        lpstrTitle: title.as_ptr(),
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_EXPLORER | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    if unsafe { GetOpenFileNameW(&mut dialog) } == 0 {
        return None;
    }
    let end = name.iter().position(|&c| c == 0).unwrap_or(name.len());
    Some(OsString::from_wide(&name[..end]).into())
}

pub fn pick_color(owner: HWND, color: u32) -> Option<u32> {
    let mut colors = [0; 16];
    let mut dialog = CHOOSECOLORW {
        lStructSize: size_of::<CHOOSECOLORW>() as u32,
        hwndOwner: owner,
        rgbResult: color,
        lpCustColors: colors.as_mut_ptr(),
        Flags: CC_RGBINIT | CC_FULLOPEN,
        ..Default::default()
    };
    (unsafe { ChooseColorW(&mut dialog) } != 0).then_some(dialog.rgbResult)
}

pub fn menu_item(menu: HMENU, id: usize, text: &str, flags: u32) {
    unsafe {
        AppendMenuW(menu, flags, id, wide(text).as_ptr());
    }
}

pub fn popup(window: HWND, menu: HMENU) -> i32 {
    let p = cursor();
    unsafe {
        SetForegroundWindow(window);
        let n = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
            p.x,
            p.y,
            0,
            window,
            null(),
        );
        DestroyMenu(menu);
        PostMessageW(window, WM_NULL, 0, 0);
        n
    }
}
