//! 순수 러스트 3D 장면 `v2.0.0` — 마을·두 트랙·차고·수리소·놀이공원·로봇·자동차의
//! **정점 매시를 직접 만든다**(외부 라이브러리 0개). GL 호출은 [`crate::gles`] 가 한다.
//!
//! * 정적 매시: 땅·도로·타원 트랙·S자 서킷·상가·공장·은행·단지·차고·수리소·놀이공원
//!   (롤러코스터 레일·관람차·회전목마)·나무·가로등·벤치·분수·놀이터.
//! * 동적 매시: 로봇 15마리, 그들이 모는 자동차, 집(단계별), 롤러코스터 열차,
//!   관람차 캐빈, 회전목마 목마, 차고에 세워 둔 차.
//!
//! 좌표는 모두 **월드 좌표**로 바로 만든다 — 그래서 GPU 로 행렬을 하나(uMvp)만 보내면 된다.

use std::f32::consts::{PI, TAU};

use crate::econ;
use crate::layout;
use crate::world::{Pet, World, ACTOR_COUNT};

/// 정점 하나 = 위치(3) + 법선(3) + 색(3) + 발광(1) = 10 float.
///
/// 마지막 `발광` 은 0..1 — 1 이면 빛을 받지 않고 스스로 빛난다(로봇 눈·가슴 LED·안테나·가로등).
pub const FLOATS_PER_VERTEX: usize = 10;
/// 정점 하나의 바이트 크기.
pub const STRIDE: i32 = (FLOATS_PER_VERTEX * 4) as i32;

pub type Col = [f32; 3];

/// 0..255 색 → 0..1.
pub fn rgb(r: u8, g: u8, b: u8) -> Col {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0]
}

pub fn shade(c: Col, k: f32) -> Col {
    [(c[0] * k).clamp(0.0, 1.0), (c[1] * k).clamp(0.0, 1.0), (c[2] * k).clamp(0.0, 1.0)]
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn mul(a: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn norm(a: [f32; 3]) -> f32 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}
fn unit(a: [f32; 3]) -> [f32; 3] {
    let n = norm(a);
    if n < 1e-6 {
        [0.0, 1.0, 0.0]
    } else {
        mul(a, 1.0 / n)
    }
}

/// 매시 — 정점 배열. 삼각형마다 법선을 계산해 넣는다.
pub struct Mesh {
    pub v: Vec<f32>,
    /// 지금부터 넣는 삼각형의 발광값(0..1) — 펜 굵기처럼 쓰는 값.
    pub glow: f32,
}

impl Default for Mesh {
    fn default() -> Self {
        Self::new()
    }
}

impl Mesh {
    pub fn new() -> Self {
        Mesh { v: Vec::with_capacity(4096 * FLOATS_PER_VERTEX), glow: 0.0 }
    }

    pub fn len(&self) -> usize {
        self.v.len() / FLOATS_PER_VERTEX
    }

    pub fn is_empty(&self) -> bool {
        self.v.is_empty()
    }

    /// 평평한 음영 — 삼각형의 법선을 그대로 쓴다.
    pub fn tri(&mut self, a: [f32; 3], b: [f32; 3], c: [f32; 3], col: Col) {
        let n = unit(cross(sub(b, a), sub(c, a)));
        let g = self.glow;
        for p in [a, b, c] {
            self.v.extend_from_slice(&[p[0], p[1], p[2], n[0], n[1], n[2], col[0], col[1], col[2], g]);
        }
    }

    /// 발광값을 바꿔 가며 그린다 — 끝나면 원래 값으로 돌려놓는다.
    pub fn with_glow<F: FnOnce(&mut Mesh)>(&mut self, glow: f32, f: F) {
        let was = self.glow;
        self.glow = glow.clamp(0.0, 1.0);
        f(self);
        self.glow = was;
    }

    pub fn quad(&mut self, a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3], col: Col) {
        self.tri(a, b, c, col);
        self.tri(a, c, d, col);
    }

    /// yaw 로 돌린 상자 — `hz` 는 바라보는 방향(앞뒤), `hx` 는 옆.
    pub fn boxat(&mut self, c: [f32; 3], yaw: f32, hx: f32, hy: f32, hz: f32, col: Col) {
        self.box_colored(c, yaw, hx, hy, hz, col, shade(col, 0.82));
    }

    /// 위쪽 색을 따로 주는 상자(지붕·모자). — 발광 상자(눈·LED)는 `with_glow` 로 감싼다.
    pub fn box_colored(&mut self, c: [f32; 3], yaw: f32, hx: f32, hy: f32, hz: f32, side: Col, top: Col) {
        let f = [yaw.sin(), 0.0, -yaw.cos()];
        let r = [yaw.cos(), 0.0, yaw.sin()];
        let up = [0.0, 1.0, 0.0];
        let p = |sx: f32, sy: f32, sz: f32| -> [f32; 3] {
            add(add(add(c, mul(r, sx * hx)), mul(up, sy * hy)), mul(f, sz * hz))
        };
        let (a, b, cc, d) = (p(-1.0, -1.0, -1.0), p(1.0, -1.0, -1.0), p(1.0, -1.0, 1.0), p(-1.0, -1.0, 1.0));
        let (e, f2, g, h) = (p(-1.0, 1.0, -1.0), p(1.0, 1.0, -1.0), p(1.0, 1.0, 1.0), p(-1.0, 1.0, 1.0));
        let down = shade(side, 0.6);
        self.quad(e, h, g, f2, top); // 위
        self.quad(a, b, cc, d, down); // 아래
        self.quad(a, e, f2, b, side); // 뒤(-z)
        self.quad(d, cc, g, h, side); // 앞(+z)
        self.quad(a, d, h, e, shade(side, 0.9)); // 왼
        self.quad(b, f2, g, cc, shade(side, 0.95)); // 오른
    }

    /// 축에 맞춘 건물 상자(회전 없음) — (cx,cz) 중심, y0..y1 높이.
    pub fn block(&mut self, cx: f32, cz: f32, y0: f32, y1: f32, hx: f32, hz: f32, col: Col) {
        self.boxat([cx, (y0 + y1) * 0.5, cz], 0.0, hx, (y1 - y0) * 0.5, hz, col);
    }

    /// yaw 로 돌린 건물 상자.
    pub fn block_rot(&mut self, cx: f32, cz: f32, y0: f32, y1: f32, hx: f32, hz: f32, yaw: f32, col: Col) {
        self.boxat([cx, (y0 + y1) * 0.5, cz], yaw, hx, (y1 - y0) * 0.5, hz, col);
    }

    /// 두 점을 잇는 들보(레일·기둥·다리) — w 는 폭, h 는 두께.
    pub fn beam(&mut self, a: [f32; 3], b: [f32; 3], w: f32, h: f32, col: Col) {
        let d = sub(b, a);
        let len = norm(d);
        if len < 1e-4 {
            return;
        }
        let u = mul(d, 1.0 / len);
        let mut right = cross(u, [0.0, 1.0, 0.0]);
        if norm(right) < 1e-3 {
            right = cross(u, [1.0, 0.0, 0.0]);
        }
        let right = unit(right);
        let up = unit(cross(right, u));
        let p = |t: f32, sx: f32, sy: f32| -> [f32; 3] {
            add(add(add(a, mul(u, t * len)), mul(right, sx * w * 0.5)), mul(up, sy * h * 0.5))
        };
        let (p0, p1, p2, p3) = (p(0.0, -1.0, -1.0), p(1.0, -1.0, -1.0), p(1.0, 1.0, -1.0), p(0.0, 1.0, -1.0));
        let (q0, q1, q2, q3) = (p(0.0, -1.0, 1.0), p(1.0, -1.0, 1.0), p(1.0, 1.0, 1.0), p(0.0, 1.0, 1.0));
        let side = shade(col, 0.86);
        self.quad(p0, p1, p2, p3, side);
        self.quad(q0, q1, q2, q3, side);
        self.quad(p0, q0, q1, p1, shade(col, 0.7));
        self.quad(p3, p2, q2, q3, shade(col, 0.95));
        self.quad(p0, p3, q3, q0, side);
        self.quad(p1, q1, q2, p2, side);
    }

    /// 수직 원기둥 — 바닥 y0, 꼭대기 y1.
    pub fn cylinder(&mut self, cx: f32, cz: f32, y0: f32, y1: f32, r: f32, segs: usize, col: Col) {
        let n = segs.max(6);
        for k in 0..n {
            let a0 = k as f32 / n as f32 * TAU;
            let a1 = (k + 1) as f32 / n as f32 * TAU;
            let (s0, c0) = a0.sin_cos();
            let (s1, c1) = a1.sin_cos();
            let p0 = [cx + c0 * r, y0, cz + s0 * r];
            let p1 = [cx + c1 * r, y0, cz + s1 * r];
            let p2 = [cx + c1 * r, y1, cz + s1 * r];
            let p3 = [cx + c0 * r, y1, cz + s0 * r];
            self.quad(p0, p1, p2, p3, if k % 2 == 0 { col } else { shade(col, 0.93) });
        }
    }

    /// 원뿔(지붕·나무).
    pub fn cone(&mut self, cx: f32, cz: f32, y0: f32, y1: f32, r: f32, segs: usize, col: Col) {
        let n = segs.max(6);
        let apex = [cx, y1, cz];
        for k in 0..n {
            let a0 = k as f32 / n as f32 * TAU;
            let a1 = (k + 1) as f32 / n as f32 * TAU;
            let p0 = [cx + a0.cos() * r, y0, cz + a0.sin() * r];
            let p1 = [cx + a1.cos() * r, y0, cz + a1.sin() * r];
            self.tri(p0, p1, apex, if k % 2 == 0 { col } else { shade(col, 0.92) });
        }
    }

    /// 수평 원판.
    pub fn disc(&mut self, cx: f32, cz: f32, y: f32, r: f32, segs: usize, col: Col) {
        let n = segs.max(6);
        let c = [cx, y, cz];
        for k in 0..n {
            let a0 = k as f32 / n as f32 * TAU;
            let a1 = (k + 1) as f32 / n as f32 * TAU;
            self.tri(c, [cx + a1.cos() * r, y, cz + a1.sin() * r], [cx + a0.cos() * r, y, cz + a0.sin() * r], col);
        }
    }

    /// 띠(도로·트랙) — 닫힌 고리 점 목록을 따라 폭 `half` 의 평평한 띠를 만든다.
    pub fn ribbon(&mut self, pts: &[(f32, f32)], half: f32, y: f32, col: Col) {
        let n = pts.len();
        if n < 3 {
            return;
        }
        for i in 0..n {
            let a = pts[i];
            let b = pts[(i + 1) % n];
            let (dx, dz) = (b.0 - a.0, b.1 - a.1);
            let d = (dx * dx + dz * dz).sqrt().max(1e-5);
            let (nx, nz) = (-dz / d, dx / d);
            let p0 = [a.0 + nx * half, y, a.1 + nz * half];
            let p1 = [b.0 + nx * half, y, b.1 + nz * half];
            let p2 = [b.0 - nx * half, y, b.1 - nz * half];
            let p3 = [a.0 - nx * half, y, a.1 - nz * half];
            self.quad(p0, p1, p2, p3, col);
        }
    }

    /// 차선 경계선 — 점 목록의 한쪽 가장자리에 가는 띠.
    pub fn edge_stripe(&mut self, pts: &[(f32, f32)], off: f32, width: f32, y: f32, col: Col, step: usize) {
        let n = pts.len();
        if n < 3 {
            return;
        }
        for i in (0..n).step_by(step.max(1)) {
            let a = pts[i];
            let b = pts[(i + 1) % n];
            let (dx, dz) = (b.0 - a.0, b.1 - a.1);
            let d = (dx * dx + dz * dz).sqrt().max(1e-5);
            let (nx, nz) = (-dz / d, dx / d);
            let o0 = off - width * 0.5;
            let o1 = off + width * 0.5;
            let p0 = [a.0 + nx * o0, y, a.1 + nz * o0];
            let p1 = [b.0 + nx * o0, y, b.1 + nz * o0];
            let p2 = [b.0 + nx * o1, y, b.1 + nz * o1];
            let p3 = [a.0 + nx * o1, y, a.1 + nz * o1];
            self.quad(p0, p1, p2, p3, col);
        }
    }
}

