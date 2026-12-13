use crate::{
    pictures,
    state::{CLOTHES_NAMES, Config, PET_NAMES, PETS, Result, Values, random},
    win::*,
};
use image::{
    Pixel, Rgba, RgbaImage,
    imageops::{FilterType, flip_horizontal, overlay, resize},
};
use std::{
    path::PathBuf,
    ptr::null_mut,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq)]
enum State {
    Idle,
    Wander,
    Sleep,
    Eat,
    Play,
    Privacy,
}
#[derive(Clone, Copy)]
pub enum Action {
    Eat,
    Play,
    Sleep,
    Home,
}

struct ChaseLayout {
    x: i32,
    y: i32,
    side: i32,
    left: bool,
    ball: (i32, i32, i32),
}

pub struct Pet {
    pub window: Window,
    root: PathBuf,
    appearance: Values,
    frames: [Option<RgbaImage>; 6],
    eating: [Option<RgbaImage>; 3],
    chasing: [Option<RgbaImage>; 3],
    state: State,
    shown: bool,
    last_state: Instant,
    last_anim: Instant,
    until: Instant,
    bubble: Option<(String, Instant)>,
    frame: usize,
    frame_step: u32,
    game_step: u32,
    phase: f64,
    left: bool,
    target: POINT,
    walk: [f64; 2],
    dragging: Option<(POINT, POINT)>,
    hovered: bool,
    strict: bool,
}

fn between(a: i32, b: i32) -> i32 {
    let dice = u32::from_le_bytes(random::<4>().unwrap_or([0; 4]));
    a + (dice % (b - a + 1) as u32) as i32
}

