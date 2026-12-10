//! `assets/seed.bin` 이 있으면 그대로 품고, 없으면(첫 체크아웃) 런타임 폴백을 쓴다.
//! 이렇게 해야 시드 학습기(`train_seed`)를 시드 파일 없이도 먼저 빌드할 수 있다.

fn main() {
    println!("cargo:rerun-if-changed=assets/seed.bin");
    println!("cargo:rustc-check-cfg=cfg(has_seed)");
    let len = std::fs::metadata("assets/seed.bin").map(|m| m.len()).unwrap_or(0);
    if len > 1024 {
        println!("cargo:rustc-cfg=has_seed");
    }
}
