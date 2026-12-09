//! macOS 链接修复：`ort-sys` 链接的预编译 ONNX Runtime 静态库调用了
//! compiler-rt 的可用性检查内置函数（如 `___isPlatformVersionAtLeast`），
//! 而 rustc 在 macOS 上不会链接系统 compiler-rt，导致链接期符号未定义。
//! 这里显式把 clang 自带的 compiler-rt 加入链接。
//! 参见 `os_version_check.c.o`，它只导出这三个符号，不会与 Rust 自带 runtime 冲突。

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        for path in [
            "packaging/windows/primeframe.rc",
            "vendor/gpui/resources/windows/gpui.manifest.xml",
            "assets/branding/primeframe-deep.ico",
        ] {
            println!("cargo:rerun-if-changed={path}");
        }
        let root = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
        let mut resource = std::fs::read_to_string(root.join("packaging/windows/primeframe.rc"))
            .expect("failed to read Windows resources");
        for path in [
            "assets/branding/primeframe-deep.ico",
            "vendor/gpui/resources/windows/gpui.manifest.xml",
        ] {
            resource =
                resource.replace(path, &root.join(path).to_string_lossy().replace('\\', "/"));
        }
        let output =
            std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("primeframe.rc");
        std::fs::write(&output, resource).expect("failed to write Windows resources");
        embed_resource::compile_for(output, ["primeframe"], embed_resource::NONE)
            .manifest_required()
            .expect("failed to embed Windows application resources");
        return;
    }

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }

    let output = std::process::Command::new("clang")
        .arg("--print-resource-dir")
        .output()
        .expect("failed to run `clang --print-resource-dir`");
    assert!(
        output.status.success(),
        "`clang --print-resource-dir` failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let resource_dir = String::from_utf8(output.stdout).expect("clang resource dir is not UTF-8");
    println!(
        "cargo:rustc-link-search=native={}/lib/darwin",
        resource_dir.trim()
    );
    println!("cargo:rustc-link-lib=static=clang_rt.osx");
}
