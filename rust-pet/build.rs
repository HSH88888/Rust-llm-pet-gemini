//! `assets/seed.bin`(새 뇌)·`assets/base.bin`(옛 뇌)이 있으면 그대로 품고, 없으면 런타임에 짧게 배운다.

fn main() {
    // 안드로이드 — 로그만 직접 링크한다(3D 는 이제 WebView/Three.js 가 그린다).
    let target = std::env::var("TARGET").unwrap_or_default();
    if target.contains("android") {
        println!("cargo:rustc-link-lib=dylib=log");
    }
    println!("cargo:rerun-if-changed=assets/seed.bin");
    println!("cargo:rerun-if-changed=assets/base.bin");
    println!("cargo:rustc-check-cfg=cfg(has_seed)");
    println!("cargo:rustc-check-cfg=cfg(has_base)");
    let size = |p: &str| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
    if size("assets/seed.bin") > 1024 {
        println!("cargo:rustc-cfg=has_seed");
    }
    if size("assets/base.bin") > 1024 {
        println!("cargo:rustc-cfg=has_base");
    }
}