// ---------------------------------------------------------------- 롤러코스터 곡선

/// 롤러코스터 레일 위 좌표(진행도 0..1) — 닫힌 Catmull-Rom.
pub fn coaster_point(p: f32) -> [f32; 3] {
    let n = layout::COASTER_CTRL.len();
    let p = p.rem_euclid(1.0);
    let f = p * n as f32;
    let i = f.floor() as usize % n;
    let t = f - f.floor();
    let g = |k: usize| {
        let (x, z, h) = layout::COASTER_CTRL[k % n];
        [x, h, z]
    };
    let (p0, p1, p2, p3) = (g(i + n - 1), g(i), g(i + 1), g(i + 2));
    let t2 = t * t;
    let t3 = t2 * t;
    let at = |a: f32, b: f32, c: f32, d: f32| {
        0.5 * ((2.0 * b) + (-a + c) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2 + (-a + 3.0 * b - 3.0 * c + d) * t3)
    };
    [at(p0[0], p1[0], p2[0], p3[0]), at(p0[1], p1[1], p2[1], p3[1]), at(p0[2], p1[2], p2[2], p3[2])]
}

/// 롤러코스터 열차 위치(초당 0.055바퀴 — 천천히 한 바퀴).
pub fn coaster_train_pos(clock: f32, car: usize) -> (f32, f32, f32) {
    let p = (clock * 0.055 - car as f32 * 0.012).rem_euclid(1.0);
    let a = coaster_point(p);
    (a[0], a[1], a[2])
}

// ---------------------------------------------------------------- 정적 매시(마을)

const GRASS: Col = [0.62, 0.83, 0.55];
const GRASS_DARK: Col = [0.55, 0.77, 0.48];
const SAND: Col = [0.91, 0.86, 0.70];
const ASPHALT: Col = [0.47, 0.49, 0.54];
const BRICK: Col = [0.85, 0.50, 0.42];
const WHITE: Col = [0.97, 0.97, 0.95];
const STEEL: Col = [0.70, 0.75, 0.84];
const WOOD: Col = [0.63, 0.47, 0.33];
const LEAF: Col = [0.37, 0.64, 0.39];
const LEAF2: Col = [0.45, 0.72, 0.44];

/// 시험이 쓰는 잔디색 — 햇빛 아래 화면에 나갈 색과 거의 같다.
pub const GRASS_PASTEL: Col = GRASS;

/// 집 단계별 벽 색 — 텐트에서 스마트 타워까지.
const HOUSE_COLORS: [Col; 10] = [
    [0.82, 0.72, 0.52],
    [0.72, 0.55, 0.40],
    [0.75, 0.74, 0.70],
    [0.86, 0.80, 0.66],
    [0.80, 0.72, 0.62],
    [0.72, 0.66, 0.74],
    [0.66, 0.76, 0.70],
    [0.78, 0.68, 0.56],
    [0.86, 0.82, 0.74],
    [0.66, 0.76, 0.86],
];

/// 차 등급 색 — 스쿠터(주황) → 슈퍼카(빨강).
const CAR_COLORS: [Col; 7] = [
    [0.7, 0.7, 0.7],
    [0.95, 0.72, 0.30],
    [0.55, 0.80, 0.92],
    [0.36, 0.52, 0.86],
    [0.92, 0.30, 0.34],
    [0.98, 0.84, 0.26],
    [0.72, 0.24, 0.86],
];

