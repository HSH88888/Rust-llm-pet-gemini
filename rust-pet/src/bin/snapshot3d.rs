//! 미리보기 — 러스트 GLES 렌더러가 쓰는 **같은 조명·그림자·카메라**를 소프트웨어로 한 장 그려
//! PPM 으로 낸다(폰 없이 장면을 눈으로 확인하는 용도, APK 에는 들어가지 않는다).
//!
//! 1) 태양 시점 깊이(그림자 맵)를 먼저 채우고, 2) 메인 패스에서 셰이더와 같은 식으로 칠한다.
//! 그래서 APK 를 열지 않고도 밝기·그림자·색이 맞는지 눈과 숫자로 확인할 수 있다.
//!
//! 사용: `cargo run --release --bin snapshot3d -- OUT.ppm [yaw] [dist] [tx] [tz] [pitch] [width] [height]`

use rust_pet::gles::{fog_mix, light_view_proj, shade_color, sun_dir};
use rust_pet::scene::{self, Camera, FLOATS_PER_VERTEX};
use rust_pet::world::World;

const SHADOW: usize = 1024;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).cloned().unwrap_or_else(|| "/tmp/village.ppm".to_string());
    let mut cam = Camera::default();
    if let Some(v) = arg(&args, 2) {
        cam.yaw = v;
    }
    if let Some(v) = arg(&args, 3) {
        cam.dist = v;
    }
    if let (Some(tx), Some(tz)) = (arg(&args, 4), arg(&args, 5)) {
        cam.target = [tx, 0.0, tz];
    }
    if let Some(v) = arg(&args, 6) {
        cam.pitch = v;
    }
    let width = args.get(7).and_then(|v| v.parse::<usize>().ok()).unwrap_or(960);
    let height = args.get(8).and_then(|v| v.parse::<usize>().ok()).unwrap_or(420);

    let mut w = World::new();
    // 마을이 살아 움직이는 장면 — 10분쯤 굴린 뒤 한 장.
    for _ in 0..120 {
        w.tick(5.0);
    }

    let mut mesh = scene::static_mesh();
    let house_shot = std::env::var("HOUSE_SHOT").is_ok();
    let robot_shot = std::env::var("ROBOT_SHOT").is_ok();
    if house_shot {
        let tier: u8 = std::env::var("HOUSE_TIER")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(4);
        let mut r = scene::Mesh::new();
        // 정면(yawf = -angle)이 +x 를 보게 — 카메라가 +x 쪽에서 본다.
        scene::house(&mut r, 0.0, 0.0, -std::f32::consts::FRAC_PI_2, tier);
        mesh = r;
        cam.target = [0.0, 1.25, 0.0];
        cam.dist = 5.5;
        cam.pitch = 0.22;
    }
    if robot_shot {
        // 로봇 한 마리만 크게 — 표정·가슴 LED·안테나를 눈으로 확인한다.
        let state_id: u16 = std::env::var("ROBOT_STATE")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(41);
        let talking = std::env::var("ROBOT_TALK").is_ok();
        let seated = std::env::var("ROBOT_SEATED").is_ok();
        let mut r = scene::Mesh::new();
        let mut p = w.pets[0].clone();
        p.state_id = state_id;
        p.pos = [0.0, 0.0, 0.0];
        p.yaw = 1.57;
        scene::robot(&mut r, [0.0, 0.0, 0.0], 1.57, &p, seated, 1.1, talking);
        mesh = r;
        cam.target = [0.0, 0.55, 0.0];
        cam.dist = 3.0;
        cam.pitch = 0.30;
    } else {
        let dynm = scene::dynamic_mesh(&w);
        mesh.v.extend_from_slice(&dynm.v);
        drop(dynm);
    }
    let tris = mesh.len() / 3;

    let light_vp = light_view_proj(cam.target, cam.dist);
    let vp = cam.view_proj(&w, width as f32, height as f32);
    let eye = cam.eye(&w);
    let sun = sun_dir();

    // ---- 1) 그림자 맵 — 태양 시점 깊이
    let mut smap = vec![f32::INFINITY; SHADOW * SHADOW];
    let mut shadow_tris = 0usize;
    for t in 0..tris {
        let mut sp = [(0.0f32, 0.0f32, 0.0f32); 3];
        if !project3(&light_vp, &mesh.v, t, SHADOW as f32, SHADOW as f32, &mut sp, false) {
            continue;
        }
        // 광원 시점 깊이를 창 깊이(0..1)로 — 셰이더가 비교하는 값과 같게.
        for p in sp.iter_mut() {
            p.2 = p.2 * 0.5 + 0.5;
        }
        shadow_tris += 1;
        raster(&sp, SHADOW, SHADOW, |i, _w0, _w1, _w2, _z, _wp| {
            // 가장 가까운(작은) 깊이만 남긴다.
            if _z < smap[i] {
                smap[i] = _z;
            }
        });
    }

    // ---- 2) 하늘 그라데이션(셰이더와 같은 식)
    let sky_top = [0.52, 0.76, 0.93];
    let sky_horizon = [0.74, 0.88, 0.97];
    let sky_bottom = [0.88, 0.93, 0.97];
    let mut color = vec![0u8; width * height * 3];
    for y in 0..height {
        let t = 1.0 - y as f32 / height as f32;
        let s1 = smoothstep(0.0, 0.18, t);
        let s2 = smoothstep(0.0, 0.55, t);
        let c = mix(sky_bottom, mix(sky_horizon, sky_top, s2), s1);
        for x in 0..width {
            let i = (y * width + x) * 3;
            color[i] = (c[0] * 255.0) as u8;
            color[i + 1] = (c[1] * 255.0) as u8;
            color[i + 2] = (c[2] * 255.0) as u8;
        }
    }

    // ---- 3) 메인 패스 — 픽셀마다 셰이더와 같은 조명·그림자
    let mut depth = vec![f32::INFINITY; width * height];
    let texel = 1.0 / SHADOW as f32;
    let world_texel = 2.0 * rust_pet::gles::shadow_half_extent(cam.dist) / SHADOW as f32;
    let mut drawn = 0usize;
    let mut shadowed_px = 0usize;
    let debug = std::env::var("SNAPSHOT_DEBUG").is_ok();
    let debug_shadow = std::env::var("SNAPSHOT_SHADOW").is_ok();
    let mut shimg = vec![0u8; width * height * 3];
    for t in 0..tris {
        let mut sp = [(0.0f32, 0.0f32, 0.0f32); 3];
        if !project3(&vp, &mesh.v, t, width as f32, height as f32, &mut sp, true) {
            continue;
        }
        if sp.iter().any(|p| p.2 <= 0.05) {
            continue;
        }
        drawn += 1;
        let o0 = t * 3 * FLOATS_PER_VERTEX;
        let n = [mesh.v[o0 + 3], mesh.v[o0 + 4], mesh.v[o0 + 5]];
        let col = [mesh.v[o0 + 6], mesh.v[o0 + 7], mesh.v[o0 + 8]];
        let glow = mesh.v[o0 + 9];
        raster(&sp, width, height, |i, w0, w1, w2, z, _| {
            if z >= depth[i] {
                return;
            }
            let k = i * 3;
            // 보간된 월드 좌표 — 이 픽셀이 그림자 속인지 본다.
            let pos = [
                w0 * mesh.v[o0] + w1 * mesh.v[o0 + FLOATS_PER_VERTEX] + w2 * mesh.v[o0 + 2 * FLOATS_PER_VERTEX],
                w0 * mesh.v[o0 + 1] + w1 * mesh.v[o0 + FLOATS_PER_VERTEX + 1] + w2 * mesh.v[o0 + 2 * FLOATS_PER_VERTEX + 1],
                w0 * mesh.v[o0 + 2] + w1 * mesh.v[o0 + FLOATS_PER_VERTEX + 2] + w2 * mesh.v[o0 + 2 * FLOATS_PER_VERTEX + 2],
            ];
            let sh = shadow_at(&smap, &light_vp, pos, n, &sun, texel, world_texel);
            if sh < 0.99 {
                shadowed_px += 1;
            }
            if debug_shadow {
                let v = (sh * 255.0) as u8;
                shimg[i * 3] = v;
                shimg[i * 3 + 1] = v;
                shimg[i * 3 + 2] = v;
            }
            let mut c = shade_color(col, n, sh);
            if glow > 0.0 {
                let g = [
                    (col[0].powf(0.5) * 1.16).min(1.0),
                    (col[1].powf(0.5) * 1.16).min(1.0),
                    (col[2].powf(0.5) * 1.16).min(1.0),
                ];
                c = mix(c, g, glow);
            }
            let d = ((pos[0] - eye[0]).powi(2) + (pos[1] - eye[1]).powi(2) + (pos[2] - eye[2]).powi(2)).sqrt();
            let c = fog_mix(c, d, sky_horizon);
            depth[i] = z;
            color[k] = (c[0].clamp(0.0, 1.0) * 255.0) as u8;
            color[k + 1] = (c[1].clamp(0.0, 1.0) * 255.0) as u8;
            color[k + 2] = (c[2].clamp(0.0, 1.0) * 255.0) as u8;
        });
    }

    if debug_shadow {
        let mut o = format!("P6\n{width} {height}\n255\n").into_bytes();
        o.extend_from_slice(&shimg);
        std::fs::write("/workspace/scratch/shots/shadowonly.ppm", o).ok();
    }
    let mut out = format!("P6\n{width} {height}\n255\n").into_bytes();
    out.extend_from_slice(&color);
    std::fs::write(&path, out).expect("write ppm");
    eprintln!("{path} · {width}x{height} · 삼각형 {drawn}/{tris}(그림자 {shadow_tris}) · 그늘 픽셀 {shadowed_px} · eye {eye:?}");
    if debug {
        let lo = smap.iter().cloned().filter(|v| v.is_finite()).fold(f32::MAX, f32::min);
        let hi = smap.iter().cloned().filter(|v| v.is_finite()).fold(f32::MIN, f32::max);
        let filled = smap.iter().filter(|v| v.is_finite()).count();
        eprintln!("shadow map depth {lo}..{hi} · 채워진 텍셀 {filled}/{}", SHADOW * SHADOW);
        let mut img = vec![0u8; SHADOW * SHADOW * 3];
        for (k, v) in smap.iter().enumerate() {
            let t = if v.is_finite() { ((1.0 - (v - lo) / (hi - lo).max(1e-6)) * 255.0) as u8 } else { 0 };
            img[k * 3] = t;
            img[k * 3 + 1] = t;
            img[k * 3 + 2] = t;
        }
        let mut o = format!("P6\n{SHADOW} {SHADOW}\n255\n").into_bytes();
        o.extend_from_slice(&img);
        std::fs::write("/workspace/scratch/shots/smap.ppm", o).ok();
        // 땅 위 격자로 그림자 분포를 본다(.# = 그늘).
        for zi in 0..24 {
            let z = -30.0 + zi as f32 * 2.5;
            let mut line = String::new();
            for xi in 0..70 {
                let x = -60.0 + xi as f32 * 2.0;
                let sh = shadow_at(&smap, &light_vp, [x, 0.0, z], [0.0, 1.0, 0.0], &sun, texel, world_texel);
                line.push(if sh > 0.99 { '.' } else if sh > 0.4 { '+' } else { '#' });
            }
            eprintln!("z={z:6.1} {line}");
        }
    }
}

