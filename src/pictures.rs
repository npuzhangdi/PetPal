use crate::state::{Result, hex, random, sha256, wide};
use image::{DynamicImage, ImageReader, Rgba, RgbaImage, imageops::FilterType};
use std::{
    fs,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};

pub fn supported(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "png" | "jpeg" | "jpg" | "bmp" | "webp"
            )
        })
}

pub fn read(path: &Path) -> Option<DynamicImage> {
    let mut reader = ImageReader::open(path).ok()?.with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    limits.max_alloc = Some(384 * 1024 * 1024);
    reader.limits(limits);
    reader.decode().ok().or_else(|| wic(path))
}

fn wic(path: &Path) -> Option<DynamicImage> {
    use winapi::{
        Interface,
        um::{combaseapi::*, objbase::COINIT_MULTITHREADED, wincodec::*},
    };
    struct Com<T>(*mut T);
    impl<T> Drop for Com<T> {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    (*(self.0.cast::<winapi::um::unknwnbase::IUnknown>())).Release();
                }
            }
        }
    }
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe {
                CoUninitialize();
            }
        }
    }
    // Each worker owns its COM apartment and all decoder objects stay on that worker.
    unsafe {
        if CoInitializeEx(null_mut(), COINIT_MULTITHREADED as u32) < 0 {
            return None;
        }
        let _apartment = Apartment;
        let mut factory = Com::<IWICImagingFactory>(null_mut());
        if CoCreateInstance(
            &CLSID_WICImagingFactory,
            null_mut(),
            1,
            &IWICImagingFactory::uuidof(),
            (&mut factory.0 as *mut *mut IWICImagingFactory).cast(),
        ) < 0
        {
            return None;
        }
        let mut decoder = Com::<IWICBitmapDecoder>(null_mut());
        if (*factory.0).CreateDecoderFromFilename(
            wide(path).as_ptr(),
            null(),
            0x8000_0000,
            WICDecodeMetadataCacheOnDemand,
            &mut decoder.0,
        ) < 0
        {
            return None;
        }
        let mut frame = Com::<IWICBitmapFrameDecode>(null_mut());
        if (*decoder.0).GetFrame(0, &mut frame.0) < 0 {
            return None;
        }
        let (mut w, mut h) = (0, 0);
        if (*frame.0).GetSize(&mut w, &mut h) < 0
            || w == 0
            || h == 0
            || u64::from(w) * u64::from(h) > 64_000_000
        {
            return None;
        }
        let mut converter = Com::<IWICFormatConverter>(null_mut());
        if (*factory.0).CreateFormatConverter(&mut converter.0) < 0
            || (*converter.0).Initialize(
                frame.0.cast(),
                &GUID_WICPixelFormat32bppRGBA,
                WICBitmapDitherTypeNone,
                null_mut(),
                0.0,
                WICBitmapPaletteTypeCustom,
            ) < 0
        {
            return None;
        }
        let mut bytes = vec![0; (w * h * 4) as usize];
        if (*converter.0).CopyPixels(null(), w * 4, bytes.len() as u32, bytes.as_mut_ptr()) < 0 {
            return None;
        }
        RgbaImage::from_raw(w, h, bytes).map(DynamicImage::ImageRgba8)
    }
}

pub fn preview(path: &Path, w: u32, h: u32) -> Option<RgbaImage> {
    read(path).map(|image| image.resize(w, h, FilterType::Triangle).into_rgba8())
}

pub fn cover(path: &Path, width: u32, height: u32, color: [u8; 3]) -> Option<RgbaImage> {
    let decoded = read(path)?
        .resize_to_fill(width, height, FilterType::Triangle)
        .into_rgba8();
    let mut result =
        RgbaImage::from_pixel(width, height, Rgba([color[0], color[1], color[2], 255]));
    image::imageops::overlay(&mut result, &decoded, 0, 0);
    Some(result)
}

pub fn rgb(text: &str) -> [u8; 3] {
    let n = text
        .strip_prefix('#')
        .and_then(|hex| u32::from_str_radix(hex, 16).ok())
        .unwrap_or(0x101827);
    [(n >> 16) as u8, (n >> 8) as u8, n as u8]
}

pub fn import(source: &Path, root: &Path, image_mode: bool) -> Result<String> {
    if !source.is_file() {
        return if image_mode {
            Err("请先选择一张可读取的背景图片".into())
        } else {
            Ok(String::new())
        };
    }
    let perform = || -> Result<String> {
        let source = source.canonicalize().map_err(|e| e.to_string())?;
        let photos = root.join("photos");
        fs::create_dir_all(&photos).map_err(|e| e.to_string())?;
        if source.parent() == Some(photos.canonicalize().map_err(|e| e.to_string())?.as_path()) {
            if image_mode && preview(&source, 390, 140).is_none() {
                return Err("请先选择一张可读取的背景图片".into());
            }
            return Ok(format!(
                "photos/{}",
                source.file_name().unwrap().to_string_lossy()
            ));
        }
        if fs::metadata(&source).map_err(|e| e.to_string())?.len() > 256 * 1024 * 1024 {
            return Err("图片文件过大".into());
        }
        let bytes = fs::read(&source).map_err(|e| e.to_string())?;
        let ext = source
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();
        let name = format!("import_{}.{ext}", &sha256(&bytes)?[..12]);
        let stage = photos.join(format!(".import-{}.{ext}", hex(&random::<12>()?)));
        let saved = (|| -> Result<String> {
            fs::write(&stage, bytes).map_err(|e| e.to_string())?;
            if image_mode && preview(&stage, 390, 140).is_none() {
                return Err("请先选择一张可读取的背景图片".into());
            }
            let target = photos.join(&name);
            if !target.exists() {
                fs::rename(&stage, &target).map_err(|e| e.to_string())?;
            }
            Ok(format!("photos/{name}"))
        })();
        let _ = fs::remove_file(stage);
        saved
    };
    perform().map_err(|error| format!("保存失败：{error}"))
}

pub fn gallery(root: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<_> = fs::read_dir(root.join("photos"))
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|p| p.is_file() && supported(p))
        .collect();
    paths.sort();
    paths
}