/// 마을 전체의 정적 구조물 — 한 번만 만든다.
pub fn static_mesh() -> Mesh {
    let mut m = Mesh::new();
    let s = layout::scenery();

    // ---- 땅 — 큰 삼각형 하나 대신 바둑판으로 나눠 그린다(원거리 클리핑·안개가 고르게).
    let (gx0, gx1) = (layout::GROUND_X0, layout::GROUND_X1);
    let gz = layout::GROUND_Z;
    let cols = 24;
    let rows = 8;
    for i in 0..cols {
        let x0 = gx0 + (gx1 - gx0) * i as f32 / cols as f32;
        let x1 = gx0 + (gx1 - gx0) * (i + 1) as f32 / cols as f32;
        for j in 0..rows {
            let z0 = -gz + 2.0 * gz * j as f32 / rows as f32;
            let z1 = -gz + 2.0 * gz * (j + 1) as f32 / rows as f32;
            let tone = if (i + j) % 2 == 0 { GRASS } else { shade(GRASS, 0.985) };
            m.quad([x0, 0.0, z0], [x0, 0.0, z1], [x1, 0.0, z1], [x1, 0.0, z0], tone);
        }
    }
    // 땅 둘레 — 아래로 떨어지는 흙 단면
    let half_x = (gx1 - gx0) * 0.5;
    let cx = (gx0 + gx1) * 0.5;
    m.block(cx, 0.0, -1.2, -0.06, half_x, gz, [0.42, 0.34, 0.26]);
    // 마을 판·공원·산책로·놀이터
    m.disc(0.0, 0.0, 0.02, layout::VILLAGE_RADIUS, 48, GRASS_DARK);
    m.disc(0.0, 0.0, 0.05, layout::PARK_RADIUS, 40, [0.48, 0.74, 0.40]);
    m.ring(0.0, 0.0, 0.04, layout::WALKWAY_RADIUS - 0.4, layout::WALKWAY_RADIUS + 0.4, 48, SAND);
    let (pgx, pgz) = layout::playground_center();
    m.disc(pgx, pgz, 0.04, layout::SANDBOX_RADIUS, 24, SAND);
    // 상가 거리 포장
    m.block(
        (layout::STREET_X0 + layout::STREET_X1) * 0.5,
        0.0,
        0.01,
        0.05,
        (layout::STREET_X1 - layout::STREET_X0) * 0.5,
        layout::STREET_Z,
        [0.72, 0.70, 0.66],
    );
    // 놀이공원 마당
    m.disc(layout::AMUSE_CX, layout::AMUSE_CZ, 0.03, layout::AMUSE_R, 56, SAND);
    m.disc(layout::AMUSE_CX, layout::AMUSE_CZ, 0.06, 3.2, 20, [0.80, 0.62, 0.42]);

    // ---- 타원 트랙(맨몸 달리기)
    let oval: Vec<(f32, f32)> = (0..96).map(|k| layout::track_point(k as f32 / 96.0, 0.0)).collect();
    m.ribbon(&oval, layout::TRACK_HALF_WIDTH, 0.06, BRICK);
    m.edge_stripe(&oval, layout::TRACK_HALF_WIDTH - 0.12, 0.10, 0.07, WHITE, 3);
    let (fx, fz) = layout::finish_point();
    m.block(fx, fz, 0.07, 0.09, 0.18, layout::TRACK_HALF_WIDTH + 0.2, WHITE);

    // ---- 자동차 S자 서킷
    let cir: Vec<(f32, f32)> = (0..300).map(|k| layout::circuit_point(k as f32 / 300.0)).collect();
    m.ribbon(&cir, layout::CAR_HALF_WIDTH, 0.06, ASPHALT);
    m.edge_stripe(&cir, layout::CAR_HALF_WIDTH - 0.10, 0.12, 0.075, [0.90, 0.86, 0.36], 2);
    // 커브 — 빨강·흰색 번갈아
    for k in (0..300).step_by(4) {
        let a = cir[k];
        let b = cir[(k + 4) % 300];
        let (dx, dz) = (b.0 - a.0, b.1 - a.1);
        let d = (dx * dx + dz * dz).sqrt().max(1e-4);
        let (nx, nz) = (-dz / d, dx / d);
        let off = layout::CAR_HALF_WIDTH + 0.16;
        let col = if (k / 4) % 2 == 0 { [0.88, 0.24, 0.24] } else { WHITE };
        let p0 = [a.0 + nx * off, 0.07, a.1 + nz * off];
        let p1 = [b.0 + nx * off, 0.07, b.1 + nz * off];
        let p2 = [b.0 + nx * (off + 0.24), 0.07, b.1 + nz * (off + 0.24)];
        let p3 = [a.0 + nx * (off + 0.24), 0.07, a.1 + nz * (off + 0.24)];
        m.quad(p0, p1, p2, p3, col);
    }
    let (cfx, cfz) = layout::car_finish_point();
    m.block(cfx, cfz, 0.075, 0.095, 0.24, layout::CAR_HALF_WIDTH + 0.3, WHITE);
    // 서킷 입구 표지
    m.block(cfx + 3.0, cfz + 2.6, 0.0, 2.4, 0.08, 0.08, WHITE);
    m.block(cfx + 3.0, cfz + 3.6, 2.2, 3.1, 1.4, 0.06, [0.92, 0.30, 0.30]);

    // ---- 집 10채(기단만 — 단계별 몸체는 동적) + 현관 길
    for i in 0..10 {
        let (hx, hz) = layout::house_center(i);
        let a = layout::home_angle(i);
        m.block_rot(hx, hz, 0.0, 0.16, layout::HOUSE_HALF_W + 0.22, layout::HOUSE_HALF_D + 0.22, a, [0.80, 0.78, 0.72]);
        let (sx, sz) = layout::house_stand(i);
        let dx = sx - hx;
        let dz = sz - hz;
        let d = (dx * dx + dz * dz).sqrt().max(1e-3);
        m.beam([hx + dx / d * 0.6, 0.05, hz + dz / d * 0.6], [sx, 0.05, sz], 0.55, 0.02, [0.72, 0.68, 0.62]);
    }

    // ---- 상가 6곳
    for sp in layout::SHOPS.iter() {
        let (sx, sz) = layout::shop_center(sp.id);
        let c = rgb(sp.color[0], sp.color[1], sp.color[2]);
        m.block(sx, sz, 0.0, 2.3, layout::SHOP_HALF_W, layout::SHOP_HALF_D, c);
        m.block(sx, sz, 2.3, 2.6, layout::SHOP_HALF_W + 0.18, layout::SHOP_HALF_D + 0.18, shade(c, 0.7));
        // 간판
        m.block(sx - layout::SHOP_HALF_D - 0.05, sz, 1.7, 2.15, 0.06, layout::SHOP_HALF_W * 0.8, shade(c, 1.15));
        // 진열창
        m.block(sx - layout::SHOP_HALF_D - 0.03, sz, 0.55, 1.45, 0.04, layout::SHOP_HALF_W * 0.7, [0.96, 0.97, 0.92]);
    }

    // ---- 협동조합 공장
    let f = layout::FACTORY_CX;
    let fz2 = layout::FACTORY_CZ;
    let fc = [0.44, 0.52, 0.70];
    m.block(f - layout::FACTORY_HALF_W, fz2, 0.0, 3.2, 0.18, layout::FACTORY_HALF_D, fc);
    m.block(f + layout::FACTORY_HALF_W, fz2, 0.0, 3.2, 0.18, layout::FACTORY_HALF_D, fc);
    m.block(f, fz2 - layout::FACTORY_HALF_D, 0.0, 3.2, layout::FACTORY_HALF_W, 0.18, shade(fc, 0.9));
    // 앞벽(문 비우기)
    let door = layout::FACTORY_DOOR * 0.5;
    for s in [-1.0f32, 1.0] {
        let seg = layout::FACTORY_HALF_W - door;
        m.block(f + s * (door + seg * 0.5), fz2 + layout::FACTORY_HALF_D, 0.0, 3.2, seg * 0.5, 0.18, fc);
    }
    m.block(f, fz2, 3.2, 3.55, layout::FACTORY_HALF_W + 0.3, layout::FACTORY_HALF_D + 0.3, [0.55, 0.62, 0.78]);
    m.cylinder(f + 4.6, fz2 - 4.0, 3.5, 5.4, 0.45, 10, [0.70, 0.70, 0.72]);
    // 컨베이어·기계
    for &(x, z, kind) in layout::FACTORY_SPOTS.iter() {
        let c = match kind {
            "conveyor" => [0.35, 0.38, 0.42],
            "machine" => [0.86, 0.66, 0.28],
            "warehouse" => [0.60, 0.52, 0.40],
            _ => [0.70, 0.60, 0.46],
        };
        m.block(x, z, 0.0, 0.75, 0.55, 0.45, c);
        if kind == "conveyor" {
            m.block(x, z, 0.75, 0.82, 0.62, 0.5, [0.24, 0.26, 0.3]);
        }
    }

    // ---- 마을 은행
    let b = (layout::BANK_CX, layout::BANK_CZ);
    let bc = [0.62, 0.72, 0.80];
    let bd = layout::BANK_DOOR * 0.5;
    m.block(b.0 - layout::BANK_HALF_W, b.1, 0.0, 2.6, 0.18, layout::BANK_HALF_D, bc);
    m.block(b.0 + layout::BANK_HALF_W, b.1, 0.0, 2.6, 0.18, layout::BANK_HALF_D, bc);
    m.block(b.0, b.1 + layout::BANK_HALF_D, 0.0, 2.6, layout::BANK_HALF_W, 0.18, bc);
    for s in [-1.0f32, 1.0] {
        let seg = layout::BANK_HALF_W - bd;
        m.block(b.0 + s * (bd + seg * 0.5), b.1 - layout::BANK_HALF_D, 0.0, 2.6, seg * 0.5, 0.18, bc);
    }
    m.block(b.0, b.1, 2.6, 2.95, layout::BANK_HALF_W + 0.3, layout::BANK_HALF_D + 0.3, [0.70, 0.78, 0.86]);
    // 기둥 네 개
    for sx in [-1.0f32, 1.0] {
        for sz in [-1.0f32, 1.0] {
            m.cylinder(b.0 + sx * (layout::BANK_HALF_W - 0.4), b.1 + sz * (layout::BANK_HALF_D - 0.4), 0.0, 2.6, 0.16, 8, WHITE);
        }
    }

    // ---- 남쪽 주거 단지
    for i in 0..layout::DISTRICT_COUNT {
        let (dx, dz) = layout::district_center(i);
        let c = [[0.72, 0.62, 0.52], [0.66, 0.72, 0.62], [0.70, 0.68, 0.78], [0.78, 0.72, 0.60], [0.74, 0.66, 0.70]][i % 5];
        m.block(dx, dz, 0.0, 1.7, layout::DISTRICT_HALF_W, layout::DISTRICT_HALF_D, c);
        m.cone(dx, dz, 1.7, 2.7, layout::DISTRICT_HALF_W + 0.35, 4, shade(c, 0.65));
    }

    // ---- 차고 — 앞이 열린 건물 + 주차선
    let g = (layout::GARAGE_CX, layout::GARAGE_CZ);
    let gc = [0.66, 0.56, 0.46];
    m.block(g.0 + layout::GARAGE_HALF_D, g.1, 0.0, 3.0, 0.16, layout::GARAGE_HALF_W, gc);
    m.block(g.0, g.1 - layout::GARAGE_HALF_W, 0.0, 3.0, layout::GARAGE_HALF_D, 0.16, gc);
    m.block(g.0, g.1 + layout::GARAGE_HALF_W, 0.0, 3.0, layout::GARAGE_HALF_D, 0.16, gc);
    m.block(g.0, g.1, 3.0, 3.3, layout::GARAGE_HALF_D + 0.35, layout::GARAGE_HALF_W + 0.35, [0.50, 0.52, 0.58]);
    // 간판 "차고"
    m.block(g.0 - layout::GARAGE_HALF_D + 0.05, g.1, 2.3, 2.9, 0.05, 1.5, [0.95, 0.78, 0.30]);
    for k in 0..layout::GARAGE_BAYS {
        let (bx, bz, _) = layout::garage_bay(k);
        m.block(bx, bz, 0.005, 0.03, 1.05, 0.05, WHITE);
        m.block(bx, bz + 0.5, 0.005, 0.03, 1.05, 0.05, WHITE);
    }

    // ---- 수리소(튜닝샵)
    let t = (layout::SHOP_CX, layout::SHOP_CZ);
    let tc = [0.52, 0.58, 0.64];
    m.block(t.0 + layout::SHOP_D, t.1, 0.0, 3.4, 0.17, layout::SHOP_W, tc);
    m.block(t.0, t.1 - layout::SHOP_W, 0.0, 3.4, layout::SHOP_D, 0.17, tc);
    m.block(t.0, t.1 + layout::SHOP_W, 0.0, 3.4, layout::SHOP_D, 0.17, tc);
    let td = 2.4 * 0.5;
    for s in [-1.0f32, 1.0] {
        let seg = layout::SHOP_W - td;
        m.block(t.0 - layout::SHOP_D, t.1 + s * (td + seg * 0.5), 0.0, 3.4, 0.17, seg * 0.5, tc);
    }
    m.block(t.0, t.1, 3.4, 3.75, layout::SHOP_D + 0.35, layout::SHOP_W + 0.35, [0.40, 0.44, 0.50]);
    // 리프트와 공구대
    m.block(t.0 + 0.6, t.1, 0.05, 0.22, 1.3, 1.7, [0.92, 0.78, 0.24]);
    m.cylinder(t.0 + 0.6, t.1 - 1.2, 0.0, 1.9, 0.10, 8, [0.86, 0.30, 0.26]);
    m.cylinder(t.0 + 0.6, t.1 + 1.2, 0.0, 1.9, 0.10, 8, [0.86, 0.30, 0.26]);
    m.block(t.0 + 2.0, t.1 + 2.2, 0.0, 1.1, 0.5, 0.7, [0.70, 0.34, 0.26]);
    // 간판
    m.block(t.0 - layout::SHOP_D - 0.06, t.1, 2.6, 3.2, 0.06, 1.7, [0.30, 0.72, 0.86]);

    // ---- 놀이공원
    build_amusement(&mut m);

    // ---- 나무·가로등·벤치·분수·놀이터
    for &(x, z, sz) in s.trees.iter() {
        let h = 1.6 * sz + 0.9;
        m.cylinder(x, z, 0.0, h * 0.55, 0.12 * sz, 6, WOOD);
        m.cone(x, z, h * 0.45, h * 1.15, 0.85 * sz, 7, LEAF);
        m.cone(x, z, h * 0.85, h * 1.45, 0.62 * sz, 7, LEAF2);
    }
    for &(x, z) in s.lamps.iter() {
        m.cylinder(x, z, 0.0, 2.5, 0.07, 5, [0.35, 0.36, 0.4]);
        m.block(x, z, 2.5, 2.68, 0.16, 0.16, [1.0, 0.94, 0.68]);
    }
    for &(x, z, yaw) in s.benches.iter() {
        m.boxat([x, 0.30, z], yaw, 0.22, 0.05, 0.85, WOOD);
        m.boxat([x, 0.55, z], yaw + 0.0, 0.05, 0.22, 0.85, shade(WOOD, 0.9));
    }
    // 분수
    m.cylinder(0.0, 0.0, 0.0, 0.35, layout::FOUNTAIN_RADIUS, 20, [0.82, 0.80, 0.76]);
    m.disc(0.0, 0.0, 0.36, layout::FOUNTAIN_RADIUS - 0.16, 20, [0.42, 0.66, 0.88]);
    m.cylinder(0.0, 0.0, 0.36, 1.0, 0.18, 8, [0.86, 0.86, 0.82]);
    m.disc(0.0, 0.0, 1.02, 0.42, 12, [0.55, 0.75, 0.92]);

    // 놀이터 기구
    for &(lx, lz, _r, kind) in layout::PLAY_GEAR.iter() {
        let (x, z) = layout::playground_world(lx, lz);
        match kind {
            "slide" => {
                m.beam([x - 0.7, 0.0, z], [x - 0.7, 1.5, z], 0.12, 0.12, [0.85, 0.40, 0.32]);
                m.beam([x - 0.7, 1.5, z], [x + 0.9, 0.15, z], 0.55, 0.1, [0.95, 0.72, 0.30]);
            }
            "seesaw" => {
                m.beam([x - 1.0, 0.5, z], [x + 1.0, 0.5, z], 0.28, 0.1, [0.35, 0.66, 0.86]);
                m.cylinder(x, z, 0.0, 0.5, 0.12, 6, STEEL);
            }
            "merry" => {
                m.cylinder(x, z, 0.0, 0.9, 0.12, 6, STEEL);
                m.cone(x, z, 0.9, 1.7, 0.55, 8, [0.90, 0.52, 0.62]);
            }
            _ => {
                m.beam([x - 0.4, 0.0, z], [x - 0.4, 1.2, z], 0.08, 0.08, STEEL);
                m.beam([x + 0.4, 0.0, z], [x + 0.4, 1.2, z], 0.08, 0.08, STEEL);
                m.beam([x - 0.4, 1.2, z], [x + 0.4, 1.2, z], 0.08, 0.08, STEEL);
            }
        }
    }
    m
}

