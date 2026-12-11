use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=resources/hexa.ico");
    println!("cargo:rerun-if-env-changed=RC");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let compiler = env::var_os("RC")
        .map(PathBuf::from)
        .or_else(|| {
            let kits = PathBuf::from(env::var_os("ProgramFiles(x86)")?).join("Windows Kits/10/bin");
            let mut versions: Vec<_> = fs::read_dir(kits)
                .ok()?
                .filter_map(Result::ok)
                .map(|v| v.path())
                .collect();
            versions.sort();
            versions
                .into_iter()
                .rev()
                .map(|v| v.join("x64/rc.exe"))
                .find(|p| p.is_file())
        })
        .expect("Windows SDK rc.exe is required (or set RC to its absolute path)");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let icon = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("resources/hexa.ico");
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let numeric = format!("{},0", version.replace('.', ","));
    let rc = format!(
        r#"
#pragma code_page(65001)
1 ICON "{icon}"
1 VERSIONINFO
FILEVERSION {numeric}
PRODUCTVERSION {numeric}
FILEFLAGSMASK 0x3fL
FILEFLAGS 0
FILEOS 0x40004L
FILETYPE 1
FILESUBTYPE 0
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "Hexa"
      VALUE "FileDescription", "Hexa - Offline password vault"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "hexa"
      VALUE "OriginalFilename", "Hexa.exe"
      VALUE "ProductName", "Hexa"
      VALUE "ProductVersion", "{version}"
    END
    BLOCK "041104B0"
    BEGIN
      VALUE "CompanyName", "Hexa"
      VALUE "FileDescription", "Hexa - オフラインのパスワード保管庫"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "hexa"
      VALUE "OriginalFilename", "Hexa.exe"
      VALUE "ProductName", "Hexa"
      VALUE "ProductVersion", "{version}"
    END
    BLOCK "080404B0"
    BEGIN
      VALUE "CompanyName", "Hexa"
      VALUE "FileDescription", "Hexa（赫克萨）· 离线密码本"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "hexa"
      VALUE "OriginalFilename", "Hexa.exe"
      VALUE "ProductName", "Hexa（赫克萨）"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0409, 1200, 0x0804, 1200, 0x0411, 1200
  END
END
"#,
        icon = icon.to_string_lossy().replace('\\', "/")
    );
    let source = out.join("hexa.rc");
    let resource = out.join("hexa.res");
    fs::write(&source, rc).unwrap();
    let status = Command::new(compiler)
        .args(["/nologo", "/fo"])
        .arg(&resource)
        .arg(&source)
        .status()
        .expect("Cannot run Windows resource compiler");
    assert!(status.success(), "Windows resource compilation failed");
    println!("cargo:rustc-link-arg={}", resource.display());
}
