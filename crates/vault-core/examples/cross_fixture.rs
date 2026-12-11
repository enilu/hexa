//! Synthetic data only. The fixed password is deliberately public test data.
use std::path::PathBuf;
use vault_core::{Entry, Vault};
const PASSWORD: &str = "interop-test 主密码 123456";
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let path = PathBuf::from(&args[2]);
    if args[1] == "create" {
        let mut v = Vault::open(&path).unwrap();
        v.create(PASSWORD).unwrap();
        v.put(
            Entry::new(
                "跨端测试🔑".into(),
                "user@example.invalid".into(),
                " 密码空格🗝️ ".into(),
                "https://example.invalid".into(),
                "Windows 创建".into(),
            )
            .unwrap(),
        )
        .unwrap();
        println!("Synthetic Windows fixture created");
    } else {
        let mut v = Vault::open(&path).unwrap();
        v.unlock(PASSWORD).unwrap();
        let e = &v.entries().unwrap()[0];
        assert_eq!(e.password, " 密码空格🗝️ ");
        assert_eq!(e.notes, "Android JNI 修改后导出");
        println!("PASS: Windows -> Android native ABI -> Windows encrypted file roundtrip");
    }
}
