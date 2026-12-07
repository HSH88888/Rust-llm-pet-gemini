//! 미리보기 — 러스트 GLES 렌더러가 쓰는 **같은 매시·카메라**를 소프트웨어로 한 장 그려
//! PPM 으로 낸다(폰 없이 장면을 눈으로 확인하는 용도, APK 에는 들어가지 않는다).
//!
//! 사용: `cargo run --release --bin snapshot3d -- /tmp/village.ppm [yaw] [dist]`

use rust_pet::scene::{self, Camera, FLOATS_PER_VERTEX};
use rust_pet::world::World;

const W: usize = 960;
const H: usize = 420;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).cloned().unwrap_or_else(|| "/tmp/village.ppm".to_string());
    let yaw = args.get(2).and_then(|v| v.parse().ok()).unwrap_or(0.0f32);
    let dist = args.get(3).and_then(|v| v.parse().ok()).unwrap_or(128.0f32);

    let mut w = World::new();
    // 마을이 살아 움직이는 장면 — 10분쯤 굴린 뒤 한 장.
    for _ in 0..120 {
        w.tick(5.0);
    }
    let mut cam = Camera::default();
    cam.yaw = yaw;
    cam.dist = dist;
    if let (Some(tx), Some(tz)) = (
        args.get(4).and_then(|v| v.parse::<f32>().ok()),
        args.get(5).and_then(|v| v.parse::<f32>().ok()),
    ) {
        cam.target = [tx, 0.0, tz];
    }

    let mut mesh = scene::static_mesh();
    let dynm = scene::dynamic_mesh(&w);
    mesh.v.extend_from_slice(&dynm.v);

    let vp = cam.view_proj(&w, W as f32, H as f32);
    let eye = cam.eye(&w);

    let mut color = vec![0u8; W * H * 3];
    let mut depth = vec![f32::INFINITY; W * H];
    // 하늘
    for y in 0..H {
        let t = y as f32 / H as f32;
        let r = (0.62 + 0.2 * (1.0 - t)) * 255.0;
        let g = (0.78 + 0.1 * (1.0 - t)) * 255.0;
        let b = 0.94 * 255.0;
        for x in 0..W {
            let i = (y * W + x) * 3;
            color[i] = r as u8;
            color[i + 1] = g as u8;
            color[i + 2] = b as u8;
        }
    }

    let light = normalize([0.45, 0.82, 0.35]);
    let mut tris = 0usize;
    for tri in mesh.v.chunks(FLOATS_PER_VERTEX * 3) {
        if tri.len() < FLOATS_PER_VERTEX * 3 {
            break;
        }
        let mut sp = [(0.0f32, 0.0f32, 0.0f32); 3];
        let mut ok = true;
        let mut col = [0.0f32; 3];
        let mut nrm = [0.0f32; 3];
        for k in 0..3 {
            let o = k * FLOATS_PER_VERTEX;
            let p = [tri[o], tri[o + 1], tri[o + 2]];
            let n = [tri[o + 3], tri[o + 4], tri[o + 5]];
            col = [tri[o + 6], tri[o + 7], tri[o + 8]];
            nrm = n;
            let (sx, sy, wz) = project(&vp, p);
            if wz <= 0.05 {
                ok = false;
                break;
            }
            sp[k] = (sx, sy, wz);
        }
        if !ok {
            continue;
        }
        tris += 1;
        let lit = 0.52 + 0.48 * dot(normalize(nrm), light).max(0.0);
        let rgb = [(col[0] * lit).clamp(0.0, 1.0), (col[1] * lit).clamp(0.0, 1.0), (col[2] * lit).clamp(0.0, 1.0)];
        raster(&mut color, &mut depth, sp, rgb);
    }

    let mut out = format!("P6\n{W} {H}\n255\n").into_bytes();
    out.extend_from_slice(&color);
    std::fs::write(&path, out).expect("write ppm");
    eprintln!("{path} · 삼각형 {tris}개 · 카메라 eye {:?}", eye);
}

fn project(vp: &[f32; 16], p: [f32; 3]) -> (f32, f32, f32) {
    let x = vp[0] * p[0] + vp[4] * p[1] + vp[8] * p[2] + vp[12];
    let y = vp[1] * p[0] + vp[5] * p[1] + vp[9] * p[2] + vp[13];
    let z = vp[2] * p[0] + vp[6] * p[1] + vp[10] * p[2] + vp[14];
    let w = vp[3] * p[0] + vp[7] * p[1] + vp[11] * p[2] + vp[15];
    let w = if w.abs() < 1e-6 { 1e-6 } else { w };
    (((x / w) * 0.5 + 0.5) * W as f32, (0.5 - (y / w) * 0.5) * H as f32, z / w)
}

fn raster(color: &mut [u8], depth: &mut [f32], sp: [(f32, f32, f32); 3], rgb: [f32; 3]) {
    let minx = sp.iter().map(|p| p.0).fold(f32::MAX, f32::min).floor().max(0.0) as usize;
    let maxx = (sp.iter().map(|p| p.0).fold(f32::MIN, f32::max).ceil() as i64).clamp(0, W as i64) as usize;
    let miny = sp.iter().map(|p| p.1).fold(f32::MAX, f32::min).floor().max(0.0) as usize;
    let maxy = (sp.iter().map(|p| p.1).fold(f32::MIN, f32::max).ceil() as i64).clamp(0, H as i64) as usize;
    if minx >= maxx || miny >= maxy {
        return;
    }
    let (x0, y0) = (sp[0].0, sp[0].1);
    let (x1, y1) = (sp[1].0, sp[1].1);
    let (x2, y2) = (sp[2].0, sp[2].1);
    let area = (x1 - x0) * (y2 - y0) - (x2 - x0) * (y1 - y0);
    if area.abs() < 1e-6 {
        return;
    }
    for y in miny..maxy {
        for x in minx..maxx {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let w0 = ((x1 - px) * (y2 - py) - (x2 - px) * (y1 - py)) / area;
            let w1 = ((x2 - px) * (y0 - py) - (x0 - px) * (y2 - py)) / area;
            let w2 = 1.0 - w0 - w1;
            if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                continue;
            }
            let z = w0 * sp[0].2 + w1 * sp[1].2 + w2 * sp[2].2;
            let i = y * W + x;
            if z < depth[i] {
                depth[i] = z;
                color[i * 3] = (rgb[0] * 255.0) as u8;
                color[i * 3 + 1] = (rgb[1] * 255.0) as u8;
                color[i * 3 + 2] = (rgb[2] * 255.0) as u8;
            }
        }
    }
}

fn normalize(a: [f32; 3]) -> [f32; 3] {
    let n = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-6);
    [a[0] / n, a[1] / n, a[2] / n]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

