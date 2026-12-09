//! 검증용 — 0.5초 스냅샷을 여러 장 이어서 파일로 낸다(앱에는 들어가지 않는다).
//!
//! 사용: cargo run --release --bin snap_seq -- <총초> <출력.json> [scene.json] [hour=13]
//! 출력: {"ok":true,"step":0.5,"frames":[<world_json>, ...]}

use std::env;
use std::fs;

fn main() {
    let args: Vec<String> = env::args().collect();
    let total: f32 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(30.0);
    let out = args.get(2).cloned().unwrap_or_else(|| "seq.json".to_string());
    let opt = |k: &str| {
        args.iter()
            .find_map(|a| a.strip_prefix(&format!("{k}=")).map(|v| v.to_string()))
    };
    if let Some(path) = args.get(3).filter(|p| p.ends_with(".json")) {
        fs::write(path, rust_pet::json::scene_json()).expect("scene 쓰기");
        eprintln!("장면 → {path}");
    }

    let step = 0.5f32;
    let mut w = rust_pet::world::World::new();
    w.time_override = Some(opt("hour").and_then(|h| h.parse().ok()).unwrap_or(13.0));
    let mut frames: Vec<String> = Vec::new();
    let n = ((total / step).round() as usize).max(1);
    for _ in 0..n {
        w.tick(step);
        frames.push(rust_pet::json::world_json(&w));
    }
    let body = format!(
        "{{\"ok\":true,\"step\":{},\"frames\":[{}]}}",
        step,
        frames.join(",")
    );
    fs::write(&out, body).expect("쓰기");
    eprintln!("{}장 → {}", frames.len(), out);
}
