//! 미리보기 — 러스트 GLES 렌더러가 쓰는 **같은 조명·그림자·카메라**를 소프트웨어로 한 장 그려
//! PPM 으로 낸다(폰 없이 장면을 눈으로 확인하는 용도, APK 에는 들어가지 않는다).
//!
//! 1) 태양 시점 깊이(그림자 맵)를 먼저 채우고, 2) 메인 패스에서 셰이더와 같은 식으로 칠한다.
//! 그래서 APK 를 열지 않고도 밝기·그림자·색이 맞는지 눈과 숫자로 확인할 수 있다.
//!
//! 사용: `cargo run --release --bin snapshot3d -- OUT.ppm [yaw] [dist] [tx] [tz] [pitch] [width] [height]`

use rust_pet::gles::{light_view_proj, shade_surface, sun_dir, SUN_COLOR};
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

    // PARK_SHOT=1 — 시험용으로 세 기구에 로봇을 태워 놓고 한 장(탑승 자세 확인).
    if std::env::var("PARK_SHOT").is_ok() {
        use rust_pet::world::{Mode, Ride};
        for (k, ride) in [Ride::Coaster, Ride::Ferris, Ride::Carousel].iter().enumerate() {
            let i = 1 + k;
            w.pets[i].mode = Mode::Park;
            w.pets[i].ride = Some(*ride);
            w.pets[i].seat = if *ride == Ride::Ferris { 5 } else { 0 };
            w.pets[i].mode_until = w.clock + 60.0;
            let (pos, yaw) = ride.seat_pose(w.clock, 0);
            eprintln!("{:?} 좌석 {:?} yaw {yaw:.2}", ride, pos);
        }
    }

    let mut mesh = scene::static_mesh();
    let house_shot = std::env::var("HOUSE_SHOT").is_ok();
    let robot_shot = std::env::var("ROBOT_SHOT").is_ok();

    // INTERIOR=번호 — 그 건물의 실내(지붕·앞벽을 걷어 낸 방)를 그 건물 자리에서 그린다.
    if let Ok(v) = std::env::var("INTERIOR") {
        let idx: usize = v.parse().unwrap_or(0);
        let bs = scene::buildings(&w);
        let b = *bs.get(idx).expect("건물 번호");
        // 미리보기용 — 그 건물에 어울리는 로봇을 안에 세워 둔다.
        use rust_pet::world::Mode;
        let mode = match b.kind {
            scene::BuildingKind::Garage => Some(Mode::Garage),
            scene::BuildingKind::RepairShop => Some(Mode::Tune),
            scene::BuildingKind::Factory => Some(Mode::Job(3)),
            scene::BuildingKind::Bank => Some(Mode::Bank),
            scene::BuildingKind::Shop(_) => Some(Mode::Shop),
            scene::BuildingKind::Ticket => Some(Mode::Park),
            _ => None,
        };
        if let Some(m) = mode {
            for k in 1..3 {
                w.pets[k].mode = m;
                w.pets[k].mode_until = w.clock + 300.0;
            }
            w.pets[1].state_id = 7 * 4 + 2;
            w.pets[2].state_id = 9 * 4 + 1;
        }
        if matches!(b.kind, scene::BuildingKind::Home(_) | scene::BuildingKind::District(_)) {
            let id = match b.kind {
                scene::BuildingKind::District(k) => rust_pet::world::PET_COUNT + k,
                scene::BuildingKind::Home(i) => i,
                _ => 0,
            };
            w.pets[id].at_home = true;
            w.pets[id].state_id = 0 * 4 + 2;
            // 미리보기 — 살림이 자란 집(책상·책장까지)으로 그려 본다.
            w.pets[id].wallet.house = 6;
            if let Some(b2) = scene::buildings(&w).into_iter().find(|x| x.kind == b.kind) {
                let mut r = scene::Mesh::new();
                let mut ins = Vec::new();
                scene::interior_into(&w, &b2, w.clock, &mut r, &mut ins);
                mesh = r;
                cam.enter_interior(idx, &b2);
            }
        }
        let mut r = scene::Mesh::new();
        let mut inside = Vec::new();
        scene::interior_into(&w, &b, w.clock, &mut r, &mut inside);
        mesh = r;
        cam.enter_interior(idx, &b);
    }

    // EMOTION=1 — 로봇 5마리의 3D 감정 아이콘 + 안테나 사이 신호 구슬.
    if std::env::var("EMOTION").is_ok() {
        let wanted = ["heart", "note", "sparkle", "zzz", "question"];
        let mut r = scene::Mesh::new();
        let mut tops: Vec<[f32; 3]> = Vec::new();
        for (k, fx) in wanted.iter().enumerate() {
            let id = (0..rust_pet::states::STATE_COUNT)
                .find(|i| rust_pet::states::state(*i).face.effect == *fx)
                .unwrap_or(0);
            let mut p = w.pets[k].clone();
            p.state_id = id as u16;
            let x = (k as f32 - 2.0) * 1.15;
            let z = 9.0;
            // 카메라는 +z 쪽에서 본다 — 로봇은 +z(카메라 쪽)을 바라보게.
            let yaw = std::f32::consts::PI + (k as f32 - 2.0) * 0.12;
            let talking = k == 0 || k == 1;
            scene::robot(&mut r, [x, 0.0, z], yaw, &p, false, 1.7, talking);
            let top = [x, 1.45, z];
            let st = rust_pet::states::state(id);
            let emo = scene::rgb(st.color[0], st.color[1], st.color[2]);
            // 아이콘 평면이 카메라(+z)를 향하게 — 화면에서는 계속 돈다.
            scene::emotion_into(&mut r, 1.0, st.face.effect, top, 0.30, -1.45 + k as f32 * 0.12, 1.2, emo);
            tops.push([x, 0.0, z]);
        }
        // 첫 두 로봇 사이 — 신호 구슬이 안테나에서 안테나로 난다.
        scene::signal_orbs(
            &mut r,
            [tops[0][0], 1.34, tops[0][2] - 0.12],
            [tops[1][0], 1.34, tops[1][2] - 0.12],
            2.15,
            1.2,
            5.0,
        );
        // 마을 잔디 위에 세운 장면 — 아이콘만 둥둥 뜨지 않게 배경을 함께 그린다.
        let mut all = scene::static_mesh();
        all.v.extend_from_slice(&r.v);
        mesh = all;
        w.pets.iter().for_each(|_| ());
        cam.target = [0.0, 1.02, 9.0];
        cam.dist = 5.0;
        cam.pitch = 0.11;
        cam.yaw = 0.0;
    }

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
    } else if std::env::var("INTERIOR").is_err() && std::env::var("EMOTION").is_err() {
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
        let wp = tri_world(&mesh.v, t);
        for (sp, _wp, _iw) in near_clipped(&light_vp, &wp, SHADOW as f32, SHADOW as f32) {
            let sp = [(sp[0].0, sp[0].1, sp[0].2 * 0.5 + 0.5), (sp[1].0, sp[1].1, sp[1].2 * 0.5 + 0.5), (sp[2].0, sp[2].1, sp[2].2 * 0.5 + 0.5)];
            shadow_tris += 1;
            raster(&sp, SHADOW, SHADOW, |i, _w0, _w1, _w2, _z, _wp| {
                // 가장 가까운(작은) 깊이만 남긴다.
                if _z < smap[i] {
                    smap[i] = _z;
                }
            });
        }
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
        let o0 = t * 3 * FLOATS_PER_VERTEX;
        let n = [mesh.v[o0 + 3], mesh.v[o0 + 4], mesh.v[o0 + 5]];
        let col = [mesh.v[o0 + 6], mesh.v[o0 + 7], mesh.v[o0 + 8]];
        let glow = mesh.v[o0 + 9];
        let mat = mesh.v[o0 + 10];
        let world = tri_world(&mesh.v, t);
        // 카메라 뒤로 넘어가는 삼각형도 앞부분만 잘라 그린다(평원·산처럼 큰 면).
        for (sp, wp, iw) in near_clipped(&vp, &world, width as f32, height as f32) {
            drawn += 1;
            raster3(&sp, &wp, &iw, width, height, |i, _w0, _w1, _w2, z, pos| {
            if z >= depth[i] {
                return;
            }
            let k = i * 3;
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
            // 셰이더 main() 과 같은 식 — 재질(물·금속·유리) 프레넬 반사까지.
            let sun_col = [
                SUN_COLOR[0] * 0.94,
                SUN_COLOR[1] * 0.94,
                SUN_COLOR[2] * 0.94,
            ];
            let c = shade_surface(
                col, n, mat, pos, eye, sh, glow, sky_top, sky_horizon, sun_col,
            );
            depth[i] = z;
            color[k] = (c[0].clamp(0.0, 1.0) * 255.0) as u8;
            color[k + 1] = (c[1].clamp(0.0, 1.0) * 255.0) as u8;
            color[k + 2] = (c[2].clamp(0.0, 1.0) * 255.0) as u8;
        });
        }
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

/// 삼각형 하나의 월드 좌표 세 개.
fn tri_world(v: &[f32], t: usize) -> [[f32; 3]; 3] {
    let mut out = [[0.0f32; 3]; 3];
    for k in 0..3 {
        let o = (t * 3 + k) * FLOATS_PER_VERTEX;
        out[k] = [v[o], v[o + 1], v[o + 2]];
    }
    out
}

/// 카메라 앞(near)에서 잘린 삼각형들 — 화면 좌표·깊이·월드 좌표·1/w 를 함께 돌려준다.
///
/// 평원·먼 산처럼 아주 큰 삼각형은 카메라 뒤로 넘어가기 쉽다. 예전에는 그 삼각형을
/// 통째로 버려서 화면 아래가 뻥 뚫렸다(하늘색). 실제 GPU 처럼 교점을 구해 잘라 낸다.
type ScreenTri = ([(f32, f32, f32); 3], [[f32; 3]; 3], [f32; 3]);

fn near_clipped(vp: &[f32; 16], wp: &[[f32; 3]; 3], w: f32, h: f32) -> Vec<ScreenTri> {
    const NEAR: f32 = 0.05;
    let mut poly: Vec<([f32; 4], [f32; 3])> = Vec::with_capacity(4);
    for k in 0..3 {
        let p = wp[k];
        poly.push((
            [
                vp[0] * p[0] + vp[4] * p[1] + vp[8] * p[2] + vp[12],
                vp[1] * p[0] + vp[5] * p[1] + vp[9] * p[2] + vp[13],
                vp[2] * p[0] + vp[6] * p[1] + vp[10] * p[2] + vp[14],
                vp[3] * p[0] + vp[7] * p[1] + vp[11] * p[2] + vp[15],
            ],
            p,
        ));
    }
    // Sutherland–Hodgman — w = NEAR 평면
    let mut cut: Vec<([f32; 4], [f32; 3])> = Vec::with_capacity(4);
    for i in 0..poly.len() {
        let (ca, wa) = poly[i];
        let (cb, wb) = poly[(i + 1) % poly.len()];
        let da = ca[3] - NEAR;
        let db = cb[3] - NEAR;
        if da >= 0.0 {
            cut.push((ca, wa));
        }
        if (da > 0.0 && db < 0.0) || (da < 0.0 && db > 0.0) {
            let t = da / (da - db);
            let c = [
                ca[0] + (cb[0] - ca[0]) * t,
                ca[1] + (cb[1] - ca[1]) * t,
                ca[2] + (cb[2] - ca[2]) * t,
                ca[3] + (cb[3] - ca[3]) * t,
            ];
            let p = [
                wa[0] + (wb[0] - wa[0]) * t,
                wa[1] + (wb[1] - wa[1]) * t,
                wa[2] + (wb[2] - wa[2]) * t,
            ];
            cut.push((c, p));
        }
    }
    let proj = |c: [f32; 4]| -> (f32, f32, f32, f32) {
        let ww = if c[3].abs() < 1e-6 { 1e-6 } else { c[3] };
        (((c[0] / ww) * 0.5 + 0.5) * w, (0.5 - (c[1] / ww) * 0.5) * h, c[2] / ww, 1.0 / ww)
    };
    let mut out: Vec<ScreenTri> = Vec::with_capacity(2);
    for k in 1..cut.len().saturating_sub(1) {
        let (a, wa) = cut[0];
        let (b, wb) = cut[k];
        let (c, wc) = cut[k + 1];
        let (pa, pb, pc) = (proj(a), proj(b), proj(c));
        out.push((
            [(pa.0, pa.1, pa.2), (pb.0, pb.1, pb.2), (pc.0, pc.1, pc.2)],
            [wa, wb, wc],
            [pa.3, pb.3, pc.3],
        ));
    }
    out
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

/// 삼각형 래스터 — 픽셀마다 (버퍼 번호, 무게 3개, 깊이, 월드 좌표)를 넘긴다.
///
/// 월드 좌표는 **원근 보정**으로 보간한다(큰 평원·산에서 안개와 그림자가 어긋나지 않게).
fn raster3<F>(
    sp: &[(f32, f32, f32); 3],
    wp: &[[f32; 3]; 3],
    iw: &[f32; 3],
    w: usize,
    h: usize,
    mut f: F,
) where
    F: FnMut(usize, f32, f32, f32, f32, [f32; 3]),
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
            let b0 = ((x1 - px) * (y2 - py) - (x2 - px) * (y1 - py)) / area;
            let b1 = ((x2 - px) * (y0 - py) - (x0 - px) * (y2 - py)) / area;
            let b2 = 1.0 - b0 - b1;
            // 이웃 삼각형과 변을 공유할 때 반올림으로 1px 틈이 생기지 않게 아주 작게 봐준다.
            if b0 < -1e-4 || b1 < -1e-4 || b2 < -1e-4 {
                continue;
            }
            let z = b0 * sp[0].2 + b1 * sp[1].2 + b2 * sp[2].2;
            let q = b0 * iw[0] + b1 * iw[1] + b2 * iw[2];
            let q = if q.abs() < 1e-9 { 1e-9 } else { q };
            let pos = [
                (b0 * iw[0] * wp[0][0] + b1 * iw[1] * wp[1][0] + b2 * iw[2] * wp[2][0]) / q,
                (b0 * iw[0] * wp[0][1] + b1 * iw[1] * wp[1][1] + b2 * iw[2] * wp[2][1]) / q,
                (b0 * iw[0] * wp[0][2] + b1 * iw[1] * wp[1][2] + b2 * iw[2] * wp[2][2]) / q,
            ];
            f(y * w + x, b0, b1, b2, z, pos);
        }
    }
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