impl Mesh {
    /// 수평 고리(산책로).
    pub fn ring(&mut self, cx: f32, cz: f32, y: f32, r0: f32, r1: f32, segs: usize, col: Col) {
        let n = segs.max(8);
        for k in 0..n {
            let a0 = k as f32 / n as f32 * TAU;
            let a1 = (k + 1) as f32 / n as f32 * TAU;
            let p0 = [cx + a0.cos() * r0, y, cz + a0.sin() * r0];
            let p1 = [cx + a1.cos() * r0, y, cz + a1.sin() * r0];
            let p2 = [cx + a1.cos() * r1, y, cz + a1.sin() * r1];
            let p3 = [cx + a0.cos() * r1, y, cz + a0.sin() * r1];
            self.quad(p0, p1, p2, p3, col);
        }
    }
}

/// 놀이공원 — 입구 아치·울타리·매표소·롤러코스터·관람차·회전목마.
fn build_amusement(m: &mut Mesh) {
    let (gx, gz) = (layout::AMUSE_GATE_X, layout::AMUSE_GATE_Z);
    // 입구 아치
    for s in [-1.0f32, 1.0] {
        m.cylinder(gx, gz + s * 4.2, 0.0, 5.0, 0.26, 8, [0.86, 0.34, 0.36]);
    }
    m.block(gx, gz, 5.0, 6.2, 0.5, 4.8, [0.96, 0.62, 0.30]);
    m.block(gx, gz, 6.2, 6.9, 0.35, 3.2, [0.98, 0.84, 0.42]);
    // 울타리 기둥
    let n = 30;
    for k in 0..n {
        let a = k as f32 / n as f32 * TAU;
        let x = layout::AMUSE_CX + a.cos() * (layout::AMUSE_R + 1.2);
        let z = layout::AMUSE_CZ + a.sin() * (layout::AMUSE_R + 1.2);
        if (x - gx).abs() < 5.0 {
            continue;
        }
        m.cylinder(x, z, 0.0, 1.0, 0.06, 5, WHITE);
        let a2 = (k + 1) as f32 / n as f32 * TAU;
        let x2 = layout::AMUSE_CX + a2.cos() * (layout::AMUSE_R + 1.2);
        let z2 = layout::AMUSE_CZ + a2.sin() * (layout::AMUSE_R + 1.2);
        if (x2 - gx).abs() < 5.0 {
            continue;
        }
        m.beam([x, 0.85, z], [x2, 0.85, z2], 0.05, 0.05, [0.92, 0.90, 0.86]);
    }
    // 매표소
    let (tx, tz) = layout::AMUSE_TICKET;
    m.block(tx, tz, 0.0, 2.0, 1.2, 0.9, [0.96, 0.86, 0.62]);
    m.block(tx, tz, 2.0, 2.3, 1.35, 1.05, [0.90, 0.36, 0.38]);
    m.block(tx - 0.9, tz, 1.1, 1.6, 0.35, 0.5, [0.98, 0.96, 0.90]);

    // 롤러코스터 — 두 줄 레일 + 침목 + 지지 기둥 + 역
    let segs = 160;
    let mut prev: Option<([f32; 3], [f32; 3])> = None;
    for k in 0..=segs {
        let t = k as f32 / segs as f32;
        let p = coaster_point(t);
        let q = coaster_point(t + 0.002);
        let dir = unit(sub(q, p));
        let mut side = cross(dir, [0.0, 1.0, 0.0]);
        if norm(side) < 1e-3 {
            side = [1.0, 0.0, 0.0];
        }
        let side = unit(side);
        let rail_l = add(p, mul(side, 0.55));
        let rail_r = sub(p, mul(side, 0.55));
        if let Some((pl, pr)) = prev {
            m.beam(pl, rail_l, 0.12, 0.12, [0.88, 0.30, 0.32]);
            m.beam(pr, rail_r, 0.12, 0.12, [0.88, 0.30, 0.32]);
            if k % 3 == 0 {
                m.beam(rail_l, rail_r, 0.10, 0.10, [0.94, 0.86, 0.60]);
            }
            // 지지 기둥 — 바닥까지
            if k % 6 == 0 && p[1] > 1.2 {
                m.beam([p[0], 0.0, p[2]], [p[0], p[1] - 0.1, p[2]], 0.16, 0.16, [0.55, 0.58, 0.64]);
            }
        }
        prev = Some((rail_l, rail_r));
    }
    // 역
    let (sx, sz) = layout::COASTER_STATION;
    m.block(sx, sz, 0.0, 0.5, 3.0, 2.2, [0.78, 0.72, 0.62]);
    for s in [-1.0f32, 1.0] {
        m.cylinder(sx + s * 2.6, sz - 1.6, 0.0, 2.8, 0.12, 6, STEEL);
        m.cylinder(sx + s * 2.6, sz + 1.6, 0.0, 2.8, 0.12, 6, STEEL);
    }
    m.block(sx, sz, 2.8, 3.1, 3.0, 2.4, [0.92, 0.44, 0.36]);

    // 관람차 — A자 다리·축·바퀴살·테두리
    let (fx, fz) = (layout::FERRIS_CX, layout::FERRIS_CZ);
    let hub = layout::FERRIS_HUB;
    for s in [-1.0f32, 1.0] {
        let base_z = fz + s * (layout::FERRIS_R * 0.75);
        m.beam([fx - 1.2, 0.0, base_z], [fx, hub, fz], 0.16, 0.16, [0.86, 0.60, 0.30]);
        m.beam([fx + 1.2, 0.0, base_z], [fx, hub, fz], 0.16, 0.16, [0.86, 0.60, 0.30]);
    }
    m.cylinder(fx, fz, 0.0, 0.4, 1.4, 12, [0.78, 0.70, 0.60]);
    // 축 (원기둥을 눕혀 — 빔으로)
    m.beam([fx - 1.6, hub, fz], [fx + 1.6, hub, fz], 0.3, 0.3, [0.62, 0.64, 0.70]);
    let spokes = 12;
    for k in 0..spokes {
        let a = k as f32 / spokes as f32 * TAU;
        let rim = [fx, hub + a.sin() * layout::FERRIS_R, fz + a.cos() * layout::FERRIS_R];
        m.beam([fx, hub, fz], rim, 0.07, 0.07, [0.84, 0.84, 0.88]);
        if k + 1 < spokes {
            let a2 = (k + 1) as f32 / spokes as f32 * TAU;
            let rim2 = [fx, hub + a2.sin() * layout::FERRIS_R, fz + a2.cos() * layout::FERRIS_R];
            m.beam(rim, rim2, 0.06, 0.06, [0.76, 0.76, 0.82]);
        }
    }

    // 회전목마 — 바닥·천장·중심 기둥
    let (cx, cz) = (layout::CAROUSEL_CX, layout::CAROUSEL_CZ);
    m.cylinder(cx, cz, 0.0, 0.35, layout::CAROUSEL_R, 20, [0.86, 0.78, 0.64]);
    m.cone(cx, cz, 2.9, 3.9, layout::CAROUSEL_R + 0.35, 14, [0.90, 0.42, 0.44]);
    m.cylinder(cx, cz, 0.35, 3.0, 0.22, 8, [0.94, 0.86, 0.52]);
    for k in 0..6 {
        let a = k as f32 / 6.0 * TAU;
        m.cylinder(cx + a.cos() * 3.1, cz + a.sin() * 3.1, 0.35, 3.0, 0.06, 5, [0.94, 0.90, 0.80]);
    }
    m.disc(cx, cz, 3.92, 0.4, 10, [0.98, 0.86, 0.36]);
}