fn arg(args: &[String], i: usize) -> Option<f32> {
    args.get(i).and_then(|v| v.parse().ok())
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn shadow_at(buf: &[f32], light_vp: &[f32; 16], p: [f32; 3], n: [f32; 3], sun: &[f32; 3], texel: f32, world_texel: f32) -> f32 {
    let nl = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
    // 법선 방향으로 한 텍셀만큼 밀어 자기 그림자(아크네)를 없앤다.
    let off = 1.6 * world_texel;
    let q = [
        p[0] + n[0] / nl * off + sun[0] * off * 0.5,
        p[1] + n[1] / nl * off + sun[1] * off * 0.5,
        p[2] + n[2] / nl * off + sun[2] * off * 0.5,
    ];
    let (x, y, z) = mul_pt(light_vp, q);
    if z <= 0.0 || z > 1.0 || x < 0.001 || x > 0.999 || y < 0.001 || y > 0.999 {
        return 1.0;
    }
    let bias = 0.0004;
    let mut sum = 0.0;
    for (dx, dy) in [
        (-1.0f32, -1.0f32), (0.0, -1.0), (1.0, -1.0),
        (-1.0, 0.0), (0.0, 0.0), (1.0, 0.0),
        (-1.0, 1.0), (0.0, 1.0), (1.0, 1.0),
    ] {
        // 그림자 맵은 화면처럼 위가 0행 — 샘플 좌표(v)는 아래가 0 이라 뒤집는다.
        let sx = ((x + dx * texel) * SHADOW as f32) as isize;
        let sy = ((1.0 - y - dy * texel) * SHADOW as f32) as isize;
        if sx < 0 || sy < 0 || sx >= SHADOW as isize || sy >= SHADOW as isize {
            sum += 1.0;
            continue;
        }
        let d = buf[sy as usize * SHADOW + sx as usize];
        if z - bias <= d {
            sum += 1.0;
        }
    }
    sum / 9.0
}

/// 삼각형 하나를 화면 좌표로 — 실패하면 false.
fn project3(
    vp: &[f32; 16],
    v: &[f32],
    t: usize,
    w: f32,
    h: f32,
    out: &mut [(f32, f32, f32); 3],
    clip: bool,
) -> bool {
    for k in 0..3 {
        let o = (t * 3 + k) * FLOATS_PER_VERTEX;
        let p = [v[o], v[o + 1], v[o + 2]];
        let x = vp[0] * p[0] + vp[4] * p[1] + vp[8] * p[2] + vp[12];
        let y = vp[1] * p[0] + vp[5] * p[1] + vp[9] * p[2] + vp[13];
        let z = vp[2] * p[0] + vp[6] * p[1] + vp[10] * p[2] + vp[14];
        let ww = vp[3] * p[0] + vp[7] * p[1] + vp[11] * p[2] + vp[15];
        if clip && ww <= 0.05 {
            return false;
        }
        let ww = if ww.abs() < 1e-6 { 1e-6 } else { ww };
        out[k] = (((x / ww) * 0.5 + 0.5) * w, (0.5 - (y / ww) * 0.5) * h, z / ww);
    }
    true
}

/// 행렬 곱 — 창 좌표(0..1) + 창 깊이.
fn mul_pt(vp: &[f32; 16], p: [f32; 3]) -> (f32, f32, f32) {
    let x = vp[0] * p[0] + vp[4] * p[1] + vp[8] * p[2] + vp[12];
    let y = vp[1] * p[0] + vp[5] * p[1] + vp[9] * p[2] + vp[13];
    let z = vp[2] * p[0] + vp[6] * p[1] + vp[10] * p[2] + vp[14];
    let ww = vp[3] * p[0] + vp[7] * p[1] + vp[11] * p[2] + vp[15];
    let ww = if ww.abs() < 1e-6 { 1e-6 } else { ww };
    (x / ww * 0.5 + 0.5, y / ww * 0.5 + 0.5, z / ww * 0.5 + 0.5)
}

/// 삼각형 래스터 — 픽셀마다 (버퍼 번호, 무게 3개, 깊이)를 넘긴다.
fn raster<F>(sp: &[(f32, f32, f32); 3], w: usize, h: usize, mut f: F)
where
    F: FnMut(usize, f32, f32, f32, f32, ()),
{
    let minx = sp.iter().map(|p| p.0).fold(f32::MAX, f32::min).floor().max(0.0) as usize;
    let maxx = (sp.iter().map(|p| p.0).fold(f32::MIN, f32::max).ceil() as i64).clamp(0, w as i64) as usize;
    let miny = sp.iter().map(|p| p.1).fold(f32::MAX, f32::min).floor().max(0.0) as usize;
    let maxy = (sp.iter().map(|p| p.1).fold(f32::MIN, f32::max).ceil() as i64).clamp(0, h as i64) as usize;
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
            f(y * w + x, w0, w1, w2, z, ());
        }
    }
}
