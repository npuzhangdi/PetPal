use serde_json::{Map, Value, json};
use std::{
    ffi::OsStr,
    fs,
    io::{self, Write},
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
};
use windows_sys::Win32::{Security::Cryptography::*, Storage::FileSystem::*};

pub type Result<T> = std::result::Result<T, String>;
pub const PETS: [&str; 4] = ["cat", "dog", "cow", "rabbit"];
pub const PET_NAMES: [&str; 4] = ["小猫", "小狗", "小牛", "小兔"];
pub const CLOTHES: [&str; 4] = ["none", "hat", "scarf", "bow"];
pub const CLOTHES_NAMES: [&str; 4] = ["自然装扮", "小帽子", "暖围巾", "蝴蝶结"];
pub const MOODS: [&str; 3] = ["happy", "cool", "party"];
pub const THEMES: [&str; 4] = ["dark", "light", "mint", "ocean"];

pub fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}

pub fn replace(source: &Path, target: &Path) -> io::Result<()> {
    let ok = unsafe {
        MoveFileExW(
            wide(source).as_ptr(),
            wide(target).as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

pub fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    let status = unsafe {
        BCryptGenRandom(
            std::ptr::null_mut(),
            bytes.as_mut_ptr(),
            N as u32,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    if status < 0 {
        Err("Windows 随机数生成失败".into())
    } else {
        Ok(bytes)
    }
}

pub fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(text, "{byte:02x}").unwrap();
    }
    text
}

fn unhex<const N: usize>(text: &str) -> Option<[u8; N]> {
    if text.len() != N * 2 || !text.is_ascii() {
        return None;
    }
    let mut bytes = [0; N];
    for (i, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(bytes)
}

pub fn sha256(bytes: &[u8]) -> Result<String> {
    let mut digest = [0; 32];
    let status = unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            std::ptr::null(),
            0,
            bytes.as_ptr(),
            bytes.len() as u32,
            digest.as_mut_ptr(),
            32,
        )
    };
    if status < 0 {
        Err("SHA-256 校验失败".into())
    } else {
        Ok(hex(&digest))
    }
}

#[derive(Clone, Default)]
pub struct Password {
    salt: String,
    hash: String,
    rounds: u32,
}

impl Password {
    pub fn exists(&self) -> bool {
        !self.hash.is_empty()
    }

    fn derive(salt: &[u8], pw: &str, rounds: u32) -> Result<[u8; 32]> {
        let mut digest = [0; 32];
        let status = unsafe {
            BCryptDeriveKeyPBKDF2(
                BCRYPT_HMAC_SHA256_ALG_HANDLE,
                pw.as_ptr(),
                pw.len() as u32,
                salt.as_ptr(),
                salt.len() as u32,
                rounds.into(),
                digest.as_mut_ptr(),
                32,
                0,
            )
        };
        if status < 0 {
            Err("密码处理失败，请重试".into())
        } else {
            Ok(digest)
        }
    }

    pub fn create(pw: &str) -> Result<Self> {
        if !(4..=128).contains(&pw.chars().count()) {
            return Err("密码须为 4–128 个字符".into());
        }
        let salt = random::<16>()?;
        let rounds = 260_000;
        Ok(Self {
            salt: hex(&salt),
            hash: hex(&Self::derive(&salt, pw, rounds)?),
            rounds,
        })
    }

    pub fn verify(&self, pw: &str) -> Result<bool> {
        let Some(salt) = unhex::<16>(&self.salt) else {
            return Ok(false);
        };
        if !(100_000..=1_000_000).contains(&self.rounds)
            || pw.chars().count() > 128
            || self.hash.len() != 64
        {
            return Ok(false);
        }
        let expected = hex(&Self::derive(&salt, pw, self.rounds)?);
        let diff = expected
            .bytes()
            .zip(self.hash.bytes())
            .fold(0, |diff, (a, b)| diff | (a ^ b));
        Ok(diff == 0)
    }
}

#[derive(Clone)]
pub struct Values {
    pub pet: usize,
    pub size: i32,
    pub clothing: usize,
    pub mood: usize,
    pub theme: usize,
    pub enabled: bool,
    pub visible: bool,
    pub wander: bool,
    pub protect_quit: bool,
    pub image_mode: bool,
    pub color: String,
    pub photo: String,
    pub password: Password,
}

fn choice(data: &Map<String, Value>, key: &str, choices: &[&str]) -> usize {
    data.get(key)
        .and_then(Value::as_str)
        .and_then(|value| choices.iter().position(|&key| key == value))
        .unwrap_or(0)
}

fn read_str<'a>(data: &'a Map<String, Value>, key: &str) -> &'a str {
    data.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn read_int(data: &Map<String, Value>, key: &str) -> Option<i64> {
    let value = data.get(key)?;
    value
        .as_i64()
        .or_else(|| value.as_str()?.trim().parse().ok())
        .or_else(|| Some(i64::from(value.as_bool()?)))
        .or_else(|| Some(value.as_f64()? as i64))
}