// ---------------------------------------------------------------- 동적 매시(로봇·차·집·놀이기구)

/// 한 프레임의 움직이는 것들 — 로봇·자동차·집·놀이기구·열차.
pub fn dynamic_mesh(w: &World) -> Mesh {
    let mut m = Mesh::new();
    dynamic_mesh_into(w, &mut m);
    m
}

/// 같은 매시 버퍼를 비워 다시 채운다 — 매 프레임 힙을 새로 잡지 않는다(렌더러가 재사용).
pub fn dynamic_mesh_into(w: &World, m: &mut Mesh) {
    m.v.clear();
    m.glow = 0.0;
    let clock = w.clock;

    // ---- 집 — 로봇마다 단계가 다르다
    for i in 0..10 {
        let (hx, hz) = layout::house_center(i);
        let tier = w.pets[i].wallet.house.clamp(1, 10);
        house(&mut *m, hx, hz, layout::home_angle(i), tier);
    }

    // ---- 차고에 세워 둔 차(가진 차 상위 6대)
    let mut cars: Vec<&Pet> = w.pets.iter().filter(|p| p.wallet.car > 0).collect();
    cars.sort_by_key(|p| std::cmp::Reverse(p.wallet.car));
    for (k, p) in cars.iter().take(layout::GARAGE_BAYS).enumerate() {
        let (bx, bz, yaw) = layout::garage_bay(k);
        car(&mut *m, [bx, 0.0, bz], yaw, p.wallet.car, false);
    }

    // ---- 로봇들
    for p in w.pets.iter() {
        let racing_car = w
            .race
            .as_ref()
            .map(|r| r.kind == econ::TrackKind::Car && r.slot_of(p.id).is_some())
            .unwrap_or(false);
        let in_car = p.driving || racing_car;
        let talking = w.talking(p.id);
        if in_car && p.wallet.car > 0 {
            car(&mut *m, [p.pos[0], 0.0, p.pos[2]], p.yaw, p.wallet.car, p.id % 2 == 0);
            robot(&mut *m, [p.pos[0], 0.52, p.pos[2]], p.yaw, p, true, clock, talking);
        } else {
            robot(&mut *m, [p.pos[0], p.pos[1], p.pos[2]], p.yaw, p, false, clock, talking);
        }
    }

    // ---- 놀이기구 움직임
    // 관람차 캐빈
    let (fx, fz) = (layout::FERRIS_CX, layout::FERRIS_CZ);
    for k in 0..layout::FERRIS_CABINS {
        let a = clock * 0.16 + k as f32 / layout::FERRIS_CABINS as f32 * TAU;
        let x = fx;
        let y = layout::FERRIS_HUB + a.sin() * layout::FERRIS_R;
        let z = fz + a.cos() * layout::FERRIS_R;
        let col = if k % 2 == 0 { [0.94, 0.44, 0.42] } else { [0.36, 0.62, 0.90] };
        m.boxat([x, y - 0.45, z], 0.0, 0.55, 0.45, 0.7, col);
        m.beam([x, y, z], [x, y - 0.05, z], 0.06, 0.06, STEEL);
    }
    // 회전목마 목마
    let (cx, cz) = (layout::CAROUSEL_CX, layout::CAROUSEL_CZ);
    for k in 0..6 {
        let a = clock * 0.5 + k as f32 / 6.0 * TAU;
        let x = cx + a.cos() * 3.1;
        let z = cz + a.sin() * 3.1;
        let y = 0.9 + (clock * 2.4 + k as f32).sin().abs() * 0.35;
        m.boxat([x, y, z], a, 0.28, 0.30, 0.62, if k % 2 == 0 { [0.96, 0.94, 0.90] } else { [0.86, 0.66, 0.44] });
        m.cylinder(x, z, 0.35, y + 0.45, 0.04, 5, [1.0, 0.88, 0.40]);
    }
    // 롤러코스터 열차 3량
    for k in 0..3 {
        let (x, y, z) = coaster_train_pos(clock, k);
        let next = coaster_train_pos(clock - 0.01, k);
        let yaw = (next.2 - z).atan2(next.0 - x);
        m.boxat([x, y + 0.25, z], yaw, 0.5, 0.32, 0.8, if k == 0 { [0.92, 0.30, 0.32] } else { [0.96, 0.72, 0.28] });
        m.boxat([x, y + 0.62, z], yaw, 0.42, 0.22, 0.55, [0.30, 0.34, 0.40]);
    }

    // ---- 경기 중 마커(결승기둥)
    if let Some(r) = &w.race {
        let (x, z) = if r.kind == econ::TrackKind::Car {
            layout::car_finish_point()
        } else {
            layout::finish_point()
        };
        let flag = if r.phase == econ::Phase::Run { [0.98, 0.30, 0.30] } else { [0.96, 0.96, 0.96] };
        m.cylinder(x + 2.6, z, 0.0, 3.4, 0.07, 5, WHITE);
        m.boxat([x + 2.85, 3.1, z], 0.0, 0.3, 0.22, 0.02, flag);
    }
}