fn chase_layout(w: i32, h: i32, phase: f64, side: i32) -> ChaseLayout {
    let motion = phase * 2.0;
    let pursuit = motion - 0.55;
    let travel = f64::from((w - side) / 2 - 2);
    let ground = h - 24;
    let ball_size = (w / 7).clamp(12, 25);
    let ball_travel = f64::from((w - ball_size) / 2 - 5);
    let ball_x = f64::from(w - ball_size) / 2.0 + motion.sin() * ball_travel;
    let ball_y = ground - ball_size - (f64::from(w) * 0.13 * (motion * 2.0).sin().abs()) as i32;
    ChaseLayout {
        x: (f64::from(w - side) / 2.0 + pursuit.sin() * travel).round() as i32,
        y: ground - side + 3 - ((motion * 2.0).sin().abs() * 3.0) as i32,
        side,
        left: pursuit.cos() < 0.0,
        ball: (ball_x.round() as i32, ball_y, ball_size),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chase_follows_the_ball_in_both_directions_within_the_pet_window() {
        for w in [80, 160, 260] {
            let h = w + 30;
            let side = (w - 4) * 7 / 10;
            let right = chase_layout(w, h, 0.275, side);
            let left = chase_layout(w, h, 0.275 + std::f64::consts::FRAC_PI_2, side);
            assert!(!right.left && left.left);
            assert!(right.ball.0 + right.ball.2 / 2 > right.x + side / 2);
            assert!(left.ball.0 + left.ball.2 / 2 < left.x + side / 2);
            for step in 0..128 {
                let layout =
                    chase_layout(w, h, f64::from(step) * std::f64::consts::TAU / 128.0, side);
                let (x, y, length) = layout.ball;
                assert!(layout.x >= 0 && layout.x + side <= w);
                assert!(layout.y >= 0 && layout.y + side <= h);
                assert!(x >= 0 && x + length <= w);
                assert!(y >= 0 && y + length < h - 23);
            }
        }
    }
}

fn draw_shape(
    image: &mut RgbaImage,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    radius: f32,
    color: [u8; 4],
    ellipse: bool,
) {
    if w <= 0 || h <= 0 {
        return;
    }
    for py in y.max(0)..(y + h).min(image.height() as i32) {
        for px in x.max(0)..(x + w).min(image.width() as i32) {
            let xf = (px - x) as f32 + 0.5;
            let yf = (py - y) as f32 + 0.5;
            let (dx, dy) = if ellipse {
                (2.0 * xf / w as f32 - 1.0, 2.0 * yf / h as f32 - 1.0)
            } else if radius > 0.0 {
                (
                    (xf - xf.clamp(radius, w as f32 - radius)) / radius,
                    (yf - yf.clamp(radius, h as f32 - radius)) / radius,
                )
            } else {
                (0.0, 0.0)
            };
            if dx * dx + dy * dy <= 1.0 {
                image
                    .get_pixel_mut(px as u32, py as u32)
                    .blend(&Rgba(color));
            }
        }
    }
}

impl Pet {
    pub fn new(config: &Config) -> Result<Self> {
        let appearance = config.values.clone();
        let window = Window::new(
            "PetPal.Pet",
            "PetPal · 桌面宠物",
            WS_POPUP,
            WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            appearance.size,
            appearance.size + 30,
            null_mut(),
        )?;
        let now = Instant::now();
        let mut result = Self {
            window,
            root: config.root.clone(),
            appearance,
            frames: Default::default(),
            eating: Default::default(),
            chasing: Default::default(),
            state: State::Idle,
            shown: false,
            last_state: now,
            last_anim: now,
            until: now,
            bubble: None,
            frame: 0,
            frame_step: 0,
            game_step: 0,
            phase: 0.0,
            left: false,
            target: POINT::default(),
            walk: [0.0; 2],
            dragging: None,
            hovered: false,
            strict: false,
        };
        result.load();
        let loaded = result.frames.iter().filter(|frame| frame.is_some()).count();
        if loaded == 0 {
            let folder = result.root.join("assets/pets");
            let message = format!(
                "宠物素材缺失，桌面宠物无法显示。\n请检查素材目录：{}",
                folder.display()
            );
            config.log(&format!("宠物素材缺失：{}", folder.display()));
            warn(result.window.hwnd, &message);
        }
        result.den();
        Ok(result)
    }

    fn load(&mut self) {
        let folder = self
            .root
            .join("assets/pets")
            .join(PETS[self.appearance.pet]);
        let body = (self.appearance.size - 4) as u32;
        self.frames = std::array::from_fn(|i| {
            let name = match i {
                4 => "standing.png".into(),
                5 => "sleeping.png".into(),
                _ => format!("frame_{i:02}.png"),
            };
            pictures::preview(&folder.join(name), body, body)
        });
        let action_frames = |prefix: &str, side| {
            std::array::from_fn(|i| {
                pictures::preview(&folder.join(format!("{prefix}_{i:02}.png")), side, side)
            })
        };
        self.eating = action_frames("eat", body);
        self.chasing = action_frames("play", body * 7 / 10);
    }

    pub fn apply(&mut self, config: &Config) {
        let animal_changed = self.appearance.pet != config.values.pet;
        let size_changed = self.appearance.size != config.values.size;
        self.appearance = config.values.clone();
        if animal_changed || size_changed {
            self.load();
        }
        if animal_changed {
            self.frame = 0;
            self.bubble = None;
            self.den();
        }
        if !self.appearance.wander && self.state == State::Wander {
            self.perform(Action::Home);
        }
        self.render();
    }

    pub fn show(&mut self, on: bool) {
        if self.shown == on {
            return;
        }
        self.shown = on;
        if on {
            self.last_anim = Instant::now();
            self.last_state = self.last_anim;
            self.render();
            visible(self.window.hwnd, true);
        } else {
            if self.dragging.take().is_some() {
                unsafe {
                    ReleaseCapture();
                }
            }
            self.hovered = false;
            self.window.hide();
        }
    }

    fn position(&self) -> RECT {
        let mut area = RECT::default();
        unsafe {
            GetWindowRect(self.window.hwnd, &mut area);
        }
        area
    }

    fn move_to(&self, x: i32, y: i32) {
        unsafe {
            SetWindowPos(
                self.window.hwnd,
                null_mut(),
                x,
                y,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER,
            );
        }
    }

    fn den(&self) {
        let area = work_area(self.window.hwnd);
        self.move_to(
            area.right - px(self.window.hwnd, self.appearance.size + 24),
            area.bottom - px(self.window.hwnd, self.appearance.size + 54),
        );
    }

    fn center(&self) {
        let area = work_area(self.window.hwnd);
        self.move_to(
            (area.left + area.right - px(self.window.hwnd, self.appearance.size)) / 2,
            (area.top + area.bottom - px(self.window.hwnd, self.appearance.size + 30)) / 2,
        );
    }

    fn speak(&mut self, text: impl Into<String>) {
        self.bubble = Some((text.into(), Instant::now() + Duration::from_secs(5)));
        self.render();
    }

    fn say(&mut self, lines: &[&str]) {
        self.speak(lines[between(0, lines.len() as i32 - 1) as usize]);
    }

    pub fn perform(&mut self, action: Action) {
        self.den();
        let duration = match action {
            Action::Eat => {
                self.state = State::Eat;
                self.game_step = 0;
                self.say(&["开饭啦！", "饿死我了，吃饭吃饭～", "干饭时间！"]);
                between(8, 14)
            }
            Action::Play => {
                self.state = State::Play;
                self.game_step = 0;
                self.say(&["一起玩球～", "追个小球！"]);
                between(8, 14)
            }
            Action::Sleep => {
                self.state = State::Sleep;
                self.say(&["zzZ…", "好困啊，先睡会儿…", "睡个午觉"]);
                between(15, 30)
            }
            Action::Home => {
                self.state = State::Idle;
                self.bubble = None;
                self.render();
                between(15, 30)
            }
        };
        self.until = Instant::now() + Duration::from_secs(duration as u64);
    }

    pub fn privacy(&mut self, on: bool) {
        self.strict = false;
        self.state = if on { State::Privacy } else { State::Idle };
        if on {
            self.center();
            self.speak("主人开隐私屏了～");
        } else {
            self.den();
        }
    }

    pub fn accepted(&mut self) {
        self.frame = 0;
        self.strict = false;
        self.state = State::Idle;
        self.say(&["耶！主人回来啦～", "密码对！欢迎回来！", "终于啦！抱抱～"]);
    }

    pub fn wrong(&mut self, n: u64) {
        self.strict = true;
        self.frame = 0;
        self.state = State::Privacy;
        if n >= 3 {
            self.speak("还需要正确密码哦");
        } else {
            self.say(&[
                "密码错啦，你是谁？",
                "你是谁？在干什么，赶紧走！",
                "请确认你的隐私密码",
            ]);
        }
    }

    pub fn activity(&mut self) {
        if self.state == State::Privacy && !self.strict {
            self.center();
            self.say(&[
                "主人，你回来了吗？",
                "咦？主人？快输入密码～",
                "检测到有人，输入密码解锁",
            ]);
        }
    }

    fn decide(&mut self, now: Instant) {
        let dice = between(0, 99);
        if dice < 30 && self.appearance.wander {
            let area = work_area(self.window.hwnd);
            let margin = px(self.window.hwnd, 12);
            self.state = State::Wander;
            self.target = POINT {
                x: between(
                    area.left + margin,
                    (area.right - px(self.window.hwnd, self.appearance.size) - margin)
                        .max(area.left + margin),
                ),
                y: between(
                    area.top + margin,
                    (area.bottom - px(self.window.hwnd, self.appearance.size + 30) - margin)
                        .max(area.top + margin),
                ),
            };
            self.until = now + Duration::from_secs(between(30, 60) as u64);
        } else if dice < 48 {
            self.perform(Action::Eat);
        } else if dice < 66 {
            self.perform(Action::Play);
        } else if dice < 80 {
            self.perform(Action::Sleep);
        } else {
            self.perform(Action::Home);
        }
    }

    fn step(&mut self, ms: u32) {
        let rect = self.position();
        if (self.walk[0].round() as i32, self.walk[1].round() as i32) != (rect.left, rect.top) {
            self.walk = [f64::from(rect.left), f64::from(rect.top)];
        }
        let dx = f64::from(self.target.x) - self.walk[0];
        let dy = f64::from(self.target.y) - self.walk[1];
        let distance = dx.hypot(dy);
        if distance < f64::from(px(self.window.hwnd, 10)) {
            self.perform(Action::Home);
            return;
        }
        let step = f64::from(px(self.window.hwnd, 6)) * f64::from(ms) / 160.0;
        self.left = dx < 0.0;
        self.walk[0] += dx / distance * step;
        self.walk[1] += dy / distance * step;
        self.move_to(self.walk[0].round() as i32, self.walk[1].round() as i32);
    }

    pub fn tick(&mut self) {
        if !self.shown {
            return;
        }
        let now = Instant::now();
        if (now - self.last_state).as_millis() >= 1000 {
            self.last_state = now;
            if now > self.until && self.state != State::Privacy {
                self.decide(now);
            }
        }
        let min = if matches!(self.state, State::Wander | State::Play) || self.appearance.mood == 2
        {
            33
        } else {
            160
        };
        let elapsed = (now - self.last_anim).as_millis();
        if elapsed < min {
            return;
        }
        let ms = elapsed.min(min + 50) as u32;
        self.last_anim = now;
        self.frame_step += ms;
        let advance = self.frame_step / 160;
        self.frame_step %= 160;
        self.game_step = (self.game_step + advance) % 3000;
        self.phase = (self.phase + f64::from(ms) * 0.1 / 160.0) % std::f64::consts::TAU;
        if self.state == State::Wander && self.dragging.is_none() {
            self.step(ms);
            self.frame = (self.frame + advance as usize) % 4;
        } else {
            self.frame = 0;
        }
        if self.bubble.as_ref().is_some_and(|(_, time)| now > *time) {
            self.bubble = None;
        }
        self.render();
    }

    fn render(&self) {
        if !self.shown {
            return;
        }
        let w = self.appearance.size;
        let h = w + 30;
        let mut image = RgbaImage::new(w as u32, h as u32);
        if !matches!(self.state, State::Wander | State::Privacy) {
            draw_shape(
                &mut image,
                w - 46,
                h - 52,
                40,
                34,
                14.0,
                [80, 50, 30, 220],
                false,
            );
            draw_shape(
                &mut image,
                w - 44,
                h - 50,
                36,
                30,
                12.0,
                [120, 80, 50, 220],
                false,
            );
            draw_shape(
                &mut image,
                w - 40,
                h - 46,
                28,
                22,
                10.0,
                [180, 130, 90, 220],
                false,
            );
        }
        let eat_frame = [0, 1, 2, 1][(self.game_step % 4) as usize];
        let play_frame = (self.game_step % 3) as usize;
        let feeding = self.eating[eat_frame]
            .as_ref()
            .filter(|_| self.state == State::Eat);
        let running = self.chasing[play_frame]
            .as_ref()
            .filter(|_| self.state == State::Play);
        let bob = if feeding.is_some() {
            0.0
        } else {
            self.phase.sin() * 2.0
        };
        let chase = running.map(|sprite| chase_layout(w, h, self.phase, sprite.width() as i32));
        let left = chase.as_ref().map_or(self.left, |layout| layout.left);
        let index = match self.state {
            State::Sleep => 5,
            State::Wander => self.frame,
            _ => 4,
        };
        if let Some(sprite) = feeding
            .or(running)
            .or(self.frames[index].as_ref())
            .or(self.frames[4].as_ref())
        {
            let (x, y) = if let Some(layout) = &chase {
                (i64::from(layout.x), i64::from(layout.y))
            } else {
                (
                    i64::from((w - sprite.width() as i32) / 2),
                    ((h - sprite.height() as i32) as f64 / 2.0 + bob - 14.0) as i64,
                )
            };
            if left {
                overlay(&mut image, &flip_horizontal(sprite), x, y);
            } else {
                overlay(&mut image, sprite, x, y);
            }
        }
        if self.state == State::Sleep {
            overlay(
                &mut image,
                &text_mask("Zzz", 38, 24, 13, [170, 188, 247]),
                i64::from(w - 40),
                25,
            );
        }
        if matches!(self.state, State::Eat | State::Play) {
            draw_shape(
                &mut image,
                3,
                h - 23,
                w - 6,
                22,
                7.0,
                [25, 32, 48, 210],
                false,
            );
            let label = if self.state == State::Eat {
                "吃饭中"
            } else {
                "玩球中"
            };
            overlay(
                &mut image,
                &text_mask(label, w - 6, 22, 12, [255; 3]),
                3,
                i64::from(h - 23),
            );
        }
        if self.state == State::Eat && feeding.is_none() {
            draw_shape(
                &mut image,
                w / 2 - 24,
                h - 38,
                48,
                18,
                8.0,
                [249, 216, 121, 255],
                false,
            );
            for i in 0..5 {
                draw_shape(
                    &mut image,
                    w / 2 - 17 + i * 7,
                    h - 42 + (self.game_step as i32 + i) % 3,
                    6,
                    6,
                    0.0,
                    [168, 95, 59, 255],
                    true,
                );
            }
        } else if self.state == State::Play {
            let (x, y, size) = if let Some(layout) = &chase {
                layout.ball
            } else {
                (
                    16 + ((w - 46) as f64 * ((self.phase * 2.0).sin() + 1.0) / 2.0) as i32,
                    h - 48 - ((self.phase * 4.0).sin().abs() * 30.0) as i32,
                    22,
                )
            };
            draw_shape(
                &mut image,
                x,
                y,
                size,
                size,
                0.0,
                [107, 210, 234, 255],
                true,
            );
            draw_shape(
                &mut image,
                x + size / 2 - 1,
                y + 1,
                2,
                size - 2,
                1.0,
                [45, 103, 137, 255],
                false,
            );
        }
        let head = self.head_position(feeding.map(|_| eat_frame), running.map(|_| play_frame));
        let (x, y, side) = if let Some(layout) = chase {
            (f64::from(layout.x), f64::from(layout.y), layout.side)
        } else {
            (2.0, 3.0 + bob, w - 4)
        };
        let scale = f64::from(side) / 256.0;
        let hx = x + f64::from(if left { 256 - head.0 } else { head.0 }) * scale;
        let hy = y + f64::from(head.1) * scale;
        self.costume(&mut image, (hx, hy), scale);
        if let Some((text, _)) = &self.bubble {
            draw_shape(
                &mut image,
                3,
                0,
                w - 6,
                48,
                10.0,
                [221, 221, 237, 245],
                false,
            );
            draw_shape(
                &mut image,
                4,
                1,
                w - 8,
                46,
                10.0,
                [255, 255, 255, 240],
                false,
            );
            overlay(
                &mut image,
                &text_mask(text, w - 18, 42, 12, [48, 53, 69]),
                9,
                3,
            );
        }
        let width = px(self.window.hwnd, w) as u32;
        let height = px(self.window.hwnd, h) as u32;
        if (width, height) != (w as u32, h as u32) {
            image = resize(&image, width, height, FilterType::Triangle);
        }
        Dib::new(image).layered(self.window.hwnd);
    }

    fn head_position(&self, eat: Option<usize>, play: Option<usize>) -> (i32, i32) {
        // Head positions for awake and sleeping artwork on the 256 px sprite canvas.
        let (awake, sleeping) = [
            ((182, 100), (184, 177)),
            ((174, 84), (185, 188)),
            ((179, 78), (185, 168)),
            ((166, 111), (172, 160)),
        ][self.appearance.pet];
        if let Some(frame) = eat {
            return [
                [(193, 168), (198, 208), (193, 176)],
                [(191, 148), (193, 192), (188, 163)],
                [(183, 148), (192, 200), (189, 167)],
                [(181, 171), (189, 196), (177, 172)],
            ][self.appearance.pet][frame];
        }
        if let Some(frame) = play {
            return [
                [(204, 167), (205, 183), (193, 171)],
                [(207, 156), (191, 160), (204, 155)],
                [(205, 157), (200, 168), (196, 160)],
                [(195, 168), (191, 180), (195, 161)],
            ][self.appearance.pet][frame];
        }
        if self.state == State::Sleep {
            sleeping
        } else {
            awake
        }
    }

    fn costume(&self, image: &mut RgbaImage, (hx, hy): (f64, f64), scale: f64) {
        let mut mark = |x: i32, y: i32, w: i32, h: i32, r: f32, c: [u8; 4], ellipse: bool| {
            let (w, h) = (
                (f64::from(w) * scale).round().max(1.0) as i32,
                (f64::from(h) * scale).round().max(1.0) as i32,
            );
            let radius = (r * scale as f32).min(w.min(h) as f32 / 2.0);
            draw_shape(
                image,
                (hx + f64::from(x) * scale) as i32,
                (hy + f64::from(y) * scale) as i32,
                w,
                h,
                radius,
                c,
                ellipse,
            );
        };
        match self.appearance.clothing {
            1 => {
                mark(-24, -48, 48, 20, 7.0, [247, 183, 76, 255], false);
                mark(-32, -30, 64, 7, 3.0, [206, 132, 50, 255], false);
            }
            2 => {
                mark(-30, 25, 60, 12, 5.0, [230, 105, 119, 255], false);
                mark(10, 28, 12, 30, 4.0, [230, 105, 119, 255], false);
            }
            3 => {
                mark(-24, 25, 24, 15, 0.0, [237, 141, 211, 255], true);
                mark(0, 25, 24, 15, 0.0, [237, 141, 211, 255], true);
                mark(-5, 28, 10, 10, 0.0, [182, 94, 171, 255], true);
            }
            _ => {}
        }
        if self.state == State::Sleep {
            return;
        }
        if self.appearance.mood == 1 {
            let dark = [39, 52, 67, 255];
            mark(-22, -10, 18, 12, 4.0, dark, false);
            mark(4, -10, 18, 12, 4.0, dark, false);
            mark(-4, -6, 8, 3, 0.0, dark, false);
        } else if self.appearance.mood == 2 {
            for (i, tone) in [
                [255, 124, 169, 255],
                [133, 221, 219, 255],
                [255, 216, 108, 255],
            ]
            .into_iter()
            .enumerate()
            {
                mark(
                    -45 + i as i32 * 40,
                    -52 - ((self.phase + i as f64).sin() * 9.0) as i32,
                    7,
                    9,
                    0.0,
                    tone,
                    true,
                );
            }
        }
    }

    pub fn event(&mut self, event: Event, config: &mut Config) -> Result<()> {
        if !self.shown {
            return Ok(());
        }
        match event.msg {
            WM_LBUTTONDOWN => {
                let r = self.position();
                self.dragging = Some((
                    cursor(),
                    POINT {
                        x: r.left,
                        y: r.top,
                    },
                ));
                unsafe {
                    SetCapture(self.window.hwnd);
                }
            }
            WM_MOUSEMOVE => {
                if !self.hovered {
                    self.hovered = true;
                    let mut info = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: self.window.hwnd,
                        dwHoverTime: 0,
                    };
                    unsafe {
                        TrackMouseEvent(&mut info);
                    }
                    self.speak("看我～");
                }
                if let Some((p, start)) = self.dragging {
                    let now = cursor();
                    self.move_to(start.x + now.x - p.x, start.y + now.y - p.y);
                }
            }
            WM_LBUTTONUP => {
                if let Some((p, _)) = self.dragging.take() {
                    unsafe {
                        ReleaseCapture();
                    }
                    let now = cursor();
                    if (now.x - p.x).abs() + (now.y - p.y).abs() < px(self.window.hwnd, 6) {
                        self.say(&[
                            &format!("{}：戳我一下～", PET_NAMES[self.appearance.pet]),
                            "别戳我啦！",
                            "好痒！",
                        ]);
                    }
                }
            }
            WM_CAPTURECHANGED => self.dragging = None,
            WM_MOUSELEAVE => self.hovered = false,
            WM_RBUTTONUP => self.menu(config)?,
            WM_DPICHANGED => self.render(),
            _ => {}
        }
        Ok(())
    }

    fn menu(&mut self, config: &mut Config) -> Result<()> {
        let (menu, animals, sizes, clothes) = unsafe {
            (
                CreatePopupMenu(),
                CreatePopupMenu(),
                CreatePopupMenu(),
                CreatePopupMenu(),
            )
        };
        for (i, name) in PET_NAMES.iter().enumerate() {
            menu_item(
                animals,
                100 + i,
                &format!("{name} ({})", PETS[i]),
                MF_STRING,
            );
        }
        for (i, name) in CLOTHES_NAMES.iter().enumerate() {
            menu_item(clothes, 200 + i, name, MF_STRING);
        }
        let pixels = [96, 128, 160, 200, 240];
        for (i, size) in pixels.iter().enumerate() {
            menu_item(sizes, 300 + i, &format!("{size}px"), MF_STRING);
        }
        menu_item(menu, animals as usize, "切换动物", MF_POPUP);
        menu_item(
            menu,
            401,
            "自动巡视",
            MF_STRING
                | if self.appearance.wander {
                    MF_CHECKED
                } else {
                    0
                },
        );
        menu_item(menu, sizes as usize, "宠物大小", MF_POPUP);
        for (i, name) in ["回窝", "喂饭", "玩球"].into_iter().enumerate() {
            menu_item(menu, 402 + i, name, MF_STRING);
        }
        menu_item(menu, clothes as usize, "换装", MF_POPUP);
        menu_item(menu, 405, "让它睡觉", MF_STRING);
        let command = popup(self.window.hwnd, menu);
        let mut draft = config.values.clone();
        match command {
            100..=103 => draft.pet = (command - 100) as usize,
            200..=203 => draft.clothing = (command - 200) as usize,
            300..=304 => draft.size = pixels[(command - 300) as usize],
            401 => draft.wander = !draft.wander,
            402..=405 => {
                self.perform(
                    [Action::Home, Action::Eat, Action::Play, Action::Sleep]
                        [(command - 402) as usize],
                );
                return Ok(());
            }
            _ => return Ok(()),
        }
        config.save(draft)?;
        self.apply(config);
        if (100..=103).contains(&command) {
            self.speak(format!("换成{}啦！", PET_NAMES[config.values.pet]));
        }
        Ok(())
    }
}
