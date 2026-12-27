use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/WindowCloak.ico");
    println!("cargo:rerun-if-changed=build.rs");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR set by cargo"));
    let ico_src = PathBuf::from("assets/WindowCloak.ico");
    if !ico_src.exists() {
        return;
    }

    // 复制到 OUT_DIR 并以纯相对路径调用资源编译器，避免中文工程路径触发 windres 报错。
    let ico_dst = out_dir.join("WindowCloak.ico");
    fs::copy(&ico_src, &ico_dst).expect("copy ico to OUT_DIR");
    fs::write(out_dir.join("app.rc"), "1 ICON \"WindowCloak.ico\"\n").expect("write app.rc");

    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    let res_path = if target_env == "msvc" {
        let out = out_dir.join("app.res");
        let ok = Command::new("rc.exe")
            .current_dir(&out_dir)
            .args(["/nologo", "/fo", "app.res", "app.rc"])
            .status()
            .is_ok_and(|s| s.success());
        ok.then_some(out)
    } else {
        let out = out_dir.join("app.o");
        let ok = Command::new("windres")
            .current_dir(&out_dir)
            .args(["app.rc", "-O", "coff", "-o", "app.o"])
            .status()
            .is_ok_and(|s| s.success());
        ok.then_some(out)
    };

    if let Some(res) = res_path {
        println!("cargo:rustc-link-arg={}", res.display());
    }
}
