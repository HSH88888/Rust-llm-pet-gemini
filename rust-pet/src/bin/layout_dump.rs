//! 검증용 — 마을 배치(충돌 상자·나무/가로등·도로 경유점)를 JSON 으로 낸다(앱에는 안 들어간다).
//!
//! 사용: cargo run --release --bin layout_dump -- /tmp/layout.json
//! 화면 소품(MV.propLog)이 건물 안·길 한복판에 있는지 헤드리스 검사가 이 파일과 맞춰 본다.

use std::env;
use std::fs;

use rust_pet::layout;

fn main() {
    let out = env::args().nth(1).unwrap_or_else(|| "layout.json".to_string());
    let sc = layout::scenery();
    let mut o = String::with_capacity(40_000);
    o.push_str("{\"ok\":true");
    o.push_str(&format!(
        ",\"village\":{{\"cx\":{},\"radius\":{},\"houseRadius\":{},\"park\":{},\"walkway\":{},\"houseStep\":{},\"houseCount\":{}}}",
        layout::VILLAGE_CX,
        layout::VILLAGE_RADIUS,
        layout::HOUSE_RADIUS,
        layout::PARK_RADIUS,
        layout::WALKWAY_RADIUS,
        layout::HOUSE_STEP,
        layout::HOUSE_COUNT
    ));
    o.push_str(",\"rects\":[");
    for (k, r) in sc.rects.iter().enumerate() {
        if k > 0 {
            o.push(',');
        }
        o.push_str(&format!(
            "{{\"cx\":{},\"cz\":{},\"a\":{},\"hw\":{},\"hd\":{}}}",
            r.cx, r.cz, r.angle, r.half_w, r.half_d
        ));
    }
    o.push_str("],\"circles\":[");
    for (k, c) in sc.circles.iter().enumerate() {
        if k > 0 {
            o.push(',');
        }
        o.push_str(&format!("[{},{},{}]", c.0, c.1, c.2));
    }
    o.push_str("],\"houses\":[");
    for slot in 0..layout::HOUSE_COUNT {
        if slot > 0 {
            o.push(',');
        }
        let (x, z) = layout::slot_center(slot);
        o.push_str(&format!("{{\"slot\":{},\"x\":{},\"z\":{},\"a\":{}}}", slot, x, z, layout::slot_angle(slot)));
    }
    o.push_str("],\"shops\":[");
    for k in 0..layout::SHOP_COUNT {
        if k > 0 {
            o.push(',');
        }
        let (x, z) = layout::shop_center(k);
        let (cx, cz) = layout::shop_counter(k);
        o.push_str(&format!("{{\"id\":{},\"x\":{},\"z\":{},\"counter\":[{},{}]}}", k, x, z, cx, cz));
    }
    o.push_str("],\"roads\":[");
    // 도로 경유점 — 화면 길과 같은 자리(공원 산책로·길목·상가 보도)
    let mut roads: Vec<Vec<(f32, f32)>> = Vec::new();
    let mut ring = Vec::new();
    for k in 0..48 {
        let a = k as f32 / 48.0 * std::f32::consts::TAU;
        ring.push(layout::polar(a, layout::WALKWAY_RADIUS));
    }
    roads.push(ring);
    roads.push((0..15).map(|s| layout::slot_stand(s)).collect());
    roads.push(vec![(25.3, -16.0), (25.3, 16.0)]);
    roads.push(vec![(23.6, 1.6), (33.0, 16.8), (38.0, 16.9)]);
    roads.push(vec![(2.0, -20.4), (2.0, -34.5)]);
    roads.push(vec![layout::polar(layout::WEST_GATE, layout::VILLAGE_RADIUS), (-22.0, 1.0), (-33.0, 0.0)]);
    for (ri, road) in roads.iter().enumerate() {
        if ri > 0 {
            o.push(',');
        }
        o.push('[');
        for (k, p) in road.iter().enumerate() {
            if k > 0 {
                o.push(',');
            }
            o.push_str(&format!("[{},{}]", p.0, p.1));
        }
        o.push(']');
    }
    o.push_str("]}");
    fs::write(&out, o).expect("layout dump 쓰기");
    eprintln!("배치 → {out}");
}