/// 건물 한 채 — 단계가 높을수록 층이 늘고 지붕·기둥이 생긴다.
pub fn house(m: &mut Mesh, cx: f32, cz: f32, angle: f32, tier: u8) {
    let c = HOUSE_COLORS[(tier.clamp(1, 10) - 1) as usize];
    let hw = layout::HOUSE_HALF_W;
    let hd = layout::HOUSE_HALF_D;
    let yaw = angle;
    if tier == 1 {
        // 텐트 — 삼각 지붕
        m.block_rot(cx, cz, 0.0, 0.85, hw * 0.95, hd * 0.95, yaw, c);
        m.cone(cx, cz, 0.85, 2.1, hw * 1.25, 4, shade(c, 0.9));
        return;
    }
    let floors = match tier {
        2 => 1,
        3 | 4 => 1,
        5 | 6 => 2,
        7 | 8 => 3,
        _ => 4,
    };
    let h = match tier {
        2 => 1.4,
        3 | 4 => 1.7,
        _ => 1.6,
    };
    for f in 0..floors {
        let y0 = 0.15 + f as f32 * h;
        let hx = if f == 0 { hw } else { hw * 0.92 };
        let hz = if f == 0 { hd } else { hd * 0.92 };
        m.block_rot(cx, cz, y0, y0 + h, hx, hz, yaw, if f % 2 == 0 { c } else { shade(c, 0.94) });
        // 창문
        m.block_rot(cx, cz, y0 + h * 0.45, y0 + h * 0.8, hx * 1.02, hz * 0.5, yaw, [0.92, 0.96, 0.98]);
    }
    let top = 0.15 + floors as f32 * h;
    match tier {
        3 | 4 => {
            // 박공지붕
            m.cone(cx, cz, top, top + 1.1, hw * 1.35, 4, shade(c, 0.62));
        }
        5 | 6 => {
            m.block_rot(cx, cz, top, top + 0.25, hw * 1.1, hd * 1.1, yaw, shade(c, 0.58));
            // 테라스 난간
            m.block_rot(cx, cz, top + 0.25, top + 0.45, hw * 0.55, hd * 1.12, yaw, [0.90, 0.88, 0.84]);
        }
        7 | 8 => {
            m.cone(cx, cz, top, top + 1.4, hw * 1.4, 8, shade(c, 0.55));
            // 굴뚝
            m.cylinder(cx + hw * 0.5, cz - hd * 0.4, top + 0.4, top + 1.3, 0.16, 6, [0.72, 0.60, 0.56]);
        }
        _ => {
            // 별장·타워 — 유리 돔과 기둥
            m.cylinder(cx, cz, top, top + 0.9, hw * 0.9, 12, [0.72, 0.84, 0.94]);
            m.cone(cx, cz, top + 0.9, top + 2.2, hw * 1.05, 12, [0.80, 0.88, 1.0]);
        }
    }
    if tier >= 7 {
        for s in [-1.0f32, 1.0] {
            m.cylinder(cx + s * hw * 1.1, cz + hd * 0.8, 0.0, 2.4, 0.12, 6, WHITE);
        }
    }
}

/// 자동차 — 등급이 높을수록 낮고 길고 넓다. 지붕에 번호 띠.
pub fn car(m: &mut Mesh, pos: [f32; 3], yaw: f32, grade: u8, alt: bool) {
    let g = grade.clamp(1, 6) as f32;
    let len = 0.72 + g * 0.075;
    let wide = 0.44 + g * 0.028;
    let base = if alt { shade(CAR_COLORS[grade.min(6) as usize], 0.92) } else { CAR_COLORS[grade.min(6) as usize] };
    let y = pos[1];
    // 차체
    m.boxat([pos[0], y + 0.26, pos[2]], yaw, wide, 0.16, len, base);
    // 지붕(캐빈)
    m.boxat([pos[0] - yaw.sin() * len * 0.18, y + 0.46, pos[2] + yaw.cos() * len * 0.18], yaw, wide * 0.82, 0.14, len * 0.42, [0.30, 0.34, 0.42]);
    // 앞유리
    m.boxat([pos[0] - yaw.sin() * len * 0.62, y + 0.42, pos[2] + yaw.cos() * len * 0.62], yaw, wide * 0.78, 0.10, 0.05, [0.82, 0.90, 0.96]);
    // 바퀴 네 개
    let f = [yaw.sin(), 0.0, -yaw.cos()];
    let r = [yaw.cos(), 0.0, yaw.sin()];
    for sf in [-1.0f32, 1.0] {
        for sr in [-1.0f32, 1.0] {
            let wx = pos[0] + f[0] * sf * len * 0.62 + r[0] * sr * wide * 0.92;
            let wz = pos[2] + f[2] * sf * len * 0.62 + r[2] * sr * wide * 0.92;
            m.boxat([wx, y + 0.16, wz], yaw, 0.10, 0.16, 0.20, [0.16, 0.16, 0.18]);
        }
    }
    // 헤드라이트 — 스스로 빛난다.
    m.with_glow(1.0, |m| {
        m.boxat(
            [pos[0] + f[0] * len * 0.98, y + 0.28, pos[2] + f[2] * len * 0.98],
            yaw,
            wide * 0.7,
            0.05,
            0.03,
            [1.0, 0.96, 0.72],
        )
    });
}

