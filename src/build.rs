use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=../assets/petpal.ico");
    println!("cargo:rerun-if-changed=PetPal.manifest");
    println!("cargo:rerun-if-env-changed=PETPAL_RC");
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let numbers = version.replace('.', ",");
    let icon = root
        .join("../assets/petpal.ico")
        .to_string_lossy()
        .replace('\\', "/");
    let manifest = root
        .join("PetPal.manifest")
        .to_string_lossy()
        .replace('\\', "/");
    let script = out.join("PetPal.rc");
    let compiled = out.join("PetPal.res");
    fs::write(
        &script,
        format!(
            r#"
1 ICON "{icon}"
1 24 "{manifest}"
1 VERSIONINFO
 FILEVERSION {numbers},0
 PRODUCTVERSION {numbers},0
 FILEFLAGSMASK 0x3f
 FILEOS 0x40004
 FILETYPE 1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "FileDescription", "PetPal"
      VALUE "FileVersion", "{version}"
      VALUE "OriginalFilename", "PetPal.exe"
      VALUE "ProductName", "PetPal"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0409, 1200
  END
END
"#
        ),
    )
    .unwrap();
    let rc = env::var_os("PETPAL_RC").unwrap_or_else(|| "rc.exe".into());
    let result = Command::new(rc)
        .arg("/nologo")
        .arg("/fo")
        .arg(&compiled)
        .arg(&script)
        .status();
    if !matches!(result, Ok(status) if status.success()) {
        let status = Command::new("windres.exe")
            .arg("--output-format=res")
            .arg(&script)
            .arg(&compiled)
            .status()
            .expect("Set PETPAL_RC to Windows SDK rc.exe, or put windres.exe on PATH");
        assert!(status.success(), "PetPal resource compilation failed");
    }
    println!("cargo:rustc-link-arg-bin=PetPal={}", compiled.display());
}
