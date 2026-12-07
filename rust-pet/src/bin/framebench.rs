//! 성능 측정 — 동적 매시 정점 수, 틱·매시·JSON 비용(60fps 예산 확인용, APK 에는 안 들어간다).
use std::time::Instant;

fn main() {
    let mut w = rust_pet::world::World::new();
    w.catch_up(600.0);
    w.race = None;
    let s = rust_pet::scene::static_mesh();
    let d = rust_pet::scene::dynamic_mesh(&w);
    println!(
        "static verts {} ({:.2} MB)  dynamic verts {} ({:.2} MB)",
        s.len(),
        s.v.len() * 4 as usize / 1_000_000,
        d.len(),
        d.v.len() * 4 as usize / 1_000_000
    );

    // 틱 비용: 0.016s 스텝 10초치
    let n = 600;
    let t = Instant::now();
    for _ in 0..n {
        w.tick(0.016);
    }
    let per = t.elapsed().as_secs_f64() / n as f64 * 1000.0;
    println!("tick avg {:.4} ms/step ({} steps)", per, n);

    // 매시 생성 비용
    let t = Instant::now();
    let mut total = 0usize;
    for _ in 0..200 {
        let m = rust_pet::scene::dynamic_mesh(&w);
        total += m.len();
    }
    let per = t.elapsed().as_secs_f64() / 200.0 * 1000.0;
    println!(
        "dynamic_mesh avg {:.4} ms (verts {})",
        per,
        total / 200
    );

    let t = Instant::now();
    for _ in 0..200 {
        let m = rust_pet::scene::static_mesh();
        std::hint::black_box(m.len());
    }
    println!(
        "static_mesh avg {:.4} ms",
        t.elapsed().as_secs_f64() / 200.0 * 1000.0
    );

    // json 비용 (HUD 갱신용)
    let t = Instant::now();
    for _ in 0..200 {
        let j = rust_pet::json::world_json(&w);
        std::hint::black_box(j.len());
    }
    println!(
        "world_json avg {:.4} ms",
        t.elapsed().as_secs_f64() / 200.0 * 1000.0
    );
}