/// 로봇 — 몸·머리·귀·눈·입·가슴 LED·안테나. 차에 타면 다리를 접는다.
///
/// 표정과 LED 색은 지금 감정 상태(`p.state_id`)에서, 안테나 광신호는 대화 여부에서 온다.
pub fn robot(m: &mut Mesh, pos: [f32; 3], yaw: f32, p: &Pet, seated: bool, clock: f32, talking: bool) {
    let body = rgb(p.color[0], p.color[1], p.color[2]);
    let accent = rgb(p.accent[0], p.accent[1], p.accent[2]);
    let st = crate::states::state(p.state_id as usize);
    let face = st.face;
    // 감정 색 — 가슴 LED·안테나·눈동자에 함께 쓴다.
    let emo = rgb(st.color[0], st.color[1], st.color[2]);
    let emo_soft = [
        (emo[0] * 0.35 + 0.65).min(1.0),
        (emo[1] * 0.35 + 0.65).min(1.0),
        (emo[2] * 0.35 + 0.65).min(1.0),
    ];
    // 몸 전체에 아주 약한 발광을 준다 — 그늘에서도 로봇 색이 살아 있게.
    let pen = m.glow;
    m.glow = 0.14;
    let f = [yaw.sin(), 0.0, -yaw.cos()];
    let r = unit([yaw.cos(), 0.0, yaw.sin()]);
    let base_y = pos[1];
    let pulse = (clock * (2.2 + st.motion.bounce * 4.0)).sin() * 0.5 + 0.5;
    let head_y = base_y + 0.62;
    let face_z = 0.215;

    // 다리
    if !seated {
        for s in [-1.0f32, 1.0] {
            let x = pos[0] + r[0] * s * 0.12;
            let z = pos[2] + r[2] * s * 0.12;
            m.boxat([x, base_y + 0.10, z], yaw, 0.075, 0.10, 0.09, shade(body, 0.8));
        }
    }
    // 몸통
    m.boxat([pos[0], base_y + 0.34, pos[2]], yaw, 0.20, 0.20, 0.16, body);
    // 팔
    for s in [-1.0f32, 1.0] {
        m.boxat([pos[0] + r[0] * s * 0.24, base_y + 0.36, pos[2] + r[2] * s * 0.24], yaw, 0.055, 0.13, 0.06, shade(body, 0.9));
    }
    // 가슴 LED 디스플레이 — 어두운 판 위에 감정 빛 점 3×2.
    let led_y = base_y + 0.375;
    m.boxat([pos[0] + f[0] * 0.165, led_y, pos[2] + f[2] * 0.165], yaw, 0.105, 0.082, 0.012, [0.10, 0.11, 0.16]);
    // 강도(살짝·조금·많이·아주)에 따라 켜지는 점이 2 → 6 개로 늘어난다.
    let lit = (2 + st.variant as usize).min(6);
    for row in 0..2 {
        for col in 0..3 {
            let k = row * 3 + col;
            let on = k < lit;
            let c = if on {
                if k + 1 == lit {
                    // 마지막 점은 숨쉬듯 깜빡인다.
                    [emo[0] * (0.6 + 0.4 * pulse), emo[1] * (0.6 + 0.4 * pulse), emo[2] * (0.6 + 0.4 * pulse)]
                } else {
                    emo
                }
            } else {
                [0.22, 0.24, 0.30]
            };
            let ox = (col as f32 - 1.0) * 0.030;
            let oy = (row as f32 - 0.5) * 0.030;
            m.with_glow(if on { 1.0 } else { 0.0 }, |m| {
                m.boxat(
                    [
                        pos[0] + f[0] * 0.178 + r[0] * ox,
                        led_y - oy,
                        pos[2] + f[2] * 0.178 + r[2] * ox,
                    ],
                    yaw,
                    0.011,
                    0.011,
                    0.006,
                    c,
                )
            });
        }
    }
    // 머리
    m.boxat([pos[0], head_y, pos[2]], yaw, 0.24, 0.19, 0.21, accent);
    // ---- 눈 — 모양·크기가 감정을 따른다.
    let mut ew = 0.048 * (0.9 + 0.25 * face.eye_size);
    let mut eh = 0.052 * face.eye_size;
    match face.eye {
        "closed" | "crescent" | "happy_arc" | "wink" => eh = 0.013,
        "half" | "squint" | "dot" | "cross" | "spiral" => eh *= 0.55,
        "wide" | "sparkle" | "star" | "heart" | "tear" => {
            ew *= 1.12;
            eh *= 1.15;
        }
        _ => {}
    }
    let eye_col = if face.eye == "closed" || face.eye == "crescent" || face.eye == "happy_arc" {
        shade(emo_soft, 0.9)
    } else {
        [0.96, 0.99, 1.0]
    };
    for s in [-1.0f32, 1.0] {
        let ox = r[0] * s * 0.098;
        let oz = r[2] * s * 0.098;
        m.with_glow(1.0, |m| {
            m.boxat(
                [pos[0] + f[0] * face_z + ox, head_y + 0.035, pos[2] + f[2] * face_z + oz],
                yaw,
                ew * 0.5,
                eh * 0.5,
                0.008,
                eye_col,
            )
        });
        // 눈동자 — 감정 색으로 작게 빛난다.
        if eh > 0.02 {
            m.with_glow(1.0, |m| {
                m.boxat(
                    [pos[0] + f[0] * (face_z + 0.004) + ox, head_y + 0.035, pos[2] + f[2] * (face_z + 0.004) + oz],
                    yaw,
                    ew * 0.22,
                    eh * 0.26,
                    0.005,
                    emo,
                )
            });
        }
    }
    // ---- 입 — 벌어짐·폭이 감정을 따른다.
    let mw = (0.085 * face.mouth_width).clamp(0.03, 0.13);
    let mh = (0.010 + 0.040 * face.mouth_open).clamp(0.008, 0.05);
    let mouth_col = match face.mouth {
        "smile" | "open_smile" | "grin" | "cat" => [0.28, 0.12, 0.16],
        "frown" | "pout" | "wavy" => [0.22, 0.10, 0.14],
        "tongue" | "munch" => [0.55, 0.20, 0.24],
        _ => [0.20, 0.12, 0.18],
    };
    m.boxat(
        [pos[0] + f[0] * face_z, head_y - 0.075, pos[2] + f[2] * face_z],
        yaw,
        mw * 0.5,
        mh * 0.5,
        0.006,
        mouth_col,
    );
    // 볼 — 부끄러움·사랑은 발그레하게 빛난다.
    if matches!(face.cheek, "blush" | "tear") {
        for s in [-1.0f32, 1.0] {
            m.with_glow(0.85, |m| {
                m.boxat(
                    [
                        pos[0] + f[0] * (face_z - 0.006) + r[0] * s * 0.165,
                        head_y - 0.045,
                        pos[2] + f[2] * (face_z - 0.006) + r[2] * s * 0.165,
                    ],
                    yaw,
                    0.030,
                    0.017,
                    0.005,
                    [1.0, 0.60, 0.70],
                )
            });
        }
    }
    // 귀 — 로봇마다 모양이 다르다(감정이 강하면 더 쫑긋).
    let ear_h = match p.base_ear {
        "perk" => 0.24,
        "droop" => 0.10,
        "flat" => 0.12,
        _ => 0.18,
    } * (0.85 + 0.25 * (face.ear_angle / 60.0));
    for s in [-1.0f32, 1.0] {
        let ox = r[0] * s * 0.14;
        let oz = r[2] * s * 0.14;
        let ey = base_y + 0.80 + ear_h * 0.2;
        m.boxat([pos[0] + ox, ey, pos[2] + oz], yaw, 0.055, ear_h * 0.5, 0.05, shade(accent, 1.05));
        // 귀 끝 광 — 감정 색.
        m.with_glow(0.75, |m| {
            m.boxat(
                [pos[0] + ox, ey + ear_h * 0.45, pos[2] + oz],
                yaw,
                0.034,
                0.022,
                0.030,
                emo_soft,
            )
        });
    }
    // 안테나 — 얇은 기둥과 발광 머리. 대화 중이면 빠르게 깜빡인다.
    let antenna_y = head_y + 0.19;
    m.boxat([pos[0], antenna_y + 0.055, pos[2]], yaw, 0.014, 0.055, 0.014, shade(accent, 0.7));
    let blink = if talking {
        if pulse > 0.45 {
            1.0
        } else {
            0.25
        }
    } else {
        0.55 + 0.4 * pulse
    };
    m.with_glow(blink, |m| {
        m.boxat(
            [pos[0], antenna_y + 0.125, pos[2]],
            yaw,
            0.030,
            0.030,
            0.030,
            if talking { [0.55, 1.0, 0.85] } else { emo },
        )
    });
    // 꼬리
    let tail = match p.base_tail {
        "wag" => 0.28,
        "curl" => 0.20,
        "tuck" => 0.06,
        _ => 0.14,
    };
    m.boxat([pos[0] - f[0] * 0.2, base_y + 0.34, pos[2] - f[2] * 0.2], yaw, 0.05, 0.05, tail, shade(body, 0.85));
    m.glow = pen;
}

// ---------------------------------------------------------------- 카메라 · 투영 · 레이캐스트

/// 4×4 행렬(열 우선 — GL 에 그대로 넘긴다).
pub type Mat4 = [f32; 16];

pub fn identity() -> Mat4 {
    let mut m = [0.0f32; 16];
    m[0] = 1.0;
    m[5] = 1.0;
    m[10] = 1.0;
    m[15] = 1.0;
    m
}

pub fn mul4(a: Mat4, b: Mat4) -> Mat4 {
    let mut o = [0.0f32; 16];
    for c in 0..4 {
        for r in 0..4 {
            let mut s = 0.0;
            for k in 0..4 {
                s += a[k * 4 + r] * b[c * 4 + k];
            }
            o[c * 4 + r] = s;
        }
    }
    o
}

pub fn perspective(fovy: f32, aspect: f32, near: f32, far: f32) -> Mat4 {
    let f = 1.0 / (fovy * 0.5).tan();
    let mut m = [0.0f32; 16];
    m[0] = f / aspect.max(1e-3);
    m[5] = f;
    m[10] = (far + near) / (near - far);
    m[11] = -1.0;
    m[14] = 2.0 * far * near / (near - far);
    m
}

pub fn look_at(eye: [f32; 3], center: [f32; 3], up: [f32; 3]) -> Mat4 {
    let f = unit(sub(center, eye));
    let s = unit(cross(f, up));
    let u = cross(s, f);
    let mut m = identity();
    m[0] = s[0];
    m[4] = s[1];
    m[8] = s[2];
    m[1] = u[0];
    m[5] = u[1];
    m[9] = u[2];
    m[2] = -f[0];
    m[6] = -f[1];
    m[10] = -f[2];
    m[12] = -dot(s, eye);
    m[13] = -dot(u, eye);
    m[14] = dot(f, eye);
    m
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// 세로 화면 — 시야각(도). 카메라·광선·지도 이동 계산이 모두 이 값을 쓴다.
pub const FOV_Y: f32 = 56.0;

/// 카메라 — 마을을 도는 관찰자 시점 또는 로봇 눈높이.
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
    pub target: [f32; 3],
    /// Some(i) 면 로봇 i 의 눈높이에서 1인칭.
    pub eye_pet: Option<usize>,
    pub eye_pitch: f32,
}

impl Default for Camera {
    fn default() -> Self {
        home_camera()
    }
}

/// 기본 마을 전체 시점 — 세로 화면에서도 마을·놀이공원·서킷이 한눈에 들어오게 비스듬히 높이.
pub fn home_camera() -> Camera {
    Camera {
        yaw: 1.40,
        pitch: 0.90,
        dist: 132.0,
        target: [8.0, 0.0, -4.0],
        eye_pet: None,
        eye_pitch: -0.05,
    }
}

/// 지도 이동(두 손가락) 범위 — 대지 위를 벗어나지 않는다.
pub const PAN_X: (f32, f32) = (layout::GROUND_X0 + 6.0, layout::GROUND_X1 - 6.0);
pub const PAN_Z: (f32, f32) = (-layout::GROUND_Z + 4.0, layout::GROUND_Z - 4.0);

