use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=assets/icons/ymin-dock.ico");
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let rc = out.join("dock.rc");
    let res = out.join("dock.res");
    fs::write(
        &rc,
        r#"1 ICON "assets/icons/ymin-dock.ico"
1 VERSIONINFO
FILEVERSION 1,0,0,0
PRODUCTVERSION 1,0,0,0
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904B0"
  BEGIN
   VALUE "ProductName", "Ymin Engine"
   VALUE "FileDescription", "Ymin Engine"
   VALUE "OriginalFilename", "YminEngine.exe"
   VALUE "FileVersion", "1.0.0"
   VALUE "ProductVersion", "1.0.0"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x409, 1200
 END
END"#,
    )
    .unwrap();
    let sdk = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap()).join("Windows Kits/10/bin");
    let tool = fs::read_dir(sdk)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path().join("x64/rc.exe"))
        .filter(|p| p.exists())
        .max()
        .unwrap_or_else(|| "rc.exe".into());
    assert!(
        Command::new(tool)
            .args(["/nologo", "/fo"])
            .arg(&res)
            .arg(rc)
            .status()
            .unwrap()
            .success()
    );
    println!("cargo:rustc-link-arg={}", res.display());
}