impl Values {
    fn read(data: &Map<String, Value>) -> Self {
        let flag = |key: &str, default| data.get(key).and_then(Value::as_bool).unwrap_or(default);
        let color = read_str(data, "privacy_color");
        let color = if color.strip_prefix('#').and_then(unhex::<3>).is_some() {
            color
        } else {
            "#101827"
        };
        Self {
            pet: choice(data, "pet_type", &PETS),
            clothing: choice(data, "pet_clothing", &CLOTHES),
            mood: choice(data, "pet_mood", &MOODS),
            theme: choice(data, "ui_theme", &THEMES),
            size: read_int(data, "pet_size").unwrap_or(160).clamp(80, 260) as i32,
            enabled: flag("pet_enabled", false),
            visible: flag("pet_visible", true),
            wander: flag("pet_wander", true),
            protect_quit: flag("password_protect_quit", true),
            image_mode: read_str(data, "privacy_bg_type") == "image",
            color: color.into(),
            photo: read_str(data, "privacy_image").into(),
            password: Password {
                salt: read_str(data, "password_salt").into(),
                hash: read_str(data, "password_hash").into(),
                rounds: read_int(data, "password_iterations")
                    .and_then(|n| n.try_into().ok())
                    .unwrap_or(0),
            },
        }
    }

    fn write(&self, data: &mut Map<String, Value>) {
        let entries = json!({
            "pet_type": PETS[self.pet], "pet_size": self.size, "pet_enabled": self.enabled,
            "pet_visible": self.visible, "pet_wander": self.wander, "pet_clothing": CLOTHES[self.clothing],
            "pet_mood": MOODS[self.mood], "ui_theme": THEMES[self.theme],
            "privacy_bg_type": if self.image_mode { "image" } else { "color" },
            "privacy_color": self.color, "privacy_image": self.photo, "password_protect_quit": self.protect_quit,
        });
        data.extend(entries.as_object().unwrap().clone());
        data.remove("password");
        if self.password.exists() {
            data.insert("password_salt".into(), json!(self.password.salt));
            data.insert("password_hash".into(), json!(self.password.hash));
            data.insert("password_iterations".into(), json!(self.password.rounds));
        }
    }
}

pub struct Config {
    pub root: PathBuf,
    pub values: Values,
    original: Map<String, Value>,
    pub recovered: bool,
}

impl Config {
    pub fn load(root: PathBuf) -> Result<Self> {
        let path = root.join("config/settings.json");
        let mut recovered = false;
        let original = match fs::read(&path) {
            Ok(bytes) => match serde_json::from_slice::<Map<String, Value>>(&bytes) {
                Ok(data) => data,
                Err(_) => {
                    replace(&path, &path.with_file_name("settings.broken.json"))
                        .map_err(|e| format!("无法备份损坏的设置：{e}"))?;
                    recovered = true;
                    Map::new()
                }
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => Map::new(),
            Err(e) => return Err(format!("无法读取设置：{e}")),
        };
        let mut config = Self {
            root,
            values: Values::read(&original),
            original,
            recovered,
        };
        let legacy = read_str(&config.original, "password");
        if !legacy.is_empty() {
            let mut draft = config.values.clone();
            draft.password = Password::create(legacy)?;
            config.save(draft)?;
        }
        Ok(config)
    }

    pub fn save(&mut self, draft: Values) -> Result<()> {
        let mut next = self.original.clone();
        draft.write(&mut next);
        if next != self.original {
            let folder = self.root.join("config");
            let stage = folder.join("settings.tmp");
            let written = (|| -> io::Result<()> {
                fs::create_dir_all(&folder)?;
                let mut file = fs::File::create(&stage)?;
                serde_json::to_writer_pretty(&mut file, &next)?;
                file.write_all(b"\n")?;
                file.sync_all()?;
                drop(file);
                replace(&stage, &folder.join("settings.json"))
            })();
            if let Err(error) = written {
                let _ = fs::remove_file(stage);
                return Err(format!(
                    "保存失败：无法写入 {}（{error}）。请检查该目录是否可写。",
                    folder.display()
                ));
            }
            self.original = next;
        }
        self.values = draft;
        Ok(())
    }

    pub fn photo(&self) -> Option<PathBuf> {
        if self.values.photo.is_empty() {
            None
        } else {
            Some(self.root.join(&self.values.photo))
        }
    }

    pub fn log(&self, text: &str) {
        let dir = self.root.join("cache/logs");
        if fs::create_dir_all(&dir).is_ok() {
            let path = dir.join("petpal.log");
            if let Ok(meta) = fs::metadata(&path)
                && meta.len() > 1024 * 1024
            {
                let _ = replace(&path, &dir.join("petpal.1.log"));
            }
            if let Ok(mut file) = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
            {
                let _ = writeln!(file, "{:?} {text}", std::time::SystemTime::now());
            }
        }
    }
}