impl Camera {
    /// 두 손가락으로 지도 밀기 — 화면에서 끈 만큼 지도가 따라온다.
    pub fn pan(&mut self, dx: f32, dy: f32, height: f32) {
        if self.eye_pet.is_some() || height <= 1.0 {
            return;
        }
        // 화면 1px 이 마을 몇 단위인지 — 확대할수록 조금씩 움직인다.
        let units_per_px = 2.0 * (FOV_Y.to_radians() * 0.5).tan() * self.dist / height;
        // 화면 오른쪽 / 앞쪽(카메라가 보는 수평 방향)
        let right = [self.yaw.cos(), 0.0, -self.yaw.sin()];
        let fwd = [-self.yaw.sin(), 0.0, -self.yaw.cos()];
        let k = units_per_px.max(0.0005);
        self.target[0] = (self.target[0] - right[0] * dx * k + fwd[0] * dy * k)
            .clamp(PAN_X.0, PAN_X.1);
        self.target[2] = (self.target[2] - right[2] * dx * k + fwd[2] * dy * k)
            .clamp(PAN_Z.0, PAN_Z.1);
    }

    /// 줌 한계 — 로봇/자동차 바로 앞(6)에서 마을 전체(260)까지.
    pub const ZOOM_MIN: f32 = 6.0;
    pub const ZOOM_MAX: f32 = 260.0;

    pub fn eye(&self, w: &World) -> [f32; 3] {
        if let Some(i) = self.eye_pet {
            let p = &w.pets[i.min(ACTOR_COUNT - 1)];
            return [p.pos[0], 1.05, p.pos[2]];
        }
        let cp = self.pitch.cos();
        [
            self.target[0] + self.yaw.sin() * cp * self.dist,
            self.target[1] + self.pitch.sin() * self.dist,
            self.target[2] + self.yaw.cos() * cp * self.dist,
        ]
    }

    pub fn center(&self, w: &World) -> [f32; 3] {
        if let Some(i) = self.eye_pet {
            let p = &w.pets[i.min(ACTOR_COUNT - 1)];
            let fx = (p.yaw - PI / 2.0).cos();
            let fz = (p.yaw - PI / 2.0).sin();
            let pitch = self.eye_pitch;
            return [
                p.pos[0] + fx * pitch.cos() * 8.0,
                1.05 + pitch.sin() * 8.0,
                p.pos[2] + fz * pitch.cos() * 8.0,
            ];
        }
        self.target
    }

    pub fn view_proj(&self, w: &World, width: f32, height: f32) -> Mat4 {
        let eye = self.eye(w);
        let view = look_at(eye, self.center(w), [0.0, 1.0, 0.0]);
        let aspect = (width / height.max(1.0)).max(1e-3);
        let proj = perspective(FOV_Y.to_radians(), aspect, 0.35, 600.0);
        mul4(proj, view)
    }

    /// 화면 좌표(px) → 월드 광선(시작점, 방향).
    pub fn ray(&self, w: &World, width: f32, height: f32, sx: f32, sy: f32) -> ([f32; 3], [f32; 3]) {
        let eye = self.eye(w);
        let center = self.center(w);
        let f = unit(sub(center, eye));
        let up0 = [0.0, 1.0, 0.0];
        let s = unit(cross(f, up0));
        let u = cross(s, f);
        let aspect = (width / height.max(1.0)).max(1e-3);
        let ty = (FOV_Y.to_radians() * 0.5).tan();
        let tx = ty * aspect;
        let nx = (sx / width.max(1.0)) * 2.0 - 1.0;
        let ny = 1.0 - (sy / height.max(1.0)) * 2.0;
        let dir = unit(add(f, add(mul(s, nx * tx), mul(u, ny * ty))));
        (eye, dir)
    }

    /// 로봇 고르기 — 화면 좌표에 가장 가까운(광선이 맞는) 로봇.
    pub fn pick(&self, w: &World, width: f32, height: f32, sx: f32, sy: f32) -> Option<usize> {
        let (o, d) = self.ray(w, width, height, sx, sy);
        let mut best: Option<(f32, usize)> = None;
        for p in w.pets.iter() {
            let c = [p.pos[0], 0.55, p.pos[2]];
            let oc = sub(o, c);
            let b = dot(oc, d);
            let cc = dot(oc, oc) - 0.62 * 0.62;
            let disc = b * b - cc;
            if disc < 0.0 {
                continue;
            }
            let t = -b - disc.sqrt();
            if t > 0.0 && best.map(|(bt, _)| t < bt).unwrap_or(true) {
                best = Some((t, p.id));
            }
        }
        best.map(|(_, id)| id)
    }

    /// 월드 좌표 → 화면 px(말풍선·이름표). 화면 밖이면 None.
    pub fn project(&self, w: &World, width: f32, height: f32, p: [f32; 3]) -> Option<(f32, f32)> {
        let vp = self.view_proj(w, width, height);
        let x = vp[0] * p[0] + vp[4] * p[1] + vp[8] * p[2] + vp[12];
        let y = vp[1] * p[0] + vp[5] * p[1] + vp[9] * p[2] + vp[13];
        let ww = vp[3] * p[0] + vp[7] * p[1] + vp[11] * p[2] + vp[15];
        if ww <= 0.01 {
            return None;
        }
        let ndc_x = x / ww;
        let ndc_y = y / ww;
        Some(((ndc_x * 0.5 + 0.5) * width, (0.5 - ndc_y * 0.5) * height))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_has_six_faces_and_valid_normals() {
        let mut m = Mesh::new();
        m.boxat([0.0, 0.0, 0.0], 0.3, 1.0, 1.0, 1.0, [1.0, 0.0, 0.0]);
        assert_eq!(m.len(), 36, "상자 = 삼각형 12개");
        for v in m.v.chunks(FLOATS_PER_VERTEX) {
            let n = [v[3], v[4], v[5]];
            assert!((norm(n) - 1.0).abs() < 1e-3);
        }
    }

    #[test]
    fn the_static_world_is_big_and_on_the_ground() {
        let m = static_mesh();
        assert!(m.len() > 8000, "마을 정적 매시가 너무 작다: {}", m.len());
        // 좌표가 모두 대지 근처에 있다(터무니없는 값이 없다).
        for v in m.v.chunks(FLOATS_PER_VERTEX) {
            assert!(v[0].abs() < 200.0 && v[1].abs() < 60.0 && v[2].abs() < 200.0, "{:?}", &v[..3]);
        }
    }

    #[test]
    fn dynamic_mesh_holds_robots_cars_and_houses() {
        let w = World::new();
        let m = dynamic_mesh(&w);
        assert!(m.len() > 2000, "{}", m.len());
        // 로봇 15마리 몸이 들어 있다.
        assert!(m.len() > 15 * 100);
    }

    #[test]
    fn the_camera_looks_at_the_village_and_projects_it_to_screen() {
        let w = World::new();
        let cam = Camera::default();
        let (sx, sy) = cam.project(&w, 900.0, 400.0, [0.0, 0.0, 0.0]).expect("마을 가운데가 화면에");
        assert!(sx > 0.0 && sx < 900.0 && sy > 0.0 && sy < 400.0, "{sx} {sy}");
        // 광선은 화면 가운데에서 마을 쪽을 향한다.
        let (o, d) = cam.ray(&w, 900.0, 400.0, 450.0, 200.0);
        assert!(o[1] > 20.0, "카메라가 하늘에 있다: {o:?}");
        assert!(d[1] < 0.0, "아래를 본다: {d:?}");
    }

    #[test]
    fn picking_a_robot_hits_the_robot_under_the_finger() {
        let mut w = World::new();
        // 로봇 하나를 화면 가운데에 놓는다.
        w.pets[0].pos = [cam_target().0, 0.0, cam_target().2];
        let cam = Camera::default();
        let (px, py) = cam.project(&w, 900.0, 400.0, [w.pets[0].pos[0], 0.55, w.pets[0].pos[2]]).unwrap();
        assert_eq!(cam.pick(&w, 900.0, 400.0, px, py), Some(0));
        // 빈 하늘을 찍으면 아무도 안 맞는다.
        assert_eq!(cam.pick(&w, 900.0, 400.0, 20.0, 20.0), None);
    }

    fn cam_target() -> (f32, f32, f32) {
        let c = Camera::default();
        (c.target[0], 0.0, c.target[2])
    }

    #[test]
    fn the_coaster_climbs_and_drops() {
        let mut lo = f32::MAX;
        let mut hi = 0.0f32;
        for k in 0..200 {
            let p = coaster_point(k as f32 / 200.0);
            lo = lo.min(p[1]);
            hi = hi.max(p[1]);
            assert!(layout::amuse_inside(p[0], p[2]) || (p[0] - layout::AMUSE_CX).abs() < 22.0);
        }
        assert!(hi - lo > 5.0, "레일 높낮이 {lo}~{hi}");
    }

    #[test]
    fn a_higher_house_tier_builds_a_bigger_house() {
        let mut small = Mesh::new();
        house(&mut small, 0.0, 0.0, 0.0, 1);
        let mut big = Mesh::new();
        house(&mut big, 0.0, 0.0, 0.0, 9);
        assert!(big.len() > small.len(), "{} vs {}", small.len(), big.len());
    }
}
