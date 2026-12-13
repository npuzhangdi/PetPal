use crate::state::{Result, sha256, wide};
use std::{
    fs,
    path::Path,
    ptr::null,
    thread,
    time::Duration,
};
use windows_sys::Win32::{Foundation::*, System::Threading::*};

pub const RELEASES: &str = "https://github.com/npuzhangdi/PetPal/releases";

pub struct Instance {
    pub handle: HANDLE,
    pub held: bool,
}

impl Instance {
    pub fn open(root: &Path) -> Result<Self> {
        let name = format!("Local\\{}", instance_key(root)?);
        let handle = unsafe { CreateMutexW(null(), 0, wide(name).as_ptr()) };
        if handle.is_null() {
            Err("无法创建 PetPal 单实例锁".into())
        } else {
            Ok(Self {
                handle,
                held: false,
            })
        }
    }

    pub fn acquire(&mut self, milliseconds: u32) -> bool {
        self.held = matches!(
            unsafe { WaitForSingleObject(self.handle, milliseconds) },
            WAIT_OBJECT_0 | WAIT_ABANDONED
        );
        self.held
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            if self.held {
                ReleaseMutex(self.handle);
            }
            CloseHandle(self.handle);
        }
    }
}

pub fn instance_key(root: &Path) -> Result<String> {
    let digest = sha256(root.to_string_lossy().to_lowercase().as_bytes())?;
    Ok(format!("PetPal.{}", &digest[..24]))
}

fn stage_name(name: &str) -> bool {
    name.strip_prefix("update-")
        .is_some_and(|id| id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()))
}

pub fn clear(folder: &Path) {
    for name in ["download.exe", "apply.exe", "previous.exe"] {
        let _ = fs::remove_file(folder.join(name));
    }
    let _ = fs::remove_dir(folder);
}

pub fn cleanup(root: &Path, name: &str) {
    if !stage_name(name) {
        return;
    }
    let folder = root.join("cache").join(name);
    thread::spawn(move || {
        for _ in 0..25 {
            clear(&folder);
            if !folder.exists() {
                break;
            }
            thread::sleep(Duration::from_millis(200));
        }
    });
}
