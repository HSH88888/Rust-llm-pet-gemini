//! 순수 러스트 3D 장면 `v2.3.0` — 마을·두 트랙·차고·수리소·놀이공원·로봇·자동차의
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
use crate::world::{Mode, Pet, World, ACTOR_COUNT};

/// 정점 하나 = 위치(3) + 법선(3) + 색(3) + 발광(1) + 재질(1) = 11 float.
///
/// `발광` 은 0..1 — 1 이면 빛을 받지 않고 스스로 빛난다(로봇 눈·가슴 LED·안테나·가로등).
/// `재질` 은 0..1 — 셰이더가 프레넬 반사·광택의 세기를 정하는 값이다(아래 `MAT_*`).
///
/// v2.3.2 에서 재질 한 칸을 더했다 — 물·금속·유리는 하늘을 비스듬히 비추고(프레넬),
/// 잔디·흙·천은 매트하게 남아야 해서 정점마다 재질을 실어 보낸다.
pub const FLOATS_PER_VERTEX: usize = 11;
/// 정점 하나의 바이트 크기.
pub const STRIDE: i32 = (FLOATS_PER_VERTEX * 4) as i32;

pub type Col = [f32; 3];

// ---------------------------------------------------------------- 재질
//
// 재질 값은 셰이더의 `vMat` 으로 그대로 간다. 0 이면 완전 매트,
// 1 이면 물처럼 하늘을 강하게 비춘다.

/// 매트 — 잔디·흙·벽·천·나무. 반사 거의 없음.
pub const MAT_MATTE: f32 = 0.0;
/// 유리·창 — 비스듬히 보면 하늘이 옅게 비친다.
pub const MAT_GLASS: f32 = 0.45;
/// 금속·도장 — 로봇 몸·자동차. 또렷한 하이라이트와 은은한 반사.
pub const MAT_METAL: f32 = 0.65;
/// 물 — 강·분수. 잔물결과 함께 하늘·태양을 그대로 비춘다.
pub const MAT_WATER: f32 = 1.0;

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
    /// 지금부터 넣는 삼각형의 재질(0..1) — `MAT_*` 상수.
    pub mat: f32,
}

impl Default for Mesh {
    fn default() -> Self {
        Self::new()
    }
}

impl Mesh {
    pub fn new() -> Self {
        Mesh { v: Vec::with_capacity(4096 * FLOATS_PER_VERTEX), glow: 0.0, mat: MAT_MATTE }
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
        let mt = self.mat;
        for p in [a, b, c] {
            self.v.extend_from_slice(&[p[0], p[1], p[2], n[0], n[1], n[2], col[0], col[1], col[2], g, mt]);
        }
    }

    /// 재질을 바꿔 가며 그린다 — 끝나면 원래 값으로 돌려놓는다.
    pub fn with_mat<F: FnOnce(&mut Mesh)>(&mut self, mat: f32, f: F) {
        let was = self.mat;
        self.mat = mat.clamp(0.0, 1.0);
        f(self);
        self.mat = was;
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

    /// 법선을 **직접 지정**하는 삼각형 — 감는 순서와 상관없이 바깥을 향하게.
    pub fn tri_n(&mut self, a: [f32; 3], b: [f32; 3], c: [f32; 3], n: [f32; 3], col: Col) {
        let n = unit(n);
        let g = self.glow;
        let mt = self.mat;
        for p in [a, b, c] {
            self.v.extend_from_slice(&[p[0], p[1], p[2], n[0], n[1], n[2], col[0], col[1], col[2], g, mt]);
        }
    }

    /// 법선을 직접 지정하는 사각형.
    pub fn quad_n(&mut self, a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3], n: [f32; 3], col: Col) {
        self.tri_n(a, b, c, n, col);
        self.tri_n(a, c, d, n, col);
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
        let down = shade(side, 0.60);
        let n_up = up;
        let n_down = mul(up, -1.0);
        self.quad_n(e, h, g, f2, n_up, top); // 위
        self.quad_n(a, b, cc, d, n_down, down); // 아래
        self.quad_n(a, e, f2, b, mul(f, -1.0), side); // 뒤(-f)
        self.quad_n(d, cc, g, h, f, side); // 앞(+f)
        self.quad_n(a, d, h, e, mul(r, -1.0), shade(side, 0.90)); // 왼
        self.quad_n(b, f2, g, cc, r, shade(side, 0.95)); // 오른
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
        let n_up = up;
        let n_down = mul(up, -1.0);
        let n_right = mul(right, -1.0);
        let n_left = right;
        self.quad_n(p0, p1, p2, p3, n_down, side); // 아래
        self.quad_n(q0, q1, q2, q3, n_up, shade(col, 0.98)); // 위
        self.quad_n(p0, q0, q1, p1, n_right, shade(col, 0.72));
        self.quad_n(p3, p2, q2, q3, n_left, shade(col, 0.95));
        // 양 끝 단면
        self.quad_n(p0, q0, q3, p3, mul(u, -1.0), shade(col, 0.80));
        self.quad_n(p1, p2, q2, q1, u, shade(col, 0.90));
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
            let mid = (a0 + a1) * 0.5;
            let nrm = [mid.cos(), 0.0, mid.sin()];
            self.quad_n(p0, p1, p2, p3, nrm, if k % 2 == 0 { col } else { shade(col, 0.93) });
        }
        // 위·아래 뚜껑
        self.disc_n([cx, y1, cz], [0.0, 1.0, 0.0], r, n, shade(col, 1.02));
        self.disc_n([cx, y0, cz], [0.0, -1.0, 0.0], r, n, shade(col, 0.7));
    }

    /// 원뿔(지붕·나무).
    pub fn cone(&mut self, cx: f32, cz: f32, y0: f32, y1: f32, r: f32, segs: usize, col: Col) {
        let n = segs.max(6);
        let apex = [cx, y1, cz];
        let slope = (y1 - y0).abs().max(1e-3);
        for k in 0..n {
            let a0 = k as f32 / n as f32 * TAU;
            let a1 = (k + 1) as f32 / n as f32 * TAU;
            let p0 = [cx + a0.cos() * r, y0, cz + a0.sin() * r];
            let p1 = [cx + a1.cos() * r, y0, cz + a1.sin() * r];
            let mid = (a0 + a1) * 0.5;
            // 원뿔 옆면 법선 — 바깥 + 위로 기운다.
            let nrm = unit([mid.cos() * slope, r, mid.sin() * slope]);
            self.tri_n(p0, p1, apex, nrm, if k % 2 == 0 { col } else { shade(col, 0.92) });
        }
        self.disc_n([cx, y0, cz], [0.0, -1.0, 0.0], r, n, shade(col, 0.70));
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

    /// 저폴리 구 — 가로등 갓·눈알·장식 볼. 위아래 극점과 `rings` 개 띠.
    pub fn sphere(&mut self, c: [f32; 3], rx: f32, ry: f32, rz: f32, seg: usize, rings: usize, col: Col) {
        let s = seg.max(6);
        let rr = rings.max(3);
        let pt = |i: usize, j: usize| -> [f32; 3] {
            let phi = PI * j as f32 / rr as f32;
            let th = TAU * i as f32 / s as f32;
            [
                c[0] + rx * phi.sin() * th.cos(),
                c[1] + ry * phi.cos(),
                c[2] + rz * phi.sin() * th.sin(),
            ]
        };
        let top = [c[0], c[1] + ry, c[2]];
        let bottom = [c[0], c[1] - ry, c[2]];
        for j in 0..rr {
            for i in 0..s {
                let tone = if (i + j) % 2 == 0 { col } else { shade(col, 0.94) };
                if j == 0 {
                    self.tri(top, pt(i + 1, 1), pt(i, 1), tone);
                } else if j == rr - 1 {
                    self.tri(pt(i, j), pt(i + 1, j), bottom, tone);
                } else {
                    self.quad(pt(i, j), pt(i + 1, j), pt(i + 1, j + 1), pt(i, j + 1), tone);
                }
            }
        }
    }

    /// 정이십면체 — 원본 Three.js 나무 수관과 같은 **둥글고 풍성한 다면체**.
    /// `squash` 로 세로를 눌러 수관 모양을 만든다.
    pub fn ico(&mut self, c: [f32; 3], r: f32, squash: f32, spin: f32, col: Col) {
        let t = (1.0 + 5.0f32.sqrt()) * 0.5;
        let base: [[f32; 3]; 12] = [
            [-1.0, t, 0.0], [1.0, t, 0.0], [-1.0, -t, 0.0], [1.0, -t, 0.0],
            [0.0, -1.0, t], [0.0, 1.0, t], [0.0, -1.0, -t], [0.0, 1.0, -t],
            [t, 0.0, -1.0], [t, 0.0, 1.0], [-t, 0.0, -1.0], [-t, 0.0, 1.0],
        ];
        let faces: [[usize; 3]; 20] = [
            [0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11],
            [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8],
            [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9],
            [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1],
        ];
        let (s, cs) = spin.sin_cos();
        let v = |i: usize| -> [f32; 3] {
            let b = unit(base[i]);
            let x = b[0] * cs + b[2] * s;
            let z = -b[0] * s + b[2] * cs;
            [c[0] + x * r, c[1] + b[1] * r * squash, c[2] + z * r]
        };
        for (k, f) in faces.iter().enumerate() {
            // 면마다 밝기를 살짝 달리해 저폴리 면이 또렷하게 읽히게.
            let tone = match k % 3 {
                0 => shade(col, 0.92),
                1 => col,
                _ => shade(col, 1.05),
            };
            self.tri(v(f[0]), v(f[1]), v(f[2]), tone);
        }
    }

    /// 고리(토러스) — 눈 테두리·바퀴 테·난간 장식. `axis` 가 고리가 향하는 방향.
    pub fn torus(&mut self, c: [f32; 3], axis: [f32; 3], big: f32, tube: f32, major: usize, minor: usize, col: Col) {
        let n = unit(axis);
        let mut a = cross(n, [0.0, 1.0, 0.0]);
        if norm(a) < 1e-3 {
            a = cross(n, [1.0, 0.0, 0.0]);
        }
        let a = unit(a);
        let b = unit(cross(n, a));
        let (mm, nn) = (major.max(6), minor.max(4));
        for i in 0..mm {
            let u0 = i as f32 / mm as f32 * TAU;
            let u1 = (i + 1) as f32 / mm as f32 * TAU;
            let d0 = add(mul(a, u0.cos()), mul(b, u0.sin()));
            let d1 = add(mul(a, u1.cos()), mul(b, u1.sin()));
            for j in 0..nn {
                let v0 = j as f32 / nn as f32 * TAU;
                let v1 = (j + 1) as f32 / nn as f32 * TAU;
                let p = |d: [f32; 3], v: f32| -> [f32; 3] {
                    add(add(c, mul(d, big + tube * v.cos())), mul(n, tube * v.sin()))
                };
                self.quad(
                    p(d0, v0),
                    p(d1, v0),
                    p(d1, v1),
                    p(d0, v1),
                    if (i + j) % 2 == 0 { col } else { shade(col, 0.95) },
                );
            }
        }
    }

    /// 원판 — 법선 `n` 을 향하게(문 손잡이·물빛·눈동자 바닥).
    pub fn disc_n(&mut self, c: [f32; 3], n: [f32; 3], r: f32, seg: usize, col: Col) {
        let n = unit(n);
        let mut a = cross(n, [0.0, 1.0, 0.0]);
        if norm(a) < 1e-3 {
            a = cross(n, [1.0, 0.0, 0.0]);
        }
        let a = unit(a);
        let b = unit(cross(n, a));
        let k = seg.max(6);
        for i in 0..k {
            let u0 = i as f32 / k as f32 * TAU;
            let u1 = (i + 1) as f32 / k as f32 * TAU;
            let p0 = add(c, add(mul(a, u0.cos() * r), mul(b, u0.sin() * r)));
            let p1 = add(c, add(mul(a, u1.cos() * r), mul(b, u1.sin() * r)));
            self.tri_n(c, p0, p1, n, col);
        }
    }

    /// 두 점 사이 원뿔대(원기둥·깔때기) — `r0` 은 a 쪽, `r1` 은 b 쪽 반지름.
    pub fn tube(&mut self, a: [f32; 3], b: [f32; 3], r0: f32, r1: f32, seg: usize, col: Col) {
        let d = sub(b, a);
        let len = norm(d);
        if len < 1e-4 {
            return;
        }
        let u = mul(d, 1.0 / len);
        let mut side = cross(u, [0.0, 1.0, 0.0]);
        if norm(side) < 1e-3 {
            side = cross(u, [1.0, 0.0, 0.0]);
        }
        let side = unit(side);
        let up = unit(cross(side, u));
        let k = seg.max(6);
        for i in 0..k {
            let t0 = i as f32 / k as f32 * TAU;
            let t1 = (i + 1) as f32 / k as f32 * TAU;
            let dir = |t: f32| add(mul(side, t.cos()), mul(up, t.sin()));
            let p0 = add(a, mul(dir(t0), r0));
            let p1 = add(a, mul(dir(t1), r0));
            let p2 = add(b, mul(dir(t1), r1));
            let p3 = add(b, mul(dir(t0), r1));
            let mid = (t0 + t1) * 0.5;
            let slope = (r0 - r1) / len;
            let radial = dir(mid);
            let nrm = unit(add(radial, mul(u, -slope)));
            self.quad_n(p0, p1, p2, p3, nrm, if i % 2 == 0 { col } else { shade(col, 0.94) });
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

/// 롤러코스터 레일 위 좌표·열차 위치는 [`crate::layout`] 에 있다 — 생활 틱이 로봇을
/// 같은 자리에 태우려면 한 곳에만 있어야 한다. 여기서는 이름만 그대로 이어 준다.
pub use crate::layout::{coaster_point, coaster_train_pos};

/// 물길 — 시작·끝 사이를 짧은 토막(약 24)으로 나눠 깐다. 평원과 같은 이유(그림자).
fn river_into(m: &mut Mesh, a: [f32; 2], b: [f32; 2], width: f32, col: Col) {
    let dx = b[0] - a[0];
    let dz = b[1] - a[1];
    let len = (dx * dx + dz * dz).sqrt().max(1.0);
    let steps = ((len / 24.0).ceil() as usize).max(2);
    m.with_mat(MAT_WATER, |m| {
        for k in 0..steps {
            let t0 = k as f32 / steps as f32;
            let t1 = (k + 1) as f32 / steps as f32;
            let p0 = [a[0] + dx * t0, a[1] + dz * t0];
            let p1 = [a[0] + dx * t1, a[1] + dz * t1];
            m.beam([p0[0], 0.06, p0[1]], [p1[0], 0.06, p1[1]], width, 0.06, col);
        }
    });
}

// ---------------------------------------------------------------- 정적 매시(마을)

const GRASS: Col = [0.62, 0.83, 0.55];
const GRASS_DARK: Col = [0.51, 0.74, 0.45];
const SAND: Col = [0.91, 0.86, 0.70];
const ASPHALT: Col = [0.47, 0.49, 0.54];
const BRICK: Col = [0.85, 0.50, 0.42];
const WHITE: Col = [0.97, 0.97, 0.95];
const STEEL: Col = [0.70, 0.75, 0.84];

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
    // 땅 둘레 — 예전에는 흙 단면이 그대로 보여 마을 판이 섬처럼 허공에 떠 있었다.
    // 이제는 바로 아래를 **외곽 평원**이 받치므로, 얇은 잔디 띠만 남겨 판 끝을 부드럽게.
    let half_x = (gx1 - gx0) * 0.5;
    let cx = (gx0 + gx1) * 0.5;
    m.block(cx, 0.0, -0.10, -0.02, half_x, gz, [0.56, 0.74, 0.46]);

    // ---- 외곽 평원 — 마을 판 바깥으로 끝없이 이어지는 연두빛 대지.
    m.disc(0.0, 0.0, -0.06, 470.0, 96, [0.68, 0.87, 0.56]);

    // ---- 강 — 대지 서쪽과 동쪽으로 길게 흐르는 물길. (먼 안개에 옅게 섞인다)
    let water: Col = [0.55, 0.79, 0.94];
    let water_far: Col = [0.66, 0.85, 0.96];
    river_into(&mut m, [-250.0, 150.0], [-72.0, -190.0], 22.0, water);
    river_into(&mut m, [96.0, -215.0], [268.0, 120.0], 17.0, water);
    river_into(&mut m, [-330.0, -215.0], [330.0, -262.0], 26.0, water_far);

    // ---- 지평선의 먼 산 — 두 줄로 겹쳐 놓은 낮은 푸른 봉우리(앞줄은 조금 진하게).
    for (row, count, base_r, h0, h_step, rad0) in [
        (0usize, 30usize, 250.0f32, 11.0f32, 3.2f32, 30.0f32),
        (1, 34, 320.0, 22.0, 5.5, 40.0),
    ] {
        for k in 0..count {
            let a = k as f32 / count as f32 * TAU + 0.11 + row as f32 * 0.05;
            let r = base_r + (k % 3) as f32 * 30.0;
            let h = h0 + ((k * 7) % 5) as f32 * h_step;
            let rad = rad0 + ((k * 5) % 4) as f32 * 10.0;
            let t = ((k % 4) as f32) / 3.0 - row as f32 * 0.25;
            let col = [
                (0.56 + 0.24 * t).clamp(0.0, 1.0),
                (0.70 + 0.19 * t).clamp(0.0, 1.0),
                (0.86 + 0.10 * t).clamp(0.0, 1.0),
            ];
            m.cone(a.sin() * r, a.cos() * r, -3.0, h, rad, 7, col);
        }
    }
    // 마을 판·공원·산책로·놀이터 — 따뜻한 모래빛 광장과 밝은 잔디
    m.disc(0.0, 0.0, 0.02, layout::VILLAGE_RADIUS, 48, GRASS_DARK);
    m.disc(0.0, 0.0, 0.03, layout::PARK_RADIUS + 0.6, 40, [0.55, 0.78, 0.47]);
    // 공원 안 모래 길 — 분수대를 도는 고리 하나
    m.ring(0.0, 0.0, 0.045, 2.55, 3.25, 40, [0.94, 0.89, 0.73]);
    // 분수대 둘레의 모래 마당
    m.disc(0.0, 0.0, 0.04, 2.45, 32, [0.96, 0.92, 0.78]);
    // 산책로(따뜻한 모래) — 두 줄 테두리로 또렷하게
    m.ring(0.0, 0.0, 0.04, layout::WALKWAY_RADIUS - 0.55, layout::WALKWAY_RADIUS + 0.55, 56, [0.94, 0.89, 0.73]);
    m.ring(0.0, 0.0, 0.047, layout::WALKWAY_RADIUS + 0.55, layout::WALKWAY_RADIUS + 0.66, 56, [0.88, 0.85, 0.75]);
    m.ring(0.0, 0.0, 0.047, layout::WALKWAY_RADIUS - 0.66, layout::WALKWAY_RADIUS - 0.55, 56, [0.88, 0.85, 0.75]);
    // 마을 안으로 들어오는 길 — 동·서 길목
    for gate in [layout::EAST_GATE, layout::WEST_GATE] {
        let gx = gate.sin() * (layout::VILLAGE_RADIUS + 0.4);
        let gz = gate.cos() * (layout::VILLAGE_RADIUS + 0.4);
        let wx = gate.sin() * (layout::WALKWAY_RADIUS + 1.0);
        let wz = gate.cos() * (layout::WALKWAY_RADIUS + 1.0);
        m.beam([gx, 0.045, gz], [wx, 0.045, wz], 1.5, 0.012, [0.94, 0.89, 0.73]);
        m.beam([gx, 0.05, gz], [wx, 0.05, wz], 1.7, 0.006, [0.88, 0.85, 0.75]);
    }
    let (pgx, pgz) = layout::playground_center();
    m.disc(pgx, pgz, 0.04, layout::SANDBOX_RADIUS, 24, SAND);
    m.ring(pgx, pgz, 0.05, layout::SANDBOX_RADIUS, layout::SANDBOX_RADIUS + 0.16, 24, [0.80, 0.66, 0.48]);
    // 상가 거리 포장
    m.block(
        (layout::STREET_X0 + layout::STREET_X1) * 0.5,
        0.0,
        0.01,
        0.05,
        (layout::STREET_X1 - layout::STREET_X0) * 0.5,
        layout::STREET_Z,
        [0.80, 0.77, 0.70],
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

    // ---- 상가 6곳 — 어닝·간판·진열창·문·화분까지
    for sp in layout::SHOPS.iter() {
        let (sx, sz) = layout::shop_center(sp.id);
        let c = rgb(sp.color[0], sp.color[1], sp.color[2]);
        shop(&mut m, sx, sz, c);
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
    m.block(f, fz2, 3.55, 3.66, layout::FACTORY_HALF_W + 0.12, layout::FACTORY_HALF_D + 0.12, [0.66, 0.72, 0.86]);
    // 굴뚝 — 테두리 두 줄과 뚜껑
    m.cylinder(f + 4.6, fz2 - 4.0, 3.5, 5.4, 0.45, 10, [0.70, 0.70, 0.72]);
    m.cylinder(f + 4.6, fz2 - 4.0, 4.9, 5.02, 0.49, 10, [0.60, 0.60, 0.64]);
    m.cylinder(f + 4.6, fz2 - 4.0, 5.38, 5.52, 0.52, 10, [0.58, 0.58, 0.62]);
    // 앞면 창문 네 개 — 불 켜진 작업장
    for ox in [-3.4f32, -1.0, 1.0, 3.4] {
        lit_window(
            &mut m,
            [f + ox, 1.95, fz2 + layout::FACTORY_HALF_D + 0.19],
            0.0,
            0.85,
            0.42,
            [0.86, 0.93, 1.0],
        );
    }
    // 정문 위 간판
    m.block(f, fz2 + layout::FACTORY_HALF_D + 0.05, 2.55, 3.05, 2.0, 0.10, [0.92, 0.96, 1.0]);
    m.block(f, fz2 + layout::FACTORY_HALF_D + 0.09, 2.68, 2.92, 1.55, 0.06, [0.34, 0.44, 0.66]);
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
    m.block(b.0, b.1, 2.95, 3.10, layout::BANK_HALF_W + 0.10, layout::BANK_HALF_D + 0.10, [0.78, 0.85, 0.92]);
    // 박공 페디먼트(上面) — 북쪽 정면 위
    m.tri(
        [b.0 - layout::BANK_HALF_W - 0.22, 3.10, b.1 - layout::BANK_HALF_D - 0.22],
        [b.0 + layout::BANK_HALF_W + 0.22, 3.10, b.1 - layout::BANK_HALF_D - 0.22],
        [b.0, 4.05, b.1 - layout::BANK_HALF_D - 0.22],
        [0.90, 0.94, 0.98],
    );
    m.tri(
        [b.0 - layout::BANK_HALF_W - 0.22, 3.10, b.1 + layout::BANK_HALF_D + 0.22],
        [b.0, 4.05, b.1 + layout::BANK_HALF_D + 0.22],
        [b.0 + layout::BANK_HALF_W + 0.22, 3.10, b.1 + layout::BANK_HALF_D + 0.22],
        [0.84, 0.90, 0.96],
    );
    // 지붕 두 판
    m.quad(
        [b.0 - layout::BANK_HALF_W - 0.30, 3.05, b.1 - layout::BANK_HALF_D - 0.34],
        [b.0 - layout::BANK_HALF_W - 0.30, 3.05, b.1 + layout::BANK_HALF_D + 0.34],
        [b.0, 4.10, b.1 + layout::BANK_HALF_D + 0.30],
        [b.0, 4.10, b.1 - layout::BANK_HALF_D - 0.30],
        [0.62, 0.72, 0.82],
    );
    m.quad(
        [b.0 + layout::BANK_HALF_W + 0.30, 3.05, b.1 - layout::BANK_HALF_D - 0.34],
        [b.0, 4.10, b.1 - layout::BANK_HALF_D - 0.30],
        [b.0, 4.10, b.1 + layout::BANK_HALF_D + 0.30],
        [b.0 + layout::BANK_HALF_W + 0.30, 3.05, b.1 + layout::BANK_HALF_D + 0.34],
        [0.58, 0.68, 0.78],
    );
    // 기둥 네 개 — 기단·머리장식 추가
    for sx in [-1.0f32, 1.0] {
        for sz in [-1.0f32, 1.0] {
            let px = b.0 + sx * (layout::BANK_HALF_W - 0.4);
            let pz = b.1 + sz * (layout::BANK_HALF_D - 0.4);
            m.cylinder(px, pz, 0.0, 0.18, 0.22, 10, [0.90, 0.90, 0.86]);
            m.cylinder(px, pz, 0.18, 2.6, 0.16, 10, WHITE);
            m.cylinder(px, pz, 2.45, 2.58, 0.21, 10, [0.94, 0.94, 0.90]);
        }
    }
    // 계단 세 단(북쪽 정면)
    for k in 0..3 {
        let y0 = k as f32 * 0.09;
        m.block(b.0, b.1 - layout::BANK_HALF_D - 0.85 + k as f32 * 0.28, 0.0, y0 + 0.09, 1.9 - k as f32 * 0.22, 0.18, [0.88, 0.88, 0.84]);
    }
    // 간판과 불 켜진 창
    m.block(b.0, b.1 - layout::BANK_HALF_D - 0.07, 2.05, 2.48, 1.6, 0.06, [0.96, 0.98, 1.0]);
    m.block(b.0, b.1 - layout::BANK_HALF_D - 0.11, 2.16, 2.36, 1.25, 0.05, [0.30, 0.50, 0.70]);
    for s in [-1.0f32, 1.0] {
        lit_window(&mut m, [b.0 + s * 2.55, 1.45, b.1 - layout::BANK_HALF_D - 0.10], 0.0, 0.55, 0.48, [1.0, 0.95, 0.80]);
    }

    // ---- 남쪽 주거 단지 — 작은 집도 문·창·박공지붕까지
    for i in 0..layout::DISTRICT_COUNT {
        let (dx, dz) = layout::district_center(i);
        let c = [[0.72, 0.62, 0.52], [0.66, 0.72, 0.62], [0.70, 0.68, 0.78], [0.78, 0.72, 0.60], [0.74, 0.66, 0.70]][i % 5];
        cottage(&mut m, dx, dz, c);
    }

    // ---- 차고·수리소 — 셔터·간판·타이어·공구까지(클로드판 건물 수준)
    garage(&mut m);
    repair_shop(&mut m);

    // ---- 놀이공원
    build_amusement(&mut m);

    // ---- 나무·가로등·벤치·분수·놀이터 (원본 Three.js 판 디테일)
    for &(x, z, sz) in s.trees.iter() {
        tree(&mut m, x, z, sz);
    }
    for &(x, z) in s.lamps.iter() {
        let r = (x * x + z * z).sqrt();
        lamp(&mut m, x, z, if r > layout::VILLAGE_RADIUS { 2.25 } else { 1.9 });
    }
    for &(x, z, yaw) in s.benches.iter() {
        bench(&mut m, x, z, yaw);
    }
    // ---- 공원 꽃밭·잔디 포기·자갈 — 원본처럼 발치를 채운다
    garden_scatter(&mut m);
    // ---- 분수대 — 테두리·물·물기둥·물방울
    fountain(&mut m, 0.0, 0.0, layout::FOUNTAIN_RADIUS);

    // ---- 놀이터 기구
    for &(lx, lz, _r, kind) in layout::PLAY_GEAR.iter() {
        let (x, z) = layout::playground_world(lx, lz);
        match kind {
            "slide" => {
                m.beam([x - 0.7, 0.0, z], [x - 0.7, 1.5, z], 0.12, 0.12, [0.85, 0.40, 0.32]);
                m.beam([x - 0.7, 1.5, z], [x + 0.9, 0.15, z], 0.55, 0.1, [0.95, 0.72, 0.30]);
                m.beam([x - 0.7, 1.5, z], [x - 0.7, 1.9, z], 0.06, 0.06, [0.55, 0.58, 0.64]);
                m.boxat([x + 0.9, 0.2, z], 0.0, 0.4, 0.06, 0.4, [0.88, 0.52, 0.42]);
            }
            "seesaw" => {
                m.beam([x - 1.0, 0.5, z], [x + 1.0, 0.5, z], 0.28, 0.1, [0.35, 0.66, 0.86]);
                m.cylinder(x, z, 0.0, 0.5, 0.12, 6, STEEL);
                m.torus([x, 0.5, z], [0.0, 0.0, 1.0], 0.10, 0.03, 8, 4, shade(STEEL, 0.8));
            }
            "merry" => {
                m.cylinder(x, z, 0.0, 0.9, 0.12, 6, STEEL);
                m.cone(x, z, 0.9, 1.7, 0.55, 8, [0.90, 0.52, 0.62]);
                m.disc(x, z, 1.71, 0.1, 8, [1.0, 0.88, 0.46]);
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

// ---------------------------------------------------------------- 마을 소품(원본 디테일)

/// 앞쪽·옆쪽 단위 벡터 — `boxat` 의 규약과 같다(f = 앞, r = 오른쪽).
fn basis(yaw: f32) -> ([f32; 3], [f32; 3]) {
    ([yaw.sin(), 0.0, -yaw.cos()], [yaw.cos(), 0.0, yaw.sin()])
}

/// 나무 — **둥글고 풍성한 다면체 수관 3~4덩이** + 갈색 줄기(원본 makeTree 와 같은 구성).
pub fn tree(m: &mut Mesh, x: f32, z: f32, s: f32) {
    let s = s * 2.10;
    let h = 0.68 * s;
    // 줄기 — 아래가 조금 굵고 살짝 기울다
    m.tube([x, 0.0, z], [x + 0.03 * s, h, z], 0.105 * s, 0.075 * s, 7, [0.60, 0.41, 0.27]);
    m.tube([x, 0.0, z], [x, 0.10 * s, z], 0.14 * s, 0.11 * s, 8, [0.54, 0.37, 0.24]);
    // 수관 — 큰 덩이 하나 + 옆/뒤 작은 덩이 둘
    m.ico([x, h + 0.30 * s, z], 0.54 * s, 0.92, 0.4, [0.36, 0.62, 0.34]);
    m.ico([x + 0.27 * s, h + 0.12 * s, z + 0.12 * s], 0.40 * s, 0.95, 1.9, [0.30, 0.55, 0.30]);
    m.ico([x - 0.25 * s, h + 0.14 * s, z - 0.16 * s], 0.37 * s, 0.95, 3.3, [0.34, 0.59, 0.32]);
    if s > 1.2 {
        m.ico([x + 0.05 * s, h + 0.62 * s, z - 0.02 * s], 0.26 * s, 0.9, 5.0, [0.39, 0.66, 0.36]);
    }
}

/// 가로등 — 기둥·받침·따뜻한 전구·갓(원본 makeLamp).
pub fn lamp(m: &mut Mesh, x: f32, z: f32, h: f32) {
    let bronze = [0.42, 0.35, 0.29];
    m.tube([x, 0.0, z], [x, h, z], 0.06, 0.045, 7, bronze);
    m.tube([x, 0.0, z], [x, 0.07, z], 0.135, 0.105, 9, bronze);
    // 전구 — 스스로 빛난다
    m.with_glow(0.85, |m| {
        m.sphere([x, h + 0.10, z], 0.15, 0.15, 0.15, 8, 5, [1.0, 0.93, 0.72]);
    });
    // 갓
    m.tube([x, h + 0.21, z], [x, h + 0.28, z], 0.15, 0.02, 9, bronze);
    m.tube([x, h + 0.19, z], [x, h + 0.21, z], 0.17, 0.15, 9, shade(bronze, 1.1));
}

/// 벤치 — 나무 좌판·등받이 + 철제 다리·팔걸이(원본 makeBench).
pub fn bench(m: &mut Mesh, x: f32, z: f32, yaw: f32) {
    let wood = [0.72, 0.50, 0.30];
    let wood2 = [0.63, 0.43, 0.26];
    let frame = [0.30, 0.28, 0.26];
    let (f, r) = basis(yaw);
    m.boxat([x, 0.40, z], yaw, 0.50, 0.035, 0.20, wood);
    // 좌판 널 세 줄
    for k in -1..=1 {
        let o = k as f32 * 0.30;
        m.boxat([x + f[0] * o, 0.405, z + f[2] * o], yaw, 0.50, 0.02, 0.085, if k == 0 { wood } else { shade(wood, 0.95) });
    }
    // 등받이(살짝 젖혀)
    m.boxat([x - f[0] * 0.19, 0.57, z - f[2] * 0.19], yaw, 0.49, 0.14, 0.026, wood2);
    // 다리·팔걸이
    for s in [-1.0f32, 1.0] {
        let ox = x + r[0] * s * 0.40;
        let oz = z + r[2] * s * 0.40;
        m.boxat([ox, 0.20, oz], yaw, 0.03, 0.20, 0.16, frame);
        m.boxat([ox, 0.31, oz], yaw, 0.035, 0.02, 0.17, shade(frame, 1.25));
        m.boxat([ox - f[0] * 0.18, 0.45, oz - f[2] * 0.18], yaw, 0.025, 0.10, 0.025, frame);
    }
}

/// 분수대 — 테두리·물·가운데 기둥·물기둥·물방울.
pub fn fountain(m: &mut Mesh, cx: f32, cz: f32, r: f32) {
    let stone = [0.85, 0.83, 0.79];
    // 바깥 테두리(두 단)
    m.cylinder(cx, cz, 0.0, 0.30, r, 24, stone);
    m.cylinder(cx, cz, 0.30, 0.42, r, 24, shade(stone, 1.04));
    m.ring(cx, cz, 0.42, r - 0.30, r, 24, shade(stone, 0.93));
    // 물 — 옅은 하늘색, 살짝 빛난다(재질 = 물: 하늘·태양을 비춘다)
    m.with_mat(MAT_WATER, |m| {
        m.with_glow(0.12, |m| {
            m.disc(cx, cz, 0.36, r - 0.26, 24, [0.42, 0.68, 0.90]);
            m.ring(cx, cz, 0.365, r - 0.52, r - 0.26, 24, [0.62, 0.82, 0.97]);
        });
    });
    // 가운데 기둥과 윗 그릇
    m.tube([cx, 0.36, cz], [cx, 1.05, cz], 0.22, 0.15, 10, shade(stone, 0.98));
    m.cylinder(cx, cz, 1.02, 1.10, 0.44, 16, stone);
    m.with_mat(MAT_WATER, |m| m.with_glow(0.12, |m| m.disc(cx, cz, 1.06, 0.38, 16, [0.55, 0.78, 0.95])));
    m.disc_n([cx, 1.10, cz], [0.0, 1.0, 0.0], 0.42, 16, shade(stone, 1.06));
    // 물기둥 — 위로 솟는 가는 기둥 몇 줄기
    m.with_mat(MAT_WATER, |m| {
        m.with_glow(0.3, |m| {
        m.tube([cx, 1.10, cz], [cx, 2.05, cz], 0.055, 0.02, 7, [0.80, 0.92, 1.0]);
        for k in 0..5 {
            let a = k as f32 / 5.0 * TAU + 0.4;
            let (sx, sz) = (a.cos(), a.sin());
            m.tube(
                [cx + sx * 0.05, 1.18, cz + sz * 0.05],
                [cx + sx * 0.42, 1.55, cz + sz * 0.42],
                0.028,
                0.012,
                5,
                [0.86, 0.95, 1.0],
            );
        }
        // 떨어지는 물방울
        for k in 0..10 {
            let a = k as f32 * 0.63;
            let rr = 0.30 + 0.10 * ((k % 3) as f32);
            m.sphere(
                [cx + a.cos() * rr, 0.55 + 0.12 * ((k % 4) as f32), cz + a.sin() * rr],
                0.045,
                0.07,
                0.045,
                5,
                3,
                [0.88, 0.96, 1.0],
            );
        }
        });
    });
}

/// 공원·마을 발치의 꽃·잔디 포기·자갈 — 원본처럼 화면을 풍성하게.
fn garden_scatter(m: &mut Mesh) {
    let mut seed: u32 = 0x51F7_1A03;
    let mut rnd = move || -> f32 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((seed >> 8) & 0xFFFF) as f32 / 65535.0
    };
    let flowers = [[1.0, 0.62, 0.71], [1.0, 0.82, 0.40], [1.0, 0.97, 0.94], [0.78, 0.61, 0.94], [1.0, 0.56, 0.42]];
    // 공원 꽃밭
    for i in 0..26 {
        let a = rnd() * TAU;
        let r = layout::PARK_RADIUS - 0.5 - rnd() * 1.2;
        if r < 1.6 {
            continue;
        }
        let cx = a.cos() * r;
        let cz = a.sin() * r;
        for k in 0..3 {
            let oa = rnd() * TAU * 0.15;
            let c = flowers[(i + k) % flowers.len()];
            m.sphere(
                [cx + (rnd() - 0.5) * 0.24 + oa.cos() * 0.06, 0.07 + rnd() * 0.03, cz + (rnd() - 0.5) * 0.24],
                0.036,
                0.030,
                0.036,
                5,
                3,
                c,
            );
        }
    }
    // 산책로 밖 잔디 포기·자갈
    for _ in 0..140 {
        let a = rnd() * TAU;
        let r = layout::WALKWAY_RADIUS + 1.2 + rnd() * (layout::HOUSE_RADIUS - layout::WALKWAY_RADIUS - 3.4);
        let x = a.cos() * r;
        let z = a.sin() * r;
        if rnd() < 0.55 {
            m.cone(x, z, 0.0, 0.08, 0.045, 4, [0.55, 0.70, 0.36]);
        } else {
            m.sphere([x, 0.02, z], 0.055, 0.03, 0.055, 5, 3, [0.80, 0.72, 0.58]);
        }
    }
    // 광장 가장자리 조약돌
    for _ in 0..70 {
        let a = rnd() * TAU;
        let r = layout::WALKWAY_RADIUS + 0.6 + rnd() * 0.7;
        m.sphere(
            [a.cos() * r, 0.02, a.sin() * r],
            0.05,
            0.028,
            0.05,
            5,
            3,
            [0.86, 0.83, 0.76],
        );
    }
}

/// 박공지붕 — 두 장의 경사판 + 삼각 박공벽 + 용마루. `yaw` 회전, 용마루는 옆 방향.
pub fn gable_roof(m: &mut Mesh, cx: f32, cz: f32, yaw: f32, hx: f32, hz: f32, y0: f32, h: f32, roof: Col, wall_col: Col) {
    let (f, r) = basis(yaw);
    let p = |sx: f32, sy: f32, sz: f32| -> [f32; 3] {
        [
            cx + r[0] * sx * hx + f[0] * sz * hz,
            y0 + sy * h,
            cz + r[2] * sx * hx + f[2] * sz * hz,
        ]
    };
    let eave = 0.10;
    let (ax, az) = (1.0 + eave / hx.max(0.2), 1.0 + eave / hz.max(0.2));
    // 앞뒤 경사판 — 법선이 위를 향하도록 감는다.
    for s in [-1.0f32, 1.0] {
        let (a, b) = (p(-ax, 0.0, s * az), p(ax, 0.0, s * az));
        let (c, d) = (p(ax, 1.0, 0.0), p(-ax, 1.0, 0.0));
        let tone = if s < 0.0 { roof } else { shade(roof, 0.94) };
        if s < 0.0 {
            m.quad(a, b, c, d, tone);
        } else {
            m.quad(a, d, c, b, tone);
        }
        // 처마 끝 단면(아래를 향하는 얇은 띠)
        let (e, f2) = (p(-ax, -0.09, s * az), p(ax, -0.09, s * az));
        let (g, h) = (p(ax, 0.01, s * az), p(-ax, 0.01, s * az));
        if s < 0.0 {
            m.quad(e, h, g, f2, shade(roof, 0.66));
        } else {
            m.quad(e, f2, g, h, shade(roof, 0.66));
        }
    }
    // 삼각 박공벽(양 끝)
    for s in [-1.0f32, 1.0] {
        if s < 0.0 {
            m.tri(p(s, 0.0, -1.0), p(s, 0.0, 1.0), p(s, 1.0, 0.0), shade(wall_col, 0.99));
        } else {
            m.tri(p(s, 0.0, 1.0), p(s, 0.0, -1.0), p(s, 1.0, 0.0), shade(wall_col, 0.95));
        }
    }
    // 용마루
    m.boxat([cx, y0 + h, cz], yaw + PI * 0.5, 0.05, 0.05, hx * ax * 0.98, shade(roof, 0.78));
}

/// 밝은 창문 — 흰 창틀 + 따뜻한 노란 불빛(원본 집의 창).
pub fn lit_window(m: &mut Mesh, c: [f32; 3], yaw: f32, hw: f32, hh: f32, tint: Col) {
    let frame = [0.98, 0.96, 0.90];
    m.boxat([c[0], c[1], c[2]], yaw, hw + 0.055, hh + 0.055, 0.035, frame);
    m.with_mat(MAT_GLASS, |m| {
        m.with_glow(0.45, |m| {
            m.boxat(c, yaw, hw, hh, 0.045, tint);
        });
    });
    // 창살(세로·가로 한 줄씩)
    m.boxat(c, yaw, 0.012, hh + 0.02, 0.055, frame);
    m.boxat(c, yaw, hw + 0.02, 0.012, 0.055, frame);
}

/// 어닝(차양) — 줄무늬 천막. `c` 는 벽에 붙는 위쪽 모서리 중심.
pub fn awning(m: &mut Mesh, c: [f32; 3], yaw: f32, hw: f32, depth: f32, col: Col) {
    let (f, r) = basis(yaw);
    let n = 6usize;
    for i in 0..n {
        let x0 = -1.0 + 2.0 * i as f32 / n as f32;
        let x1 = -1.0 + 2.0 * (i + 1) as f32 / n as f32;
        let tone = if i % 2 == 0 { col } else { [0.99, 0.98, 0.94] };
        let a = [c[0] + r[0] * x0 * hw, c[1], c[2] + r[2] * x0 * hw];
        let b = [c[0] + r[0] * x1 * hw, c[1], c[2] + r[2] * x1 * hw];
        let a2 = [a[0] + f[0] * depth, c[1] - depth * 0.42, a[2] + f[2] * depth];
        let b2 = [b[0] + f[0] * depth, c[1] - depth * 0.42, b[2] + f[2] * depth];
        m.quad(a, b, b2, a2, tone);
        // 물결 처마
        m.quad(a2, b2, [b2[0], b2[1] - 0.07, b2[2]], [a2[0], a2[1] - 0.07, a2[2]], shade(tone, 0.9));
    }
}

/// 작은 나무 화분 — 상가·차고 앞 장식.
pub fn planter(m: &mut Mesh, x: f32, z: f32) {
    m.tube([x, 0.0, z], [x, 0.28, z], 0.16, 0.20, 7, [0.78, 0.68, 0.56]);
    m.ico([x, 0.56, z], 0.24, 0.9, 0.7, [0.34, 0.60, 0.34]);
}

/// 차고 — 앞이 열린 건물: 셔터·간판·바닥선·공구장·벽등·타이어.
pub fn garage(m: &mut Mesh) {
    let (cx, cz) = (layout::GARAGE_CX, layout::GARAGE_CZ);
    let hw = layout::GARAGE_HALF_W; // z 방향 반폭
    let hd = layout::GARAGE_HALF_D; // x 방향 반깊이
    let wall = [0.74, 0.64, 0.53];
    let trim = [0.56, 0.46, 0.38];
    let roof = [0.44, 0.47, 0.53];
    // 기단·마당
    m.block(cx - hd * 0.4, cz, 0.0, 0.10, hd + 1.0, hw + 0.7, [0.72, 0.70, 0.66]);
    // 벽 — 뒤·옆
    m.block(cx + hd, cz, 0.10, 3.2, 0.16, hw, wall);
    m.block(cx, cz - hw, 0.10, 3.2, hd, 0.16, shade(wall, 0.97));
    m.block(cx, cz + hw, 0.10, 3.2, hd, 0.16, shade(wall, 0.97));
    // 앞벽 — 문을 가운데 비우고 양쪽 기둥만
    for s in [-1.0f32, 1.0] {
        let seg = hw - 2.3;
        m.block(cx - hd, cz + s * (2.3 + seg * 0.5), 0.10, 3.2, 0.16, seg * 0.5, wall);
        // 기둥 보강
        m.block(cx - hd - 0.06, cz + s * 2.35, 0.10, 3.2, 0.10, 0.16, trim);
    }
    // 지붕 — 두 단 + 처마 테두리 + 용마루 장식
    m.block(cx, cz, 3.2, 3.46, hd + 0.45, hw + 0.45, roof);
    m.block(cx, cz, 3.46, 3.58, hd + 0.25, hw + 0.25, shade(roof, 1.12));
    m.block(cx - hd - 0.42, cz, 3.10, 3.24, 0.10, hw + 0.45, shade(roof, 0.86));
    // 앞 간판 — 노란 판 + 흰 테두리
    m.block(cx - hd - 0.30, cz, 2.55, 3.05, 0.10, 1.55, [0.98, 0.82, 0.30]);
    m.block(cx - hd - 0.34, cz, 2.55, 3.05, 0.06, 1.70, [0.99, 0.96, 0.88]);
    m.block(cx - hd - 0.30, cz, 2.75, 2.85, 0.11, 1.25, [0.42, 0.34, 0.22]);
    // 셔터 — 천장에 말아 올린 상태(가로줄 여러 개)
    for k in 0..layout::GARAGE_BAYS {
        let (bx, bz, _) = layout::garage_bay(k);
        let sx = cx - hd + 0.16;
        m.block(sx, bz, 2.62, 2.98, 0.10, 0.92, [0.62, 0.64, 0.68]);
        for j in 0..5 {
            let y = 2.64 + j as f32 * 0.07;
            m.block(sx - 0.02, bz, y, y + 0.03, 0.10, 0.94, [0.50, 0.52, 0.56]);
        }
        // 바닥 주차선 두 줄
        m.block(bx, bz - 0.5, 0.005, 0.03, 1.05, 0.05, WHITE);
        m.block(bx, bz + 0.5, 0.005, 0.03, 1.05, 0.05, WHITE);
        // 벽등 — 따뜻한 전구
        m.with_glow(0.8, |m| m.sphere([cx - hd + 0.18, 2.45, bz], 0.07, 0.07, 0.07, 6, 4, [1.0, 0.92, 0.70]));
    }
    // 안쪽 공구장·부품 선반
    m.block(cx + hd - 0.5, cz - 1.6, 0.10, 1.55, 0.45, 1.5, [0.52, 0.42, 0.34]);
    for j in 0..3 {
        let y = 0.45 + j as f32 * 0.38;
        m.block(cx + hd - 0.5, cz - 1.6, y, y + 0.05, 0.50, 1.55, [0.80, 0.66, 0.48]);
        for k in 0..3 {
            m.block(cx + hd - 0.62, cz - 2.2 + k as f32 * 0.55, y + 0.05, y + 0.26, 0.16, 0.16, [0.86, 0.44, 0.36]);
        }
    }
    // 공구 상자·오일 드럼 · 작업대
    m.block(cx + 0.6, cz + 2.6, 0.10, 0.90, 0.45, 0.30, [0.86, 0.32, 0.28]);
    m.cylinder(cx + 1.4, cz + 2.9, 0.10, 0.90, 0.24, 10, [0.36, 0.44, 0.56]);
    m.disc(cx + 1.4, cz + 2.9, 0.91, 0.24, 10, [0.48, 0.56, 0.68]);
    // 밖에 쌓아 둔 타이어
    tire_stack(m, cx - hd - 1.0, cz - hw + 0.9, 3);
    tire_stack(m, cx - hd - 1.0, cz - hw + 1.8, 2);
}

/// 수리소(튜닝샵) — 앞이 열린 작업장: 리프트·공구장·현수등·튜닝 안내판.
pub fn repair_shop(m: &mut Mesh) {
    let (cx, cz) = (layout::SHOP_CX, layout::SHOP_CZ);
    let hw = layout::SHOP_W;
    let hd = layout::SHOP_D;
    let wall = [0.60, 0.66, 0.72];
    let trim = [0.40, 0.46, 0.54];
    let roof = [0.38, 0.42, 0.48];
    m.block(cx - hd * 0.4, cz, 0.0, 0.10, hd + 1.1, hw + 0.8, [0.70, 0.71, 0.70]);
    // 벽
    m.block(cx + hd, cz, 0.10, 3.5, 0.17, hw, wall);
    m.block(cx, cz - hw, 0.10, 3.5, hd, 0.17, shade(wall, 0.96));
    m.block(cx, cz + hw, 0.10, 3.5, hd, 0.17, shade(wall, 0.96));
    let td = 1.2f32;
    for s in [-1.0f32, 1.0] {
        let seg = hw - td;
        m.block(cx - hd, cz + s * (td + seg * 0.5), 0.10, 3.5, 0.17, seg * 0.5, wall);
        m.block(cx - hd - 0.07, cz + s * 1.25, 0.10, 3.5, 0.11, 0.17, trim);
    }
    // 지붕 — 두 단 + 처마 테두리
    m.block(cx, cz, 3.5, 3.78, hd + 0.5, hw + 0.5, roof);
    m.block(cx, cz, 3.78, 3.92, hd + 0.28, hw + 0.28, shade(roof, 1.15));
    m.block(cx - hd - 0.46, cz, 3.38, 3.54, 0.12, hw + 0.5, shade(roof, 0.84));
    // 간판 — 파란 판 + 흰 글자띠
    m.block(cx - hd - 0.32, cz, 2.80, 3.32, 0.11, 1.75, [0.28, 0.66, 0.84]);
    m.block(cx - hd - 0.36, cz, 2.80, 3.32, 0.06, 1.90, [0.98, 0.98, 0.96]);
    m.block(cx - hd - 0.32, cz, 3.00, 3.12, 0.12, 1.35, [1.0, 0.98, 0.90]);
    // 바닥에 깔린 노란 리프트 + 두 기둥
    m.block(cx + 0.6, cz, 0.10, 0.26, 1.4, 1.8, [0.94, 0.78, 0.22]);
    m.block(cx + 0.6, cz, 0.26, 0.32, 1.2, 1.6, [0.80, 0.64, 0.18]);
    for s in [-1.0f32, 1.0] {
        m.cylinder(cx + 0.6, cz + s * 1.3, 0.10, 2.0, 0.10, 8, [0.88, 0.34, 0.28]);
        m.boxat([cx + 0.6, 2.02, cz + s * 1.3], 0.0, 0.13, 0.06, 0.13, [0.70, 0.26, 0.22]);
    }
    // 공구 벽 — 판 + 렌치·드라이버 줄
    m.block(cx + hd - 0.22, cz - 1.7, 0.60, 1.90, 0.07, 1.5, [0.44, 0.48, 0.54]);
    for k in 0..7 {
        let zz = cz - 2.35 + k as f32 * 0.22;
        m.block(cx + hd - 0.30, zz, 1.05, 1.65, 0.05, 0.035, [0.86, 0.88, 0.92]);
    }
    for k in 0..5 {
        let zz = cz - 0.95 + k as f32 * 0.20;
        m.block(cx + hd - 0.30, zz, 0.80, 1.35, 0.05, 0.04, [0.96, 0.72, 0.26]);
    }
    // 작업대·부품 상자·기름 통
    m.block(cx + 1.9, cz + 2.7, 0.10, 0.95, 0.55, 0.75, [0.66, 0.34, 0.28]);
    m.block(cx + 1.9, cz + 2.7, 0.95, 1.02, 0.60, 0.80, [0.86, 0.74, 0.52]);
    m.cylinder(cx + 1.0, cz + 3.0, 0.10, 0.85, 0.22, 10, [0.92, 0.60, 0.24]);
    // 천장 현수등 두 개 — 따뜻한 빛
    for s in [-0.6f32, 0.9] {
        m.beam([cx + s, 3.5, cz], [cx + s, 2.95, cz], 0.03, 0.03, [0.30, 0.30, 0.32]);
        m.with_glow(0.85, |m| m.sphere([cx + s, 2.88, cz], 0.14, 0.10, 0.14, 8, 5, [1.0, 0.94, 0.74]));
    }
    // 밖 타이어·안내판
    tire_stack(m, cx - hd - 1.2, cz - hw + 0.9, 3);
    tire_stack(m, cx - hd - 1.2, cz + hw - 0.9, 2);
    planter(m, cx - hd - 1.4, cz + 0.3);
}

/// 상가 한 칸 — 어닝·간판·진열창·문·화분(원본 buildShop 수준).
pub fn shop(m: &mut Mesh, cx: f32, cz: f32, col: Col) {
    let hd = layout::SHOP_HALF_D; // x 반깊이
    let hw = layout::SHOP_HALF_W; // z 반폭
    let yawf = -PI * 0.5; // 정면은 서쪽(-x)
    // 기단
    m.block(cx, cz, 0.0, 0.12, hd + 0.22, hw + 0.16, [0.78, 0.76, 0.72]);
    // 몸체·윗단
    m.block(cx, cz, 0.12, 2.35, hd, hw, col);
    m.block(cx, cz, 2.35, 2.62, hd + 0.16, hw + 0.16, shade(col, 0.68));
    m.block(cx, cz, 2.62, 2.72, hd + 0.05, hw + 0.05, shade(col, 0.88));
    // 앞 처마
    m.block(cx - hd - 0.10, cz, 2.30, 2.44, 0.14, hw + 0.16, shade(col, 0.80));
    // 간판(밝은 판 + 글자띠)
    m.boxat([cx - hd - 0.06, 1.98, cz], yawf, hw * 0.72, 0.16, 0.05, shade(col, 1.18));
    m.boxat([cx - hd - 0.09, 1.98, cz], yawf, hw * 0.60, 0.075, 0.04, [1.0, 0.98, 0.92]);
    // 어닝(정면 진열창 위)
    awning(m, [cx - hd - 0.02, 1.72, cz], yawf, hw * 0.92, 0.62, shade(col, 1.05));
    // 진열창 두 칸 — 따뜻한 불빛
    for s in [-1.0f32, 1.0] {
        lit_window(
            m,
            [cx - hd - 0.05, 1.15, cz + s * (hw * 0.52)],
            yawf,
            0.40,
            0.36,
            [1.0, 0.93, 0.74],
        );
    }
    // 문 — 어두운 문짝 + 흰 문틀
    m.boxat([cx - hd - 0.06, 0.72, cz], yawf, 0.30, 0.60, 0.05, [0.34, 0.28, 0.24]);
    m.boxat([cx - hd - 0.10, 0.72, cz], yawf, 0.035, 0.62, 0.04, [0.98, 0.96, 0.90]);
    m.boxat([cx - hd - 0.10, 1.34, cz], yawf, 0.32, 0.045, 0.04, [0.98, 0.96, 0.90]);
    m.boxat([cx - hd - 0.10, 0.72, cz], yawf, 0.32, 0.60, 0.02, [0.90, 0.88, 0.84]);
    // 계단 한 단
    m.block(cx - hd - 0.28, cz, 0.0, 0.14, 0.30, 0.42, [0.84, 0.82, 0.78]);
    // 옆 창 한 칸씩
    for s in [-1.0f32, 1.0] {
        m.boxat([cx + 0.2, 1.35, cz + s * (hw + 0.03)], 0.0, 0.35, 0.30, 0.04, [0.86, 0.94, 0.98]);
        m.boxat([cx + 0.2, 1.35, cz + s * (hw + 0.05)], 0.0, 0.40, 0.35, 0.02, [0.98, 0.97, 0.93]);
    }
    // 문 앞 화분과 상자
    planter(m, cx - hd - 0.55, cz - hw * 0.75);
    m.boxat([cx - hd - 0.55, 0.30, cz + hw * 0.80], 0.0, 0.20, 0.20, 0.20, [0.82, 0.68, 0.46]);
    m.boxat([cx - hd - 0.55, 0.16, cz + hw * 0.80], 0.0, 0.23, 0.05, 0.23, [0.70, 0.56, 0.38]);
}

/// 타이어 더미 — 수리소·차고 앞.
pub fn tire_stack(m: &mut Mesh, x: f32, z: f32, n: usize) {
    for k in 0..n {
        let y = 0.09 + k as f32 * 0.18;
        m.torus([x, y, z], [0.0, 1.0, 0.0], 0.22, 0.085, 12, 5, if k % 2 == 0 { [0.16, 0.16, 0.18] } else { [0.22, 0.22, 0.24] });
        m.cylinder(x, z, y - 0.02, y + 0.02, 0.13, 8, [0.55, 0.56, 0.60]);
    }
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
    // 입구 아치 — 굵은 기둥·두 단 아치·색 띠·등
    for s in [-1.0f32, 1.0] {
        m.cylinder(gx, gz + s * 4.2, 0.0, 0.35, 0.42, 10, [0.80, 0.30, 0.32]);
        m.tube([gx, 0.35, gz + s * 4.2], [gx, 5.0, gz + s * 4.2], 0.30, 0.26, 10, [0.88, 0.36, 0.38]);
        m.cylinder(gx, gz + s * 4.2, 5.0, 5.25, 0.36, 10, [0.98, 0.82, 0.38]);
        m.with_glow(0.8, |m| m.sphere([gx, 5.42, gz + s * 4.2], 0.18, 0.18, 0.18, 8, 5, [1.0, 0.94, 0.72]));
    }
    m.block(gx, gz, 5.0, 6.05, 0.42, 4.5, [0.96, 0.62, 0.30]);
    m.block(gx, gz, 6.05, 6.55, 0.58, 5.0, [0.98, 0.84, 0.42]);
    m.block(gx, gz, 6.55, 6.70, 0.34, 4.6, [0.90, 0.34, 0.36]);
    // 아치 간판 — 파도 무늬 대신 색 띠
    for k in 0..7 {
        let z0 = gz - 3.6 + k as f32 * 1.05;
        let tone = if k % 2 == 0 { [0.99, 0.98, 0.92] } else { [0.90, 0.32, 0.34] };
        m.block(gx - 0.45, z0 + 0.52, 5.35, 5.95, 0.04, 0.50, tone);
    }
    // 울타리 — 기둥·공 두 개·두 줄 난간
    let n = 30;
    for k in 0..n {
        let a = k as f32 / n as f32 * TAU;
        let x = layout::AMUSE_CX + a.cos() * (layout::AMUSE_R + 1.2);
        let z = layout::AMUSE_CZ + a.sin() * (layout::AMUSE_R + 1.2);
        if (x - gx).abs() < 5.0 {
            continue;
        }
        m.cylinder(x, z, 0.0, 0.10, 0.12, 6, [0.92, 0.90, 0.86]);
        m.tube([x, 0.10, z], [x, 0.95, z], 0.06, 0.055, 6, WHITE);
        m.with_glow(0.35, |m| m.sphere([x, 1.02, z], 0.075, 0.075, 0.075, 6, 4, [0.96, 0.90, 0.78]));
        let a2 = (k + 1) as f32 / n as f32 * TAU;
        let x2 = layout::AMUSE_CX + a2.cos() * (layout::AMUSE_R + 1.2);
        let z2 = layout::AMUSE_CZ + a2.sin() * (layout::AMUSE_R + 1.2);
        if (x2 - gx).abs() < 5.0 {
            continue;
        }
        m.beam([x, 0.85, z], [x2, 0.85, z2], 0.05, 0.05, [0.92, 0.90, 0.86]);
        m.beam([x, 0.45, z], [x2, 0.45, z2], 0.04, 0.04, [0.88, 0.86, 0.82]);
    }
    amuse_props(m);
    // 매표소 — 창문·어닝·간판·지붕 테두리
    let (tx, tz) = layout::AMUSE_TICKET;
    m.block(tx, tz, 0.0, 0.12, 1.35, 1.05, [0.80, 0.74, 0.64]);
    m.block(tx, tz, 0.12, 2.05, 1.2, 0.9, [0.98, 0.90, 0.70]);
    m.block(tx, tz, 2.05, 2.22, 1.38, 1.08, [0.64, 0.50, 0.38]);
    m.block(tx, tz, 2.22, 2.36, 1.28, 0.98, [0.90, 0.40, 0.40]);
    m.cone(tx, tz, 2.36, 3.00, 1.18, 4, [0.92, 0.36, 0.38]);
    // 창구 — 불 켜진 유리 + 사람이 서는 턱
    lit_window(m, [tx - 0.92, 1.35, tz], -PI * 0.5, 0.55, 0.36, [1.0, 0.95, 0.80]);
    m.block(tx - 1.05, tz, 0.90, 0.98, 0.22, 0.62, [0.98, 0.96, 0.88]);
    // 어닝과 간판
    awning(m, [tx - 0.92, 1.85, tz], -PI * 0.5, 0.85, 0.55, [0.92, 0.40, 0.42]);
    m.boxat([tx - 0.94, 2.12, tz], -PI * 0.5, 0.62, 0.10, 0.05, [1.0, 0.98, 0.90]);
    // 줄 서는 난간 두 줄
    for k in 0..2 {
        let px = tx - 1.9 - k as f32 * 0.0;
        let pz = tz - 1.4 + k as f32 * 1.4;
        m.cylinder(px, pz, 0.0, 0.9, 0.04, 5, [0.90, 0.88, 0.84]);
    }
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
            // 레일 아래 보강재
            m.beam(
                [pl[0], pl[1] - 0.13, pl[2]],
                [rail_l[0], rail_l[1] - 0.13, rail_l[2]],
                0.07,
                0.07,
                [0.80, 0.80, 0.84],
            );
            if k % 3 == 0 {
                m.beam(rail_l, rail_r, 0.10, 0.10, [0.94, 0.86, 0.60]);
            }
            // 지지 기둥 — 바닥까지
            if k % 6 == 0 && p[1] > 1.2 {
                m.beam([p[0], 0.0, p[2]], [p[0], p[1] - 0.1, p[2]], 0.16, 0.16, [0.55, 0.58, 0.64]);
                m.boxat([p[0], 0.06, p[2]], 0.0, 0.26, 0.06, 0.26, [0.68, 0.68, 0.70]);
            }
        }
        prev = Some((rail_l, rail_r));
    }
    // 역 — 승강장·기둥·천장·울타리·계단
    let (sx, sz) = layout::COASTER_STATION;
    m.block(sx, sz, 0.0, 0.5, 3.0, 2.2, [0.82, 0.76, 0.66]);
    m.block(sx, sz, 0.5, 0.56, 3.1, 2.3, [0.94, 0.90, 0.82]);
    for s in [-1.0f32, 1.0] {
        m.cylinder(sx + s * 2.6, sz - 1.6, 0.0, 2.8, 0.12, 8, STEEL);
        m.cylinder(sx + s * 2.6, sz + 1.6, 0.0, 2.8, 0.12, 8, STEEL);
        m.cylinder(sx + s * 2.6, sz - 1.6, 2.8, 2.95, 0.20, 8, [0.96, 0.78, 0.36]);
        m.cylinder(sx + s * 2.6, sz + 1.6, 2.8, 2.95, 0.20, 8, [0.96, 0.78, 0.36]);
    }
    m.block(sx, sz, 2.8, 3.1, 3.0, 2.4, [0.92, 0.44, 0.36]);
    m.block(sx, sz, 3.1, 3.22, 3.15, 2.55, [0.98, 0.84, 0.50]);
    // 승강장 난간
    for k in 0..8 {
        let zz = sz - 2.1 + k as f32 * 0.6;
        m.cylinder(sx - 3.0, zz, 0.5, 1.4, 0.045, 5, [0.96, 0.94, 0.88]);
    }
    m.beam([sx - 3.0, 1.38, sz - 2.1], [sx - 3.0, 1.38, sz + 2.1], 0.06, 0.06, [0.96, 0.94, 0.88]);
    // 계단
    for k in 0..4 {
        m.block(sx - 3.5 - k as f32 * 0.26, sz, 0.0, 0.5 - k as f32 * 0.11, 0.14, 1.2, [0.86, 0.82, 0.76]);
    }
    // 역 간판
    m.block(sx - 2.6, sz, 2.15, 2.55, 0.06, 1.5, [0.98, 0.96, 0.90]);
    m.block(sx - 2.68, sz, 2.26, 2.44, 0.04, 1.15, [0.88, 0.30, 0.32]);

    // 관람차 — A자 다리·축·바퀴살·테두리·꼭대기 깃발
    let (fx, fz) = (layout::FERRIS_CX, layout::FERRIS_CZ);
    let hub = layout::FERRIS_HUB;
    m.cylinder(fx, fz, 0.0, 0.22, 3.4, 16, [0.80, 0.76, 0.70]);
    m.cylinder(fx, fz, 0.22, 0.4, 3.1, 16, [0.86, 0.82, 0.76]);
    for s in [-1.0f32, 1.0] {
        let base_z = fz + s * (layout::FERRIS_R * 0.75);
        m.beam([fx - 1.2, 0.22, base_z], [fx, hub, fz], 0.16, 0.16, [0.86, 0.60, 0.30]);
        m.beam([fx + 1.2, 0.22, base_z], [fx, hub, fz], 0.16, 0.16, [0.86, 0.60, 0.30]);
        // A자 다리 사이 가로대
        for k in 0..3 {
            let t = 0.30 + k as f32 * 0.22;
            let lx = -1.2 + (0.0 - (-1.2)) * t;
            let rx = 1.2 + (0.0 - 1.2) * t;
            let y = 0.22 + (hub - 0.22) * t;
            let zz = base_z + (fz - base_z) * t;
            m.beam([fx + lx, y, zz], [fx + rx, y, zz], 0.08, 0.08, [0.78, 0.54, 0.28]);
        }
    }
    // 축
    m.beam([fx - 1.6, hub, fz], [fx + 1.6, hub, fz], 0.3, 0.3, [0.62, 0.64, 0.70]);
    let spokes = 12;
    for k in 0..spokes {
        let a = k as f32 / spokes as f32 * TAU;
        let rim = [fx, hub + a.sin() * layout::FERRIS_R, fz + a.cos() * layout::FERRIS_R];
        m.beam([fx, hub, fz], rim, 0.07, 0.07, [0.84, 0.84, 0.88]);
        let a2 = (k as f32 + 1.0) / spokes as f32 * TAU;
        let rim2 = [fx, hub + a2.sin() * layout::FERRIS_R, fz + a2.cos() * layout::FERRIS_R];
        m.beam(rim, rim2, 0.075, 0.075, if k % 2 == 0 { [0.92, 0.42, 0.44] } else { [0.96, 0.94, 0.90] });
        // 바퀴살 전구
        let mid = [fx, hub + a.sin() * layout::FERRIS_R * 0.55, fz + a.cos() * layout::FERRIS_R * 0.55];
        m.with_glow(0.55, |m| m.sphere(mid, 0.065, 0.065, 0.065, 5, 3, [1.0, 0.94, 0.74]));
    }
    // 꼭대기 별·깃발
    m.with_glow(0.6, |m| m.sphere([fx, hub + layout::FERRIS_R + 0.35, fz], 0.14, 0.14, 0.14, 6, 4, [0.99, 0.84, 0.38]));
    m.beam([fx, hub + layout::FERRIS_R, fz], [fx, hub + layout::FERRIS_R + 0.4, fz], 0.04, 0.04, [0.62, 0.64, 0.70]);

    // 회전목마 — 바닥·줄무늬 천장·중심 기둥·전구·울타리
    let (cx, cz) = (layout::CAROUSEL_CX, layout::CAROUSEL_CZ);
    m.cylinder(cx, cz, 0.0, 0.18, layout::CAROUSEL_R + 0.35, 20, [0.80, 0.72, 0.60]);
    m.cylinder(cx, cz, 0.18, 0.35, layout::CAROUSEL_R, 20, [0.90, 0.82, 0.68]);
    m.ring(cx, cz, 0.36, layout::CAROUSEL_R - 0.35, layout::CAROUSEL_R, 20, [0.98, 0.86, 0.52]);
    // 천장 — 14조각 번갈아 색
    let seg = 14usize;
    for k in 0..seg {
        let a0 = k as f32 / seg as f32 * TAU;
        let a1 = (k + 1) as f32 / seg as f32 * TAU;
        let tone = if k % 2 == 0 { [0.92, 0.42, 0.44] } else { [0.99, 0.97, 0.92] };
        let r = layout::CAROUSEL_R + 0.35;
        m.tri(
            [cx, 4.15, cz],
            [cx + a0.cos() * r, 2.95, cz + a0.sin() * r],
            [cx + a1.cos() * r, 2.95, cz + a1.sin() * r],
            tone,
        );
        // 처마 장식
        m.quad(
            [cx + a0.cos() * r, 2.95, cz + a0.sin() * r],
            [cx + a1.cos() * r, 2.95, cz + a1.sin() * r],
            [cx + a1.cos() * r, 2.80, cz + a1.sin() * r],
            [cx + a0.cos() * r, 2.80, cz + a0.sin() * r],
            shade(tone, 0.9),
        );
    }
    m.cylinder(cx, cz, 0.35, 4.2, 0.22, 10, [0.94, 0.86, 0.52]);
    m.with_glow(0.6, |m| m.sphere([cx, 4.32, cz], 0.24, 0.24, 0.24, 8, 5, [0.99, 0.86, 0.40]));
    for k in 0..10 {
        let a = k as f32 / 10.0 * TAU;
        let rr = layout::CAROUSEL_R + 0.28;
        m.with_glow(0.5, |m| m.sphere([cx + a.cos() * rr, 2.86, cz + a.sin() * rr], 0.055, 0.055, 0.055, 5, 3, [1.0, 0.95, 0.80]));
    }
    for k in 0..6 {
        let a = k as f32 / 6.0 * TAU;
        m.cylinder(cx + a.cos() * 3.1, cz + a.sin() * 3.1, 0.35, 2.95, 0.06, 6, [0.98, 0.94, 0.84]);
    }
    // 울타리
    for k in 0..16 {
        let a = k as f32 / 16.0 * TAU;
        let rr = layout::CAROUSEL_R + 1.5;
        let x = cx + a.cos() * rr;
        let z = cz + a.sin() * rr;
        m.cylinder(x, z, 0.0, 0.5, 0.05, 5, [0.90, 0.88, 0.82]);
        let a2 = (k as f32 + 1.0) / 16.0 * TAU;
        m.beam(
            [x, 0.46, z],
            [cx + a2.cos() * rr, 0.46, cz + a2.sin() * rr],
            0.04,
            0.04,
            [0.96, 0.94, 0.88],
        );
    }
}

/// 놀이공원 소품 — 들어가는 길·꽃밭·벤치·쓰레기통·표지판.
fn amuse_props(m: &mut Mesh) {
    let (gx, gz) = (layout::AMUSE_GATE_X, layout::AMUSE_GATE_Z);
    // 입구에서 광장으로 이어지는 밝은 모래길
    m.beam([gx + 1.0, 0.055, gz], [layout::AMUSE_CX - 4.0, 0.055, layout::AMUSE_CZ], 2.6, 0.014, [0.95, 0.91, 0.78]);
    m.beam([gx + 1.0, 0.06, gz], [layout::AMUSE_CX - 4.0, 0.06, layout::AMUSE_CZ], 2.9, 0.008, [0.88, 0.85, 0.74]);
    // 관람차로 도는 길
    m.beam(
        [gx + 1.0, 0.055, gz],
        [layout::FERRIS_CX - layout::FERRIS_R - 2.0, 0.055, layout::FERRIS_CZ - 1.0],
        1.8,
        0.014,
        [0.95, 0.91, 0.78],
    );
    // 꽃밭 세 곳 — 테두리 돌 + 꽃
    let beds = [
        (layout::AMUSE_CX - 9.0, layout::AMUSE_CZ - 8.0, 2.2),
        (layout::AMUSE_CX + 2.0, layout::AMUSE_CZ + 10.0, 1.8),
        (layout::AMUSE_CX - 11.0, layout::AMUSE_CZ + 7.0, 1.6),
    ];
    for (bx, bz, br) in beds {
        m.ring(bx, bz, 0.055, br, br + 0.18, 18, [0.86, 0.82, 0.74]);
        m.disc(bx, bz, 0.05, br, 18, [0.62, 0.72, 0.46]);
        for k in 0..9 {
            let a = k as f32 / 9.0 * TAU + 0.3;
            let rr = br * (0.25 + 0.5 * ((k % 3) as f32) / 2.0);
            let c = [[1.0, 0.62, 0.70], [1.0, 0.84, 0.44], [0.80, 0.64, 0.94], [1.0, 0.96, 0.90]][k % 4];
            m.sphere([bx + a.cos() * rr, 0.09, bz + a.sin() * rr], 0.075, 0.055, 0.075, 5, 3, c);
        }
        m.ico([bx, 0.55, bz], 0.42, 0.85, 0.6, [0.34, 0.60, 0.34]);
    }
    // 벤치 네 개 — 길가에 마주 보게
    for (bx, bz, yaw) in [
        (layout::AMUSE_CX - 5.0, layout::AMUSE_CZ - 5.2, 0.0),
        (layout::AMUSE_CX + 1.5, layout::AMUSE_CZ - 2.0, PI * 0.5),
        (layout::FERRIS_CX - 3.0, layout::FERRIS_CZ + 2.0, PI),
        (layout::CAROUSEL_CX - 1.0, layout::CAROUSEL_CZ - 6.2, PI * 0.5),
    ] {
        bench(m, bx, bz, yaw);
    }
    // 쓰레기통·표지판
    for (bx, bz) in [
        (layout::AMUSE_CX - 8.0, layout::AMUSE_CZ - 2.0),
        (layout::AMUSE_CX + 0.5, layout::AMUSE_CZ + 4.0),
        (layout::FERRIS_CX - 5.0, layout::FERRIS_CZ - 3.0),
    ] {
        m.tube([bx, 0.0, bz], [bx, 0.72, bz], 0.17, 0.19, 8, [0.52, 0.62, 0.50]);
        m.disc(bx, bz, 0.73, 0.18, 8, [0.38, 0.46, 0.38]);
    }
    for (bx, bz, yaw, col) in [
        (layout::FERRIS_CX - layout::FERRIS_R - 3.2, layout::FERRIS_CZ - 2.0, 0.0, [0.92, 0.44, 0.42]),
        (layout::CAROUSEL_CX - layout::CAROUSEL_R - 2.6, layout::CAROUSEL_CZ - 2.0, 0.0, [0.36, 0.66, 0.90]),
    ] {
        let (f, _r) = basis(yaw);
        m.tube([bx, 0.0, bz], [bx, 1.55, bz], 0.06, 0.05, 6, [0.62, 0.58, 0.52]);
        m.boxat([bx + f[0] * 0.02, 1.62, bz + f[2] * 0.02], yaw, 0.45, 0.26, 0.04, col);
        m.boxat([bx + f[0] * 0.02, 1.62, bz + f[2] * 0.02], yaw, 0.50, 0.31, 0.02, [0.99, 0.97, 0.92]);
    }
}

/// 동네 작은 집 — 기단·문·창·박공지붕·굴뚝.
pub fn cottage(m: &mut Mesh, cx: f32, cz: f32, col: Col) {
    let hw = layout::DISTRICT_HALF_W;
    let hd = layout::DISTRICT_HALF_D;
    m.block(cx, cz, 0.0, 0.14, hw + 0.18, hd + 0.18, [0.80, 0.78, 0.74]);
    m.block(cx, cz, 0.14, 1.75, hw, hd, col);
    // 앞(북쪽) 문과 창
    m.boxat([cx, 0.62, cz - hd - 0.04], 0.0, 0.24, 0.48, 0.04, [0.42, 0.32, 0.26]);
    m.boxat([cx, 0.62, cz - hd - 0.08], 0.0, 0.03, 0.50, 0.03, [0.98, 0.96, 0.90]);
    lit_window(m, [cx + hw * 0.55, 1.15, cz - hd - 0.05], 0.0, 0.28, 0.26, [1.0, 0.94, 0.76]);
    lit_window(m, [cx - hw * 0.55, 1.15, cz - hd - 0.05], 0.0, 0.28, 0.26, [1.0, 0.94, 0.76]);
    // 옆 창
    m.boxat([cx + hw + 0.03, 1.10, cz], PI * 0.5, 0.30, 0.28, 0.04, [0.88, 0.94, 0.98]);
    // 박공지붕
    gable_roof(m, cx, cz, 0.0, hw * 1.02, hd * 1.02, 1.75, 0.78, shade(col, 0.62), col);
    // 굴뚝
    m.block(cx + hw * 0.55, cz + hd * 0.35, 1.9, 2.65, 0.13, 0.13, [0.72, 0.60, 0.54]);
    m.block(cx + hw * 0.55, cz + hd * 0.35, 2.65, 2.73, 0.17, 0.17, [0.62, 0.52, 0.48]);
    // 계단
    m.block(cx, cz - hd - 0.24, 0.0, 0.12, 0.34, 0.14, [0.86, 0.84, 0.80]);
}

// ---------------------------------------------------------------- 동적 매시(로봇·차·집·놀이기구)

/// 한 프레임의 움직이는 것들 — 로봇·자동차·집·놀이기구·열차.
pub fn dynamic_mesh(w: &World) -> Mesh {
    // 미리보기·시험용 — 집(천천히 바뀜)과 움직이는 것들을 합쳐 한 매시로.
    let mut m = Mesh::new();
    scenery_mesh_into(w, &mut m);
    let mut d = Mesh::new();
    dynamic_mesh_into(w, &mut d);
    m.v.extend_from_slice(&d.v);
    m.glow = 0.0;
    m
}

/// 같은 매시 버퍼를 비워 다시 채운다 — 매 프레임 힙을 새로 잡지 않는다(렌더러가 재사용).
pub fn dynamic_mesh_into(w: &World, m: &mut Mesh) {
    m.v.clear();
    m.glow = 0.0;
    let clock = w.clock;

    // ---- 로봇들
    // 머리 위 감정 아이콘·신호 구슬을 그리려고 로봇마다 지금 자리를 기억해 둔다.
    let mut heads: Vec<([f32; 3], usize, bool)> = Vec::with_capacity(w.pets.len());
    for p in w.pets.iter() {
        let racing_car = w
            .race
            .as_ref()
            .map(|r| r.kind == econ::TrackKind::Car && r.slot_of(p.id).is_some())
            .unwrap_or(false);
        let in_car = p.driving || racing_car;
        let talking = w.talking(p.id);
        // 놀이기구에 타고 있으면 기구 좌석 자리에 앉힌다 — 생활 틱과 같은 식이라
        // 차칸·캐빈·말 위에서 정확히 함께 움직인다.
        let riding = if p.mode == Mode::Park { p.ride } else { None };
        if in_car && p.wallet.car > 0 {
            car(&mut *m, [p.pos[0], 0.0, p.pos[2]], p.yaw, p.wallet.car, p.id % 2 == 0);
            robot(&mut *m, [p.pos[0], 0.52, p.pos[2]], p.yaw, p, true, clock, talking);
            heads.push(([p.pos[0], 0.52, p.pos[2]], p.id, talking));
        } else if let Some(ride) = riding {
            let (pos, yaw) = ride.seat_pose(clock, p.seat as usize);
            robot(&mut *m, pos, yaw, p, true, clock, talking);
            heads.push((pos, p.id, talking));
        } else {
            robot(&mut *m, [p.pos[0], p.pos[1], p.pos[2]], p.yaw, p, false, clock, talking);
            heads.push(([p.pos[0], p.pos[1], p.pos[2]], p.id, talking));
        }
    }

    // ---- 머리 위로 둥실 떠오르는 3D 감정 아이콘 (v2.4.0)
    //
    // 예전 Three.js 판에서 로봇들이 서로 감정을 표시하던 하트·음표·번개·Zzz 를
    // GLES 3.0 메시로 다시 살렸다. 로봇이 많아 정신없지 않게 4.5초 보이고 7.5초 쉰다.
    for &(pos, id, talking) in heads.iter() {
        let Some(p) = w.pets.get(id) else { continue };
        let st = crate::states::state(p.state_id as usize);
        let on = icon_visible(id, clock, talking);
        if on <= 0.0 || st.face.effect == "none" {
            continue;
        }
        let emo = rgb(st.color[0], st.color[1], st.color[2]);
        let top = [pos[0], pos[1] + 1.26, pos[2]];
        let spin = clock * (0.9 + st.motion.spin) + id as f32;
        emotion_into(m, on, st.face.effect, top, 0.30, spin, clock * 1.7 + id as f32 * 0.9, emo);
    }

    // ---- 로봇끼리 신호 대화 — 안테나에서 안테나로 빛 구슬이 난다 (v2.4.0)
    for t in w.talks.iter() {
        let (Some(a), Some(b)) = (
            heads.iter().find(|(_, id, _)| *id == t.from),
            heads.iter().find(|(_, id, _)| *id == t.to),
        ) else {
            continue;
        };
        let pa = [a.0[0], a.0[1] + 1.34, a.0[2]];
        let pb = [b.0[0], b.0[1] + 1.34, b.0[2]];
        signal_orbs(m, pa, pb, clock, t.started, t.until);
    }

    // ---- 놀이기구 움직임 — 좌표는 전부 layout 이 정한다(생활 틱과 같은 식).
    // 관람차 — 안이 보이는 곤돌라(바닥·지붕·네 기둥). 타고 있으면 로봇이 그 안에 보인다.
    for k in 0..layout::FERRIS_CABINS {
        let (c, yaw) = layout::ferris_cabin(clock, k);
        let (x, y, z) = (c[0], c[1], c[2]);
        let col = if k % 2 == 0 { [0.94, 0.44, 0.42] } else { [0.36, 0.62, 0.90] };
        let f = [yaw.sin(), 0.0, -yaw.cos()];
        let r = [yaw.cos(), 0.0, yaw.sin()];
        m.boxat([x, y - 0.86, z], yaw, 0.62, 0.05, 0.76, col);            // 바닥
        m.boxat([x, y - 0.08, z], yaw, 0.68, 0.05, 0.80, [0.96, 0.96, 0.99]); // 지붕
        for (a, b) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let px = x + r[0] * a * 0.60 + f[0] * b * 0.72;
            let pz = z + r[2] * a * 0.60 + f[2] * b * 0.72;
            m.boxat([px, y - 0.47, pz], yaw, 0.045, 0.36, 0.045, shade(col, 0.78));
        }
        // 바퀴 테에 매단 팔
        m.beam([x, y + 0.16, z], [x, y - 0.04, z], 0.07, 0.07, STEEL);
    }
    // 회전목마 목마
    for k in 0..6 {
        let (c, yaw) = layout::carousel_horse(clock, k);
        let (x, y, z) = (c[0], c[1], c[2]);
        m.boxat([x, y, z], yaw, 0.28, 0.30, 0.62, if k % 2 == 0 { [0.96, 0.94, 0.90] } else { [0.86, 0.66, 0.44] });
        m.cylinder(x, z, 0.35, y + 0.45, 0.04, 5, [1.0, 0.88, 0.40]);
        // 목마 머리
        m.boxat([x + yaw.sin() * 0.55, y + 0.28, z - yaw.cos() * 0.55], yaw, 0.16, 0.20, 0.20, [0.92, 0.90, 0.86]);
        // 등받침 안장
        m.boxat([x, y + 0.26, z], yaw, 0.22, 0.04, 0.30, [0.86, 0.42, 0.40]);
    }
    // 롤러코스터 열차 3량 — 로봇이 타고 있으면 지붕을 걷어 내고 등받이만 남긴다.
    for k in 0..3 {
        let (x, y, z) = coaster_train_pos(clock, k);
        let yaw = layout::coaster_train_yaw(clock, k);
        let f = [yaw.sin(), 0.0, -yaw.cos()];
        let rider = w
            .pets
            .iter()
            .any(|p| p.ride == Some(crate::world::Ride::Coaster) && p.seat as usize == k);
        // 차체는 낮게 — 로봇이 타면 상체가 다 보이도록(열린 칸).
        m.boxat([x, y + 0.12, z], yaw, 0.5, 0.20, 0.8, if k == 0 { [0.92, 0.30, 0.32] } else { [0.96, 0.72, 0.28] });
        if rider {
            // 뒤에 등받이, 옆에 손잡이
            m.boxat([x - f[0] * 0.70, y + 0.55, z - f[2] * 0.70], yaw, 0.46, 0.40, 0.05, [0.30, 0.34, 0.40]);
            for s in [-1.0f32, 1.0] {
                let rx = yaw.cos() * s * 0.46;
                let rz = yaw.sin() * s * 0.46;
                m.boxat([x + rx, y + 0.38, z + rz], yaw, 0.05, 0.16, 0.52, [0.40, 0.44, 0.50]);
            }
        } else {
            m.boxat([x, y + 0.62, z], yaw, 0.42, 0.22, 0.55, [0.30, 0.34, 0.40]);
        }
    }

    // ---- 하늘의 뭉게구름 — 아주 천천히 마을 둘레를 돈다.
    clouds_into(m, clock);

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

/// 하늘에 떠서 천천히 흐르는 하얀 뭉게구름 — 작은 구 5개를 겹쳐 한 덩이로 만든다.
///
/// 로봇·열차와 같이 매 프레임 만드는 매시에 넣는다(움직이기 때문). 구름은 스스로
/// 빛나는 색으로 그려 해가 진 뒤에도 하얗게 남는다.
fn clouds_into(m: &mut Mesh, clock: f32) {
    const WHITE: Col = [0.99, 0.99, 1.0];
    // (좌우, 위아래, 반지름) — 겹치면 뭉게뭉게한 한 덩이가 된다.
    const PUFFS: [(f32, f32, f32); 5] = [
        (0.0, 0.0, 8.4),
        (-10.0, -1.4, 6.2),
        (9.6, -1.8, 6.6),
        (-3.6, 3.2, 5.4),
        (4.4, 2.6, 5.0),
    ];
    for k in 0..10 {
        let a = k as f32 / 10.0 * TAU + k as f32 * 0.37 + clock * 0.0045;
        let dist = 132.0 + (k % 5) as f32 * 23.0;
        let x = a.sin() * dist;
        let z = a.cos() * dist;
        let y = 46.0 + (k % 4) as f32 * 9.5;
        let (ss, cc) = (k as f32 * 0.7).sin_cos();
        for (dx, dy, r) in PUFFS {
            // 덩이를 구름마다 조금씩 돌려 두어 다 같은 모양이 되지 않게.
            let ox = dx * cc - (drift(k) * 4.0) * ss;
            let oz = dx * ss + (drift(k) * 4.0) * cc;
            m.with_glow(1.0, |m| {
                m.sphere([x + ox, y + dy * 1.6, z + oz * 0.6], r * 1.15, r * 0.60, r * 0.92, 6, 3, WHITE)
            });
        }
    }
}

/// 구름마다 고정된 작은 오프셋 0..1 — 같은 고리를 돌아도 모양이 겹치지 않게.
fn drift(k: usize) -> f32 {
    ((k as f32 * 0.618).fract() - 0.5) * 0.8
}

/// 건물 한 채 — 단계가 높을수록 층이 늘고 지붕·기둥이 생긴다.
/// 집·차고에 세워 둔 차 — **단계가 바뀔 때만** 다시 만든다(GPU 업로드 절약).
pub fn scenery_mesh_into(w: &World, m: &mut Mesh) {
    m.v.clear();
    m.glow = 0.0;
    for i in 0..10 {
        let (hx, hz) = layout::house_center(i);
        let tier = w.pets[i].wallet.house.clamp(1, 10);
        house(&mut *m, hx, hz, layout::home_angle(i), tier);
    }
    let mut cars: Vec<&Pet> = w.pets.iter().filter(|p| p.wallet.car > 0).collect();
    cars.sort_by_key(|p| std::cmp::Reverse(p.wallet.car));
    for (k, p) in cars.iter().take(layout::GARAGE_BAYS).enumerate() {
        let (bx, bz, yaw) = layout::garage_bay(k);
        car(&mut *m, [bx, 0.0, bz], yaw, p.wallet.car, false);
    }
}

/// 집·차고 차의 지금 모습을 나타내는 서명 — 이 값이 바뀌면 매시를 다시 만든다.
pub fn scenery_signature(w: &World) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for p in w.pets.iter() {
        h ^= p.wallet.house.clamp(1, 10) as u64;
        h = h.wrapping_mul(0x1000_0000_01b3);
        h ^= p.wallet.car as u64;
        h = h.wrapping_mul(0x1000_0000_01b3);
    }
    h
}

/// 집 한 채 — 단계가 높을수록 층·지붕·테라스·울타리·기둥·유리 탑이 더해진다.
///
/// 원본 Three.js 판처럼 **문·따뜻한 불빛 창문·테라스 난간·파라솔·기단·다층 지붕**을 갖춘다.
pub fn house(m: &mut Mesh, cx: f32, cz: f32, angle: f32, tier: u8) {
    let tier = tier.clamp(1, 10);
    let owner = HOUSE_COLORS[(tier - 1) as usize];
    // 벽은 로봇 색을 흰색 쪽으로 60% 섞어 파스텔하게(원본과 같은 방식).
    let wall = [
        owner[0] * 0.40 + 0.60 * 0.98,
        owner[1] * 0.40 + 0.60 * 0.97,
        owner[2] * 0.40 + 0.60 * 0.94,
    ];
    let roof_col = [
        owner[0] * 0.78 + 0.22 * 0.99,
        owner[1] * 0.78 + 0.22 * 0.97,
        owner[2] * 0.78 + 0.22 * 0.94,
    ];
    let hw = layout::HOUSE_HALF_W;
    let hd = layout::HOUSE_HALF_D;
    // 정면(현관)이 마을 안쪽을 본다.
    let yawf = -angle;
    let f = [yawf.sin(), 0.0, -yawf.cos()];
    let r = [yawf.cos(), 0.0, yawf.sin()];
    let at = |a: f32, y: f32, b: f32| -> [f32; 3] {
        [cx + r[0] * a + f[0] * b, y, cz + r[2] * a + f[2] * b]
    };
    let y_base = 0.16;

    if tier == 1 {
        // 텐트 — 천막·기둥·작은 깃발
        m.block_rot(cx, cz, y_base, y_base + 0.80, hw * 0.92, hd * 0.92, yawf, shade(owner, 0.92));
        m.quad(
            at(-hw * 1.18, y_base, -hd * 1.18),
            at(hw * 1.18, y_base, -hd * 1.18),
            at(hw * 1.18, y_base + 1.35, 0.0),
            at(-hw * 1.18, y_base + 1.35, 0.0),
            shade(owner, 0.86),
        );
        m.quad(
            at(hw * 1.18, y_base, -hd * 1.18),
            at(hw * 1.18, y_base, hd * 1.18),
            at(hw * 1.18, y_base + 1.35, 0.0),
            at(hw * 1.18, y_base + 1.35, 0.0),
            shade(owner, 0.78),
        );
        m.boxat(at(0.0, y_base + 0.40, hd * 1.0), yawf, 0.34, 0.40, 0.03, [0.55, 0.45, 0.36]);
        m.tube(at(0.0, y_base + 1.30, 0.0), at(0.0, y_base + 1.75, 0.0), 0.02, 0.015, 5, [0.62, 0.52, 0.40]);
        m.boxat(at(0.0, y_base + 1.66, 0.16), yawf, 0.14, 0.08, 0.01, [0.94, 0.44, 0.42]);
        // 텐트 앞 돗자리
        m.block_rot(cx, cz + 0.0, 0.05, 0.09, hw * 1.5, hd * 1.5, yawf, [0.80, 0.86, 0.62]);
        return;
    }

    let floors: usize = match tier {
        2 => 1,
        3 | 4 => 1,
        5 | 6 => 2,
        7 | 8 => 3,
        _ => 4,
    };
    let fh: f32 = match tier {
        2 => 1.80,
        3 | 4 => 2.10,
        5 | 6 => 1.62,
        _ => 1.52,
    };

    // ---- 기단과 마당
    m.block_rot(cx, cz, 0.0, y_base, hw + 0.32, hd + 0.32, yawf, [0.86, 0.82, 0.72]);
    m.block_rot(cx, cz, y_base, y_base + 0.03, hw + 0.08, hd + 0.08, yawf, [0.92, 0.90, 0.84]);

    // ---- 층별 벽
    for fl in 0..floors {
        let y0 = y_base + fl as f32 * fh;
        let shrink = if fl == 0 { 1.0 } else { 0.94 };
        let (hhx, hhz) = (hw * shrink, hd * shrink);
        m.block_rot(cx, cz, y0, y0 + fh, hhx, hhz, yawf, if fl % 2 == 0 { wall } else { shade(wall, 0.97) });
        // 층 경계 띠
        m.block_rot(cx, cz, y0 + fh - 0.06, y0 + fh, hhx + 0.05, hhz + 0.05, yawf, shade(wall, 0.90));
        // 앞면 창 두 개 — 따뜻한 불빛
        for s in [-1.0f32, 1.0] {
            lit_window(
                m,
                at(s * hhx * 0.55, y0 + fh * 0.64, hhz + 0.03),
                yawf,
                hhx * 0.25,
                fh * 0.15,
                [1.0, 0.87, 0.58],
            );
        }
        // 옆면 창 하나씩
        for s in [-1.0f32, 1.0] {
            m.boxat(
                at(s * (hhx + 0.03), y0 + fh * 0.56, 0.0),
                yawf + PI * 0.5,
                hhx * 0.26,
                fh * 0.15,
                0.035,
                [0.86, 0.93, 0.98],
            );
            m.boxat(
                at(s * (hhx + 0.05), y0 + fh * 0.56, 0.0),
                yawf + PI * 0.5,
                hhx * 0.30,
                fh * 0.19,
                0.02,
                [0.98, 0.97, 0.93],
            );
        }
        // 뒷면 작은 창
        m.boxat(at(0.0, y0 + fh * 0.62, -(hhz + 0.03)), yawf, hhx * 0.22, fh * 0.14, 0.035, [0.80, 0.88, 0.94]);
    }
    let top = y_base + floors as f32 * fh;

    // ---- 현관 — 문틀·문짝·차양·계단·현관등
    let door_w = 0.33;
    m.boxat(at(0.0, y_base + 0.52, hd + 0.05), yawf, door_w, 0.50, 0.05, [0.52, 0.36, 0.26]);
    m.boxat(at(0.0, y_base + 0.52, hd + 0.08), yawf, door_w * 0.42, 0.42, 0.03, [0.62, 0.44, 0.30]);
    for s in [-1.0f32, 1.0] {
        m.boxat(at(s * (door_w + 0.09), y_base + 0.52, hd + 0.07), yawf, 0.055, 0.56, 0.06, [0.98, 0.96, 0.90]);
    }
    m.boxat(at(0.0, y_base + 1.10, hd + 0.07), yawf, door_w + 0.16, 0.07, 0.06, [0.98, 0.96, 0.90]);
    // 문 위 차양
    awning(m, at(0.0, y_base + 1.38, hd + 0.04), yawf, door_w + 0.16, 0.34, shade(owner, 0.95));
    // 현관등 — 따뜻한 불빛
    m.with_glow(0.85, |m| {
        m.sphere(at(door_w + 0.26, y_base + 1.18, hd + 0.12), 0.075, 0.075, 0.075, 6, 4, [1.0, 0.93, 0.72]);
    });
    // 계단 두 단
    for k in 0..2 {
        m.block_rot(cx, cz, 0.0, y_base - k as f32 * 0.05, door_w + 0.20 - k as f32 * 0.06, hd + 0.34 + k as f32 * 0.12, yawf, [0.90, 0.88, 0.82]);
    }
    // 현관 앞 길
    m.beam(
        at(0.0, 0.055, hd + 0.9),
        at(0.0, 0.055, hd + 2.3),
        0.55,
        0.02,
        [0.85, 0.82, 0.74],
    );

    // ---- 지붕 — 단계별로 다르다
    match tier {
        2 => {
            gable_roof(m, cx, cz, yawf, hw * 1.02, hd * 1.02, top, 0.95, roof_col, wall);
        }
        3 | 4 => {
            gable_roof(m, cx, cz, yawf, hw * 1.05, hd * 1.02, top, 1.15, roof_col, wall);
            // 굴뚝(4단계)
            if tier >= 4 {
                m.block_rot(cx + r[0] * hw * 0.55 + f[0] * (-hd * 0.35), cz + r[2] * hw * 0.55 + f[2] * (-hd * 0.35), top + 0.25, top + 1.05, 0.14, 0.14, yawf, [0.72, 0.58, 0.50]);
                m.block_rot(cx + r[0] * hw * 0.55 + f[0] * (-hd * 0.35), cz + r[2] * hw * 0.55 + f[2] * (-hd * 0.35), top + 1.05, top + 1.13, 0.19, 0.19, yawf, [0.62, 0.50, 0.44]);
            }
        }
        5 | 6 => {
            // 1층 지붕은 테라스 — 난간과 파라솔
            let ty = y_base + fh;
            m.block_rot(cx, cz, ty, ty + 0.10, hw + 0.55, hd + 0.55, yawf, [0.90, 0.86, 0.76]);
            for k in 0..5 {
                let a = (k as f32 / 4.0 - 0.5) * (hw * 1.7);
                m.boxat(at(a, ty + 0.30, hd + 0.50), yawf, 0.035, 0.22, 0.035, [0.98, 0.96, 0.90]);
            }
            m.boxat(at(0.0, ty + 0.53, hd + 0.50), yawf, hw * 1.0, 0.04, 0.05, [0.98, 0.96, 0.90]);
            if tier >= 6 {
                // 파라솔
                let (pa, pb) = (hw * 0.62, hd + 0.42);
                m.tube(at(pa, ty + 0.10, pb), at(pa, ty + 0.95, pb), 0.03, 0.025, 6, [0.72, 0.62, 0.50]);
                let pc = at(pa, ty + 1.12, pb);
                m.cone(pc[0], pc[2], ty + 0.95, ty + 1.32, 0.62, 8, shade(owner, 0.85));
            }
            m.block_rot(cx, cz, top - 0.10, top + 0.06, hw * 0.96, hd * 0.96, yawf, shade(wall, 0.96));
            gable_roof(m, cx, cz, yawf, hw * 0.94, hd * 0.94, top + 0.06, 0.88, roof_col, wall);
        }
        _ => {
            gable_roof(m, cx, cz, yawf, hw * 1.05, hd * 1.0, top, 1.20, roof_col, wall);
            // 굴뚝
            m.block_rot(cx + r[0] * hw * 0.58 + f[0] * (-hd * 0.3), cz + r[2] * hw * 0.58 + f[2] * (-hd * 0.3), top + 0.20, top + 1.35, 0.15, 0.15, yawf, [0.70, 0.56, 0.48]);
            m.block_rot(cx + r[0] * hw * 0.58 + f[0] * (-hd * 0.3), cz + r[2] * hw * 0.58 + f[2] * (-hd * 0.3), top + 1.35, top + 1.44, 0.20, 0.20, yawf, [0.60, 0.48, 0.42]);
            // 다락 창
            m.boxat(at(0.0, top + 0.55, hd * 0.62), yawf, 0.26, 0.22, 0.04, [1.0, 0.90, 0.64]);
            m.boxat(at(0.0, top + 0.55, hd * 0.64), yawf, 0.30, 0.26, 0.02, [0.98, 0.96, 0.90]);
            if tier >= 9 {
                // 흰 기둥 다섯 — 현관 포치
                for k in 0..5 {
                    let a = (k as f32 / 4.0 - 0.5) * (hw * 1.75);
                    m.tube(at(a, y_base, hd + 0.80), at(a, y_base + 2.35, hd + 0.80), 0.075, 0.070, 8, [0.99, 0.98, 0.94]);
                    let cb = at(a, 0.0, hd + 0.80);
                    m.cylinder(cb[0], cb[2], y_base, y_base + 0.10, 0.11, 8, [0.94, 0.92, 0.88]);
                }
                m.block_rot(cx, cz, y_base + 2.35, y_base + 2.48, hw * 1.20, hd + 0.90, yawf, [0.94, 0.92, 0.88]);
            }
        }
    }

    // ---- 7단계부터: 앞마당 울타리
    if tier >= 7 {
        for k in -6..=6 {
            let a = k as f32 * 0.30;
            m.boxat(at(a, y_base + 0.30, hd + 1.65), yawf, 0.03, 0.20, 0.03, [0.99, 0.97, 0.92]);
        }
        m.boxat(at(0.0, y_base + 0.46, hd + 1.65), yawf, 1.95, 0.03, 0.035, [0.99, 0.97, 0.92]);
        m.boxat(at(0.0, y_base + 0.22, hd + 1.65), yawf, 1.95, 0.03, 0.035, [0.96, 0.94, 0.89]);
        // 정원 나무·꽃
        planter(m, at(-hw * 0.85, 0.10, hd + 1.1)[0], at(-hw * 0.85, 0.10, hd + 1.1)[2]);
        for k in 0..4 {
            let a = -0.9 + k as f32 * 0.6;
            m.sphere(at(a, 0.10, hd + 1.92), 0.05, 0.04, 0.05, 5, 3, [[1.0, 0.62, 0.70], [1.0, 0.84, 0.44], [0.80, 0.62, 0.94], [1.0, 0.96, 0.90]][k % 4]);
        }
    }

    // ---- 8단계부터: 양옆 날개방
    if tier >= 8 {
        for s in [-1.0f32, 1.0] {
            let wx = cx + r[0] * s * (hw + 0.75) + f[0] * (-hd * 0.15);
            let wz = cz + r[2] * s * (hw + 0.75) + f[2] * (-hd * 0.15);
            m.block_rot(wx, wz, y_base, y_base + fh * 0.95, 0.78, hd * 0.75, yawf, shade(wall, 0.98));
            m.block_rot(wx, wz, y_base + fh * 0.95, y_base + fh * 0.95 + 0.10, 0.86, hd * 0.82, yawf, shade(roof_col, 1.02));
            m.boxat(
                [wx + f[0] * (hd * 0.78 + 0.03), y_base + fh * 0.52, wz + f[2] * (hd * 0.78 + 0.03)],
                yawf,
                0.22,
                0.20,
                0.03,
                [0.98, 0.94, 0.86],
            );
        }
    }

    // ---- 10단계: 유리 탑과 경광등
    if tier >= 10 {
        let txc = cx + f[0] * (-hd * 1.15);
        let tzc = cz + f[2] * (-hd * 1.15);
        m.block_rot(txc, tzc, top, top + 2.30, 0.85, 0.85, yawf, [0.78, 0.86, 0.94]);
        for b in 0..4 {
            let y = top + 0.45 + b as f32 * 0.52;
            m.block_rot(txc, tzc, y, y + 0.06, 0.89, 0.89, yawf, [0.62, 0.86, 0.94]);
        }
        m.block_rot(txc, tzc, top + 2.30, top + 2.44, 0.92, 0.92, yawf, [0.94, 0.96, 0.98]);
        m.with_glow(1.0, |m| {
            m.sphere([txc, top + 2.60, tzc], 0.11, 0.11, 0.11, 6, 4, [1.0, 0.48, 0.48]);
        });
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
    // 차체 — 금속 도장(재질 = 금속: 또렷한 하이라이트·하늘 반사)
    let mat0 = m.mat;
    m.mat = MAT_METAL;
    m.boxat([pos[0], y + 0.26, pos[2]], yaw, wide, 0.16, len, base);
    // 지붕(캐빈)
    m.boxat([pos[0] - yaw.sin() * len * 0.18, y + 0.46, pos[2] + yaw.cos() * len * 0.18], yaw, wide * 0.82, 0.14, len * 0.42, [0.30, 0.34, 0.42]);
    // 앞유리 — 유리
    m.with_mat(MAT_GLASS, |m| {
        m.boxat([pos[0] - yaw.sin() * len * 0.62, y + 0.42, pos[2] + yaw.cos() * len * 0.62], yaw, wide * 0.78, 0.10, 0.05, [0.82, 0.90, 0.96]);
    });
    m.mat = mat0;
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

/// 가슴 LED 120상태 × 8프레임 점판 — 한 번만 계산해 둔다(63칸: 7줄 × 9칸).
fn chest_levels() -> &'static Vec<[u8; 63]> {
    static T: std::sync::OnceLock<Vec<[u8; 63]>> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let mut out = Vec::with_capacity(crate::states::STATE_COUNT * crate::chest::FRAMES);
        for id in 0..crate::states::STATE_COUNT {
            let e = id / crate::states::VARIANT_COUNT;
            let v = id % crate::states::VARIANT_COUNT;
            for f in crate::chest::frames(e, v) {
                let mut cell = [0u8; 63];
                for y in 0..crate::chest::H {
                    for x in 0..crate::chest::W {
                        cell[y * crate::chest::W + x] = f[y][x];
                    }
                }
                out.push(cell);
            }
        }
        out
    })
}

/// 눈 렌즈 안의 불빛 점 — 감정별 모양(웃음 ^·별·하트·물결…). 5×5.
fn eye_pattern(eye: &str) -> [&'static str; 5] {
    match eye {
        "happy_arc" | "crescent" => ["..#..", ".#.#.", "#...#", ".....", "....."],
        "closed" => [".....", ".....", "#####", ".....", "....."],
        "wink" => ["..#..", ".#.#.", "#...#", ".....", "..#.."],
        "wide" => ["..#..", ".#.#.", "#...#", ".#.#.", "..#.."],
        "half" => [".....", ".....", "#####", "#####", "#####"],
        "squint" => [".....", ".....", "####.", "..#..", "....."],
        "cross" => ["#...#", ".#.#.", "..#..", ".#.#.", "#...#"],
        "spiral" => ["##...", ".#.#.", ".#..#", ".#.#.", "##..."],
        "star" => ["..#..", "#####", ".###.", ".#.#.", "#...#"],
        "heart" => [".#.#.", "#####", "#####", ".###.", "..#.."],
        "tear" => [".###.", "#####", ".###.", "..#..", "..#.."],
        "dot" => [".....", "..#..", ".###.", "..#..", "....."],
        "sparkle" => ["..#..", "..#..", "#####", "..#..", "..#.."],
        // 둥근 눈 — 렌즈를 가득 채운 빛
        _ => [".###.", "#####", "#####", "#####", ".###."],
    }
}

/// 입 표시창 — 7×3 점으로 감정별 입 모양.
fn mouth_pattern(mouth: &str) -> [&'static str; 3] {
    match mouth {
        "smile" | "cat" => ["#.....#", ".#...#.", "..###.."],
        "open_smile" | "grin" | "munch" | "yawn" | "gasp" | "small_o" => [".#####.", "#######", ".#####."],
        "frown" | "pout" => ["..###..", ".#...#.", "#.....#"],
        "wavy" => [".#.#.#.", "#.#.#.#", "......."],
        "tongue" => [".#####.", "#######", "..###.."],
        "smirk" => [".......", ".#####.", "....#.."],
        _ => [".......", "#######", "......."],
    }
}

/// 로봇 — **원본 월-E 디자인 1:1**: 캐터필러 궤도·각진 메탈 섀시·리벳 볼트·
/// 2관절 집게 팔·9×7 가슴 LED·쌍안경 카메라 헤드·개성 안테나.
/// 로봇 — **원본 월-E 디자인 1:1**: 캐터필러 궤도·각진 메탈 섀시·리벳 볼트·
/// 2관절 집게 팔·9×7 가슴 LED·쌍안경 카메라 헤드·개성 안테나.
///
/// 표정과 LED 색은 지금 감정 상태(`p.state_id`)에서, 안테나 광신호는 대화 여부에서 온다.
pub fn robot(m: &mut Mesh, pos: [f32; 3], yaw: f32, p: &Pet, seated: bool, clock: f32, talking: bool) {
    let body = shade(rgb(p.color[0], p.color[1], p.color[2]), 0.54);
    let accent_raw = rgb(p.accent[0], p.accent[1], p.accent[2]);
    let accent = shade(accent_raw, 0.90);
    let st = crate::states::state(p.state_id as usize);
    let face = st.face;
    let emo = rgb(st.color[0], st.color[1], st.color[2]);
    let dark = [0.10, 0.10, 0.13];
    let glass = [0.04, 0.04, 0.07];
    let steel = [0.55, 0.55, 0.60];
    let led = [1.0, 0.82, 0.48];
    let f = [yaw.sin(), 0.0, -yaw.cos()];
    let r = [yaw.cos(), 0.0, yaw.sin()];
    // ---- 생동감 있는 몸짓 (v2.4.0)
    //
    // 예전 Three.js 판처럼 **폴짝 뛰기·팔 흔들기·고개 끄덕임/갸우뚱·안테나 빠른 점멸**을
    // GLES 3.0 메시로 되살렸다. 감정의 움직임 값(`st.motion`)이 그대로 몸짓의 세기가 된다.
    let bounce = st.motion.bounce.clamp(0.0, 1.0);
    let hop = if seated {
        0.0
    } else {
        let a = (clock * (3.0 + 2.2 * bounce) + p.id as f32 * 0.73).sin().max(0.0);
        a * a * 0.13 * bounce
    };
    let nod = (clock * (1.9 + 2.2 * bounce) + p.id as f32).sin() * (0.008 + 0.026 * bounce);
    let lean = (st.motion.tilt * PI / 180.0).sin() * 0.05
        + (clock * 1.1 + p.id as f32).sin() * 0.030;
    // 차에 타면 궤도를 숨기고 몸을 좌석 높이까지 내린다.
    let lift = if seated { -0.34 } else { 0.0 } + hop;
    let y0 = pos[1];
    let pulse = (clock * (2.2 + st.motion.bounce * 4.0)).sin() * 0.5 + 0.5;
    let px = |a: f32, b: f32| -> f32 { pos[0] + r[0] * a + f[0] * b };
    let pz = |a: f32, b: f32| -> f32 { pos[2] + r[2] * a + f[2] * b };
    let at = |a: f32, y: f32, b: f32| -> [f32; 3] { [px(a, b), y0 + y + lift, pz(a, b)] };
    // 머리·눈·안테나는 목을 축으로 기운다 — 갸우뚱(lean)과 끄덕임(nod).
    let hat = |a: f32, y: f32, b: f32| -> [f32; 3] {
        let dy = (y - 0.78).clamp(-0.05, 0.50);
        at(a + lean * dy * 2.2, y + nod, b)
    };

    let pen = m.glow;
    // 금속이 그늘에서도 색을 잃지 않게 아주 약한 자기빛
    m.glow = 0.10;
    // 로봇 몸은 금속 — 재질을 금속으로 걸고, 함수를 나갈 때 원래대로 돌린다.
    let mat0 = m.mat;
    m.mat = MAT_METAL;

    // ---- 캐터필러 궤도 2개 (차에 타면 접는다)
    if !seated {
        for s in [-1.0f32, 1.0] {
            let cx = s * 0.29;
            m.boxat(at(cx, 0.13, 0.0), yaw, 0.125, 0.11, 0.27, dark);
            // 상단 이빨 띠
            m.boxat(at(cx, 0.205, 0.0), yaw, 0.132, 0.032, 0.24, shade(accent_raw, 0.62));
            // 앞뒤 이빨
            for z in [-1.0f32, 1.0] {
                m.boxat(at(cx, 0.072, z * 0.245), yaw, 0.10, 0.045, 0.03, shade(dark, 1.7));
            }
            // 바퀴 — 검은 고무 + 바깥 주황/컬러 휠 캡 + 빛나는 허브
            for z in [-1.0f32, 1.0] {
                m.tube(at(cx, 0.115, z * 0.16), at(cx + s * 0.125, 0.115, z * 0.16), 0.080, 0.075, 10, dark);
                m.tube(at(cx + s * 0.120, 0.115, z * 0.16), at(cx + s * 0.152, 0.115, z * 0.16), 0.066, 0.052, 10, accent);
                m.with_glow(0.85, |m| {
                    m.tube(at(cx + s * 0.148, 0.115, z * 0.16), at(cx + s * 0.162, 0.115, z * 0.16), 0.028, 0.024, 8, led);
                });
            }
            // 궤도 앞뒤 마감(어두운 금속)
            m.boxat(at(cx, 0.04, 0.27), yaw, 0.105, 0.035, 0.015, shade(steel, 0.55));
        }
    }

    // ---- 각진 메탈 섀시
    m.boxat(at(0.0, 0.46, 0.0), yaw, 0.32, 0.19, 0.21, body);
    // 아래 범퍼
    m.boxat(at(0.0, 0.255, 0.0), yaw, 0.31, 0.038, 0.20, accent);
    // 어깨 고리(칼라)
    m.boxat(at(0.0, 0.71, 0.0), yaw, 0.25, 0.05, 0.17, dark);
    // 윗판
    m.boxat(at(0.0, 0.665, 0.0), yaw, 0.25, 0.018, 0.16, accent);
    // 앞판 네 귀퉁이 작은 리벳 볼트
    for sx in [-1.0f32, 1.0] {
        for sy in [0.33f32, 0.61] {
            m.sphere(at(sx * 0.27, sy, 0.212), 0.018, 0.018, 0.018, 5, 3, [0.42, 0.35, 0.32]);
        }
    }
    // 옆면 배기구·손잡이
    for s in [-1.0f32, 1.0] {
        m.boxat(at(s * 0.322, 0.52, -0.02), yaw, 0.012, 0.06, 0.10, shade(body, 0.72));
        for k in 0..3 {
            m.boxat(at(s * 0.331, 0.44 + k as f32 * 0.06, -0.02), yaw, 0.008, 0.012, 0.085, steel);
        }
    }

    // ---- 가슴 큰 어두운 LED 패널 + 감정별 9×7 도트 매트릭스
    m.boxat(at(0.0, 0.50, 0.215), yaw, 0.19, 0.17, 0.010, shade(accent, 0.55));
    m.boxat(at(0.0, 0.50, 0.222), yaw, 0.18, 0.16, 0.020, glass);
    let id = (p.state_id as usize) % crate::states::STATE_COUNT;
    let e = id / crate::states::VARIANT_COUNT;
    let v = id % crate::states::VARIANT_COUNT;
    let rate = crate::chest::fps(e, v) * (0.85 + 0.3 * p.confidence.clamp(0.0, 1.0));
    let fr = ((clock * rate) as usize) % crate::chest::FRAMES;
    let levels = &chest_levels()[id * crate::chest::FRAMES + fr];
    let gw = 0.0332;
    for y in 0..crate::chest::H {
        for x in 0..crate::chest::W {
            let lv = levels[y * crate::chest::W + x];
            let ox = (x as f32 - 4.0) * gw;
            let oy = (3.0 - y as f32) * gw;
            if lv == 0 {
                continue;
            }
            let b = 0.34 + 0.66 * (lv as f32 / 9.0);
            let c = [
                (emo[0] * 0.30 + led[0] * 0.70) * b,
                (emo[1] * 0.30 + led[1] * 0.70) * b,
                (emo[2] * 0.30 + led[2] * 0.70) * b,
            ];
            m.with_glow(1.0, |m| {
                m.boxat(at(ox, 0.50 + oy, 0.2415), yaw, 0.0115, 0.0115, 0.005, c);
            });
        }
    }

    // ---- 입 표시창 — 작은 7×3 점으로 감정별 입 모양
    let mouth = mouth_pattern(face.mouth);
    for (row, line) in mouth.iter().enumerate() {
        for (col, ch) in line.chars().enumerate() {
            if ch != '#' {
                continue;
            }
            let c = if face.mouth == "tongue" || face.mouth == "munch" {
                [0.95, 0.42, 0.44]
            } else {
                emo
            };
            m.with_glow(1.0, |m| {
                m.boxat(at((col as f32 - 3.0) * 0.030, 0.322 - row as f32 * 0.021, 0.244), yaw, 0.011, 0.009, 0.005, c);
            });
        }
    }

    // ---- 2관절 집게 팔 2개 — 대화·기쁨엔 팔을 들어 흔든다.
    let waving = talking || matches!(st.face.effect, "heart" | "note" | "sparkle" | "star");
    for s in [-1.0f32, 1.0] {
        let (swing, raise) = if waving && !seated {
            ((clock * 4.6 + s * 0.9 + p.id as f32).sin() * 0.085, 0.055)
        } else {
            ((clock * 1.6 + s).sin() * 0.018 * (0.4 + st.motion.bounce), 0.0)
        };
        let sx = s * 0.375;
        // 어깨 관절
        m.tube(at(sx - s * 0.05, 0.60 + raise, 0.0), at(sx + s * 0.045, 0.60 + raise, 0.0), 0.052, 0.052, 10, dark);
        // 위팔
        m.boxat(at(sx, 0.49 + swing + raise, 0.0), yaw, 0.050, 0.105, 0.058, body);
        // 팔꿈치
        m.sphere(at(sx, 0.37 + swing + raise, 0.0), 0.047, 0.047, 0.047, 6, 4, dark);
        // 아래팔
        m.boxat(at(sx, 0.27 + swing + raise, 0.0), yaw, 0.044, 0.095, 0.048, body);
        // 집게 두 손가락
        for t in [-1.0f32, 1.0] {
            m.tube(
                at(sx + t * 0.018, 0.19 + swing + raise, 0.0),
                at(sx + t * 0.062, 0.105 + swing + raise, 0.0),
                0.014,
                0.011,
                6,
                dark,
            );
        }
        // 손목 광
        m.with_glow(0.9, |m| {
            m.sphere(at(sx, 0.20 + swing + raise, 0.0), 0.020, 0.020, 0.020, 5, 3, led);
        });
    }

    // ---- 목 + 쌍안경 카메라 헤드 (고개는 hat — 끄덕임·갸우뚱)
    m.tube(at(0.0, 0.775, 0.0), hat(0.0, 0.865, 0.0), 0.065, 0.055, 10, dark);
    let hy = 0.93;
    m.boxat(hat(0.0, hy, 0.0), yaw, 0.28, 0.14, 0.14, shade(body, 1.04));
    // 이마 액센트 띠
    m.boxat(hat(0.0, hy + 0.138, 0.0), yaw, 0.24, 0.012, 0.13, shade(accent, 0.95));
    m.boxat(hat(0.0, hy + 0.15, 0.10), yaw, 0.25, 0.026, 0.026, accent);
    // 헤드 옆 볼트
    for s in [-1.0f32, 1.0] {
        m.sphere(hat(s * 0.285, hy, 0.02), 0.022, 0.022, 0.022, 5, 3, steel);
    }
    // 눈 — 둥근 테두리 안의 빛나는 LED 점판
    let pat = eye_pattern(face.eye);
    let cell = 0.031;
    let eye_col = [
        led[0] * 0.68 + emo[0] * 0.32,
        led[1] * 0.68 + emo[1] * 0.32,
        led[2] * 0.68 + emo[2] * 0.32,
    ];
    for s in [-1.0f32, 1.0] {
        let ex = s * 0.115;
        m.tube(hat(ex, hy, 0.10), hat(ex, hy, 0.185), 0.092, 0.086, 12, dark);
        m.torus(hat(ex, hy, 0.196), f, 0.088, 0.014, 14, 5, accent);
        m.disc_n(hat(ex, hy, 0.190), f, 0.080, 14, glass);
        for (row, line) in pat.iter().enumerate() {
            for (col, ch) in line.chars().enumerate() {
                if ch != '#' {
                    continue;
                }
                let ox = (col as f32 - 2.0) * cell;
                let oy = (2.0 - row as f32) * cell;
                m.with_glow(1.0, |m| {
                    m.boxat(hat(ex + ox, hy + oy, 0.196), yaw, cell * 0.44, cell * 0.44, 0.006, eye_col);
                });
            }
        }
        // 유리 반짝임
        m.with_glow(1.0, |m| {
            m.sphere(hat(ex - 0.028, hy + 0.030, 0.202), 0.011, 0.011, 0.011, 4, 3, [1.0, 1.0, 1.0]);
        });
    }

    // ---- 개성 안테나 4종 (대화 중이면 빠르게 깜빡이고, 들뜬 기분이면 더 빠르다)
    let blink = if talking {
        if pulse > 0.45 {
            1.0
        } else {
            0.2
        }
    } else if bounce > 0.70 {
        if (clock * 9.0 + p.id as f32 * 1.7).sin() > 0.0 {
            1.0
        } else {
            0.22
        }
    } else {
        0.45 + 0.45 * pulse
    };
    let tip_col = if talking { [0.55, 1.0, 0.85] } else { led };
    let top = hy + 0.14;
    match p.id % 4 {
        0 => {
            m.tube(hat(0.0, top, -0.02), hat(0.0, top + 0.24, -0.02), 0.011, 0.009, 6, dark);
            m.with_glow(blink, |m| m.sphere(hat(0.0, top + 0.26, -0.02), 0.028, 0.028, 0.028, 6, 4, tip_col));
        }
        1 => {
            for s in [-1.0f32, 1.0] {
                m.tube(hat(s * 0.09, top - 0.02, 0.0), hat(s * 0.13, top + 0.16, 0.0), 0.009, 0.007, 6, dark);
                m.with_glow(blink, |m| m.sphere(hat(s * 0.135, top + 0.18, 0.0), 0.024, 0.024, 0.024, 5, 3, tip_col));
            }
        }
        2 => {
            m.tube(hat(0.0, top, -0.03), hat(0.0, top + 0.18, -0.03), 0.011, 0.009, 6, dark);
            m.disc_n(hat(0.0, top + 0.21, -0.02), [f[0] * 0.5, 0.86, f[2] * 0.5], 0.095, 12, shade(accent, 1.1));
            m.with_glow(blink, |m| m.sphere(hat(0.0, top + 0.20, 0.06), 0.026, 0.026, 0.026, 5, 3, tip_col));
        }
        _ => {
            m.tube(hat(0.0, top, -0.02), hat(0.0, top + 0.13, -0.02), 0.012, 0.012, 6, dark);
            m.with_glow(blink, |m| m.sphere(hat(0.0, top + 0.18, -0.02), 0.046, 0.046, 0.046, 6, 4, tip_col));
        }
    }

    m.glow = pen;
    m.mat = mat0;
}

// ============================================================ 건물 · 3D 실내 (v2.4.0)
//
// 사용자 요청(2026-12-08): "건물들을 클릭하면 안에다 들어갈 수 있도록 하고".
// 마을의 건물을 탭하면 그 건물의 **지붕과 앞벽을 걷어 낸 실내**로 카메라가 들어가고,
// 안에 있는 로봇·가구·기계를 둘러보다가 [✕ 건물 나가기] 로 마을에 돌아온다.

/// 어떤 건물인가 — 실내 도면·정보 문구를 고르는 표.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildingKind {
    /// 마을 보금자리 10채 (0..10)
    Home(usize),
    /// 남쪽 신규 주거 단지 5채 (0..5)
    District(usize),
    Garage,
    RepairShop,
    Factory,
    Bank,
    /// 상가 6칸 (layout::SHOPS 순서)
    Shop(usize),
    /// 놀이공원 매표소
    Ticket,
}

/// 탭으로 고를 수 있는 건물 하나 — 정면 방향(yaw) 기준의 상자.
///
/// `hx` 는 옆(오른쪽), `hz` 는 앞뒤(깊이), `top` 은 지붕 높이다.
/// 정면 방향은 `f = (sin yaw, 0, -cos yaw)` — 집·차고·상가 메시가 쓰는 것과 같은 식이다.
#[derive(Clone, Copy, Debug)]
pub struct Building {
    pub kind: BuildingKind,
    pub cx: f32,
    pub cz: f32,
    pub hx: f32,
    pub hz: f32,
    pub yaw: f32,
    pub top: f32,
}

/// 실내 시점의 기준값 — 카메라가 건물 밖에서 안을 들여다보는 자리.
#[derive(Clone, Copy, Debug)]
pub struct InteriorCam {
    /// scene::buildings() 순서의 건물 번호
    pub index: usize,
    /// 실내 시점의 기준 방향(이 각에서 ±만큼만 돌 수 있다)
    pub yaw0: f32,
    /// 방 가운데
    pub center: [f32; 3],
    /// 방 반폭(옆, 깊이) — 두 손가락 이동 한계
    pub half: (f32, f32),
    /// 확대 한계
    pub zoom: (f32, f32),
}

/// 실내에 세워 둔 로봇 — 이름표·말풍선·탭 고르기가 이 자리를 쓴다.
#[derive(Clone, Copy, Debug)]
pub struct Inside {
    pub pet: usize,
    pub pos: [f32; 3],
    pub yaw: f32,
}

impl Building {
    pub fn front(&self) -> [f32; 3] {
        [self.yaw.sin(), 0.0, -self.yaw.cos()]
    }

    pub fn right(&self) -> [f32; 3] {
        [self.yaw.cos(), 0.0, self.yaw.sin()]
    }

    /// 건물 좌표(옆 a, 높이 y, 앞 b) → 월드 좌표.
    pub fn at(&self, a: f32, y: f32, b: f32) -> [f32; 3] {
        let r = self.right();
        let f = self.front();
        [self.cx + r[0] * a + f[0] * b, y, self.cz + r[2] * a + f[2] * b]
    }

    /// 이 건물을 정면에서 다 담는 카메라 거리 — 세로 화면이라 **폭**에 맞춘다.
    ///
    /// 세로 화면(가로/세로 ≈ 0.56)에서 가로 반시야는 약 0.298·거리라, 방 폭 `2·hx` 에
    /// 여유를 더한 만큼 물러선다. 큰 건물(공장)은 너무 멀어지지 않게 16 에서 끊는다.
    pub fn view_dist(&self) -> f32 {
        (self.hx * 2.92 + 1.05).min(16.0)
    }

    pub fn wall_height(&self) -> f32 {
        match self.kind {
            BuildingKind::Home(_) | BuildingKind::District(_) => 2.30,
            BuildingKind::Shop(_) => 2.20,
            BuildingKind::Ticket => 1.90,
            BuildingKind::Bank => 2.60,
            BuildingKind::Factory => 3.10,
            _ => 3.00,
        }
    }
}

fn house_top(tier: u8) -> f32 {
    let (floors, fh) = match tier.clamp(1, 10) {
        1 => (0usize, 0.0f32),
        2 => (1, 1.80),
        3 | 4 => (1, 2.10),
        5 | 6 => (2, 1.62),
        7 | 8 => (3, 1.52),
        _ => (4, 1.52),
    };
    if floors == 0 {
        1.90
    } else {
        0.16 + floors as f32 * fh + 1.25
    }
}

/// 탭으로 고를 수 있는 건물 전부 — 집 10 · 단지 5 · 차고·수리소·공장·은행·상가 6 · 매표소.
pub fn buildings(w: &World) -> Vec<Building> {
    let mut v = Vec::with_capacity(crate::world::PET_COUNT + layout::DISTRICT_COUNT + layout::SHOP_COUNT + 5);
    for i in 0..crate::world::PET_COUNT {
        let (cx, cz) = layout::house_center(i);
        let tier = w.pets.get(i).map(|p| p.wallet.house.clamp(1, 10)).unwrap_or(1);
        v.push(Building {
            kind: BuildingKind::Home(i),
            cx,
            cz,
            hx: layout::HOUSE_HALF_W * 1.10,
            hz: layout::HOUSE_HALF_D * 1.45,
            yaw: -layout::home_angle(i),
            top: house_top(tier),
        });
    }
    for k in 0..layout::DISTRICT_COUNT {
        let (cx, cz) = layout::district_center(k);
        v.push(Building {
            kind: BuildingKind::District(k),
            cx,
            cz,
            hx: layout::DISTRICT_HALF_W * 1.08,
            hz: layout::DISTRICT_HALF_D * 1.40,
            yaw: 0.0,
            top: 2.75,
        });
    }
    // 차고·수리소 — 정면이 -x (문이 서쪽으로 열려 있다).
    v.push(Building {
        kind: BuildingKind::Garage,
        cx: layout::GARAGE_CX,
        cz: layout::GARAGE_CZ,
        hx: layout::GARAGE_HALF_W,
        hz: layout::GARAGE_HALF_D,
        yaw: -PI * 0.5,
        top: 3.6,
    });
    v.push(Building {
        kind: BuildingKind::RepairShop,
        cx: layout::SHOP_CX,
        cz: layout::SHOP_CZ,
        hx: layout::SHOP_W,
        hz: layout::SHOP_D,
        yaw: -PI * 0.5,
        top: 3.95,
    });
    // 공장 — 정문이 +z.
    v.push(Building {
        kind: BuildingKind::Factory,
        cx: layout::FACTORY_CX,
        cz: layout::FACTORY_CZ,
        hx: layout::FACTORY_HALF_W,
        hz: layout::FACTORY_HALF_D,
        yaw: PI,
        top: 3.7,
    });
    // 은행 — 정문이 -z.
    v.push(Building {
        kind: BuildingKind::Bank,
        cx: layout::BANK_CX,
        cz: layout::BANK_CZ,
        hx: layout::BANK_HALF_W,
        hz: layout::BANK_HALF_D,
        yaw: 0.0,
        top: 4.1,
    });
    for sp in layout::SHOPS.iter() {
        let (cx, cz) = layout::shop_center(sp.id);
        v.push(Building {
            kind: BuildingKind::Shop(sp.id),
            cx,
            cz,
            hx: layout::SHOP_HALF_W,
            hz: layout::SHOP_HALF_D,
            yaw: -PI * 0.5,
            top: 2.75,
        });
    }
    v.push(Building {
        kind: BuildingKind::Ticket,
        cx: layout::AMUSE_TICKET.0,
        cz: layout::AMUSE_TICKET.1,
        hx: 0.95,
        hz: 1.25,
        yaw: -PI * 0.5,
        top: 3.0,
    });
    v
}

impl Building {
    /// 건물 이름 — 화면 위 막대에 그대로 쓴다.
    pub fn name(&self, w: &World) -> String {
        match self.kind {
            BuildingKind::Home(i) => format!("{}의 집", w.pets.get(i).map(|p| p.name).unwrap_or("로봇")),
            BuildingKind::District(k) => format!(
                "{}의 집",
                w.pets.get(crate::world::PET_COUNT + k).map(|p| p.name).unwrap_or("이웃")
            ),
            BuildingKind::Garage => "차고 · 자동차 판매".to_string(),
            BuildingKind::RepairShop => "수리소 · 튜닝샵".to_string(),
            BuildingKind::Factory => "협동조합 공장".to_string(),
            BuildingKind::Bank => "마을 은행".to_string(),
            BuildingKind::Shop(k) => layout::SHOPS
                .get(k)
                .map(|s| s.name.to_string())
                .unwrap_or_else(|| "상가".to_string()),
            BuildingKind::Ticket => "놀이공원 매표소".to_string(),
        }
    }

    /// 이 건물의 주인(로봇 번호).
    pub fn owner(&self) -> Option<usize> {
        match self.kind {
            BuildingKind::Home(i) => Some(i),
            BuildingKind::District(k) => Some(crate::world::PET_COUNT + k),
            _ => None,
        }
    }

    /// 화면 막대에 띄울 정보 — `key=value` 줄들(자바가 그대로 읽는다).
    pub fn info(&self, w: &World) -> String {
        let mut out = String::new();
        out.push_str("name=");
        out.push_str(&self.name(w));
        out.push('\n');
        let owner = self.owner().and_then(|i| w.pets.get(i));
        if let Some(p) = owner {
            out.push_str("owner=");
            out.push_str(p.name);
            out.push('\n');
        }
        let (tier, detail, state) = match self.kind {
            BuildingKind::Home(i) | BuildingKind::District(i) => {
                let id = if let BuildingKind::District(k) = self.kind { crate::world::PET_COUNT + k } else { i };
                let p = w.pets.get(id);
                let tier = p.map(|p| p.wallet.house.clamp(1, 10)).unwrap_or(1);
                let mut d = String::from("침대 · 화분");
                if tier >= 2 {
                    d.push_str(" · 책상");
                }
                if tier >= 3 {
                    d.push_str(" · 책장");
                }
                if tier >= 5 {
                    d.push_str(" · 2층 다락");
                }
                if tier >= 7 {
                    d.push_str(" · 옥상 정원");
                }
                if tier >= 9 {
                    d.push_str(" · 유리 탑");
                }
                let st = p
                    .map(|p| if p.at_home { "지금 집에서 쉬는 중".to_string() } else { format!("지금 {}", p.mode.label()) })
                    .unwrap_or_else(|| "아직 비어 있음".to_string());
                (tier, d, st)
            }
            BuildingKind::Garage => (
                w.pets.iter().map(|p| p.wallet.car).max().unwrap_or(0) as u8,
                "정비 리프트 · 공구대 · 주차 6칸".to_string(),
                format!("지금까지 판 차 {}대", w.cars_sold),
            ),
            BuildingKind::RepairShop => (
                0,
                "리프트 · 공구 벽 · 오일 드럼".to_string(),
                format!("맡은 정비 {}회 · 모터·타이어·튜닝", w.tunes_done),
            ),
            BuildingKind::Factory => (
                0,
                "컨베이어 · 기계 3대 · 창고".to_string(),
                format!("공장 금고 {}", won(w.factory_vault)),
            ),
            BuildingKind::Bank => (
                0,
                "창구 2개 · 금고 · 대기 줄".to_string(),
                format!("은행 자기자본 {}", won(w.bank_capital)),
            ),
            BuildingKind::Shop(k) => (
                0,
                layout::SHOPS.get(k).map(|s| s.name.to_string()).unwrap_or_default(),
                format!("이 가게 매출 {}", won(w.shop_books.get(k).map(|b| b.revenue).unwrap_or(0))),
            ),
            BuildingKind::Ticket => (
                0,
                "매표 창구 · 줄 난간 · 입구 아치".to_string(),
                format!("놀이공원 방문 {}명", w.park_visits),
            ),
        };
        if tier > 0 && matches!(self.kind, BuildingKind::Home(_) | BuildingKind::District(_)) {
            out.push_str(&format!("tier={tier}\n"));
        }
        out.push_str("detail=");
        out.push_str(&detail);
        out.push('\n');
        out.push_str("state=");
        out.push_str(&state);
        out.push('\n');
        out
    }
}

fn won(v: i64) -> String {
    crate::econ::short_money(v)
}

/// 실내에 세울 로봇들 — 그 건물에 실제로 있거나, 그 건물의 주인.
fn inside_pets(w: &World, b: &Building) -> Vec<usize> {
    let mut v: Vec<usize> = Vec::new();
    let d2 = |p: &Pet| {
        let dx = p.pos[0] - b.cx;
        let dz = p.pos[2] - b.cz;
        dx * dx + dz * dz
    };
    match b.kind {
        BuildingKind::Home(i) => {
            if i < w.pets.len() {
                v.push(i);
            }
        }
        BuildingKind::District(k) => {
            let i = crate::world::PET_COUNT + k;
            if i < w.pets.len() {
                v.push(i);
            }
        }
        BuildingKind::Garage => {
            for p in w.pets.iter() {
                if matches!(p.mode, Mode::Garage | Mode::ToGarage) {
                    v.push(p.id);
                }
            }
        }
        BuildingKind::RepairShop => {
            for p in w.pets.iter() {
                if matches!(p.mode, Mode::Tune | Mode::ToTune) {
                    v.push(p.id);
                }
            }
        }
        BuildingKind::Factory => {
            for p in w.pets.iter() {
                if matches!(p.mode, Mode::Job(3) | Mode::ToJob(3)) {
                    v.push(p.id);
                }
            }
        }
        BuildingKind::Bank => {
            // 은행장(금술)은 창구 뒤에, 손님은 줄에.
            if crate::world::BANKER < w.pets.len() {
                v.push(crate::world::BANKER);
            }
            for p in w.pets.iter() {
                if matches!(p.mode, Mode::Bank | Mode::ToBank) {
                    v.push(p.id);
                }
            }
        }
        BuildingKind::Shop(_) => {
            // 상인(장돌)은 늘 계산대에 서 있고, 손님 로봇은 이 가게 앞에 있으면 함께 보인다.
            if crate::world::MERCHANT < w.pets.len() {
                v.push(crate::world::MERCHANT);
            }
            for p in w.pets.iter() {
                if matches!(p.mode, Mode::Shop | Mode::ToShop) && d2(p) < 5.0 * 5.0 {
                    v.push(p.id);
                }
            }
        }
        BuildingKind::Ticket => {
            if crate::world::MERCHANT < w.pets.len() {
                v.push(crate::world::MERCHANT);
            }
            for p in w.pets.iter() {
                if p.mode == Mode::Park && d2(p) < 4.0 * 4.0 {
                    v.push(p.id);
                }
            }
        }
    }
    v.truncate(6);
    v
}

/// 실내 매시 — 지붕과 앞벽을 걷어 낸 방 + 가구/기계 + 그 안의 로봇.
///
/// 좌표는 **건물이 실제로 서 있는 자리**를 그대로 쓴다(집·차고가 있는 곳에서 지붕만 벗긴 셈).
/// 그래서 해 그림자·색이 마을과 같고, 안에 서 있는 로봇도 같은 규칙으로 그린다.
pub fn interior_into(w: &World, b: &Building, clock: f32, m: &mut Mesh, inside: &mut Vec<Inside>) {
    *inside = Vec::new();
    m.v.clear();
    m.glow = 0.0;
    m.mat = MAT_MATTE;
    let h = b.wall_height();

    // ---- 방 바깥 마당 — 창밖/문밖이 뻥 뚫리지 않게 잔디를 깐다.
    m.boxat(b.at(0.0, -0.10, 0.0), b.yaw, b.hx + 3.4, 0.10, b.hz + 3.4, GRASS_DARK);
    // 현관 앞 길
    m.boxat(b.at(0.0, 0.012, b.hz + 1.5), b.yaw, 0.5, 0.02, 1.5, [0.86, 0.83, 0.76]);

    match b.kind {
        BuildingKind::Home(_) | BuildingKind::District(_) => {
            let owner = match b.kind {
                BuildingKind::District(k) => crate::world::PET_COUNT + k,
                BuildingKind::Home(i) => i,
                _ => 0,
            };
            let tier = w.pets.get(owner).map(|p| p.wallet.house.clamp(1, 10)).unwrap_or(1);
            home_room(m, b, tier, h);
            let spots = [(-0.28f32, 0.16f32), (0.14, 0.34), (0.46, 0.28), (-0.46, 0.34), (0.0, 0.0)];
            place_inside(w, b, clock, m, inside, &spots, 0);
        }
        BuildingKind::Garage => {
            garage_room(w, b, clock, m);
            let spots = [(-0.10f32, 0.36f32), (0.52, 0.18), (-0.55, 0.30), (0.20, 0.02), (0.0, 0.0)];
            place_inside(w, b, clock, m, inside, &spots, 0);
        }
        BuildingKind::RepairShop => {
            repair_room(w, b, clock, m);
            let spots = [(0.46f32, 0.30f32), (-0.40, 0.24), (0.10, 0.10), (-0.20, -0.20), (0.0, 0.0)];
            place_inside(w, b, clock, m, inside, &spots, 0);
        }
        BuildingKind::Factory => {
            factory_room(w, b, clock, m);
            let spots = [(-0.55f32, 0.40f32), (0.0, 0.44), (0.55, 0.40), (-0.30, 0.12), (0.34, 0.12)];
            place_inside(w, b, clock, m, inside, &spots, 0);
        }
        BuildingKind::Bank => {
            bank_room(w, b, clock, m);
            let spots = [(0.28f32, -0.70f32), (0.0, 0.34), (-0.42, 0.40), (0.52, 0.40), (0.0, 0.0)];
            place_inside(w, b, clock, m, inside, &spots, 0);
        }
        BuildingKind::Shop(k) => {
            shop_room(w, b, clock, m, k);
            let spots = [(-0.06f32, -0.60f32), (0.34, 0.42), (-0.36, 0.44), (0.52, 0.22), (0.0, 0.0)];
            place_inside(w, b, clock, m, inside, &spots, 0);
        }
        BuildingKind::Ticket => {
            ticket_room(w, b, clock, m);
            let spots = [(-0.10f32, -0.52f32), (0.34, 0.52), (0.0, 0.0), (0.0, 0.0), (0.0, 0.0)];
            place_inside(w, b, clock, m, inside, &spots, 0);
        }
    }
}

/// 안에 세울 로봇 배치 + 머리 위 감정 아이콘·신호 구슬.
fn place_inside(
    w: &World,
    b: &Building,
    clock: f32,
    m: &mut Mesh,
    inside: &mut Vec<Inside>,
    spots: &[(f32, f32); 5],
    _face: u8,
) {
    let ids = inside_pets(w, b);
    let mut placed: Vec<[f32; 3]> = Vec::with_capacity(ids.len());
    for (j, &id) in ids.iter().enumerate() {
        let Some(p) = w.pets.get(id) else { continue };
        let (fa, fb) = spots[j % spots.len()];
        let pos = b.at(fa * b.hx * 0.72, 0.03, fb * b.hz * 0.72);
        // 첫 로봇은 문 쪽을, 나머지는 먼저 온 로봇을 바라본다.
        let yaw = if let Some(first) = placed.first() {
            (first[0] - pos[0]).atan2(-(first[2] - pos[2]))
        } else {
            b.yaw
        };
        let talking = w.talking(id);
        robot(m, pos, yaw, p, false, clock, talking);
        placed.push(pos);
        inside.push(Inside { pet: id, pos, yaw });
    }
    // ---- 머리 위 3D 감정 아이콘 — 실내에서도 둥실 뜬다.
    for (j, ins) in inside.iter().enumerate() {
        let Some(p) = w.pets.get(ins.pet) else { continue };
        let st = crate::states::state(p.state_id as usize);
        let emo = rgb(st.color[0], st.color[1], st.color[2]);
        let top = [ins.pos[0], ins.pos[1] + 1.26, ins.pos[2]];
        let phase = j as f32 * 1.3;
        emotion_into(m, 1.0, st.face.effect, top, 0.20, clock * (1.1 + st.motion.spin), phase, emo);
    }
    // ---- 로봇끼리 신호 대화 중이면 안테나 사이로 빛 구슬이 난다.
    for t in w.talks.iter() {
        let (Some(a), Some(bb)) = (
            inside.iter().find(|i| i.pet == t.from),
            inside.iter().find(|i| i.pet == t.to),
        ) else {
            continue;
        };
        let pa = [a.pos[0], a.pos[1] + 1.34, a.pos[2]];
        let pb = [bb.pos[0], bb.pos[1] + 1.34, bb.pos[2]];
        signal_orbs(m, pa, pb, clock, t.started, t.until);
    }
}

/// 방 껍데기 — 바닥·뒤벽·옆벽, 앞벽은 기둥과 상인방만 남겨 안이 훤히 보이게.
fn room_shell(m: &mut Mesh, b: &Building, floor: Col, wall: Col, h: f32, door_half: f32) {
    // 실내는 해가 벽에 가려 어두워지므로 아주 약한 자기빛을 더한다(안이 훤히 보이게).
    m.glow = (m.glow + 0.11).min(1.0);
    // 바닥 — 안쪽 결이 보이도록 두 겹
    m.boxat(b.at(0.0, -0.02, 0.0), b.yaw, b.hx + 0.02, 0.06, b.hz + 0.02, floor);
    m.boxat(b.at(0.0, 0.05, 0.0), b.yaw, b.hx - 0.10, 0.02, b.hz - 0.10, shade(floor, 1.06));
    // 뒤벽
    m.boxat(b.at(0.0, h * 0.5, -b.hz - 0.08), b.yaw, b.hx + 0.14, h * 0.5, 0.10, wall);
    // 옆벽 두 장
    for s in [-1.0f32, 1.0] {
        m.boxat(b.at(s * (b.hx + 0.08), h * 0.5, 0.0), b.yaw, 0.10, h * 0.5, b.hz, shade(wall, 0.96));
    }
    // 앞벽은 **통째로 걷어 낸다** — 인형의 집처럼 들여다보는 시점이라 문틀도 두지 않는다.
    // (앞쪽 모서리 기둥만 얇게 남겨 방의 윤곽을 잡아 준다.)
    let t = (b.hx * 0.06).clamp(0.03, 0.14);
    for s in [-1.0f32, 1.0] {
        m.boxat(
            b.at(s * (b.hx + 0.06 - t), h * 0.5, b.hz + 0.05),
            b.yaw,
            t,
            h * 0.5,
            0.09,
            shade(wall, 0.92),
        );
    }
    // 걸레받이(아래 띠)
    m.boxat(b.at(0.0, 0.10, -b.hz + 0.03), b.yaw, b.hx, 0.10, 0.04, shade(wall, 0.80));
    // 문턱 — 바닥 앞자락
    m.boxat(b.at(0.0, 0.03, b.hz + 0.04), b.yaw, door_half, 0.03, 0.10, shade(floor, 0.86));
    m.glow = (m.glow - 0.11).max(0.0);
}

/// 벽에 난 창 — 따뜻한 불빛이 새어 나오는 유리.
fn room_window(m: &mut Mesh, b: &Building, a: f32, y: f32, hw: f32, hh: f32, back: bool) {
    let side = if back { -1.0 } else { 1.0 };
    let dep = if back { -b.hz - 0.02 } else { b.hz + 0.02 };
    m.boxat(b.at(a, y, dep), b.yaw, hw + 0.07, hh + 0.07, 0.05, [0.97, 0.95, 0.90]);
    m.with_glow(0.55, |m| {
        m.boxat(b.at(a, y, dep + side * 0.02), b.yaw, hw, hh, 0.03, [0.80, 0.90, 0.98]);
    });
    // 창틀 십자
    m.boxat(b.at(a, y, dep + side * 0.04), b.yaw, 0.02, hh, 0.02, [0.99, 0.98, 0.94]);
    m.boxat(b.at(a, y, dep + side * 0.04), b.yaw, hw, 0.02, 0.02, [0.99, 0.98, 0.94]);
}

/// 집 안 — 침대·책상·책장·화분·러그·스탠드. 단계가 높을수록 살림이 늘어난다.
fn home_room(m: &mut Mesh, b: &Building, tier: u8, h: f32) {
    let owner = HOUSE_COLORS[(tier.clamp(1, 10) - 1) as usize];
    let wall = [
        owner[0] * 0.30 + 0.70 * 0.98,
        owner[1] * 0.30 + 0.70 * 0.97,
        owner[2] * 0.30 + 0.70 * 0.94,
    ];
    let floor = [0.88, 0.78, 0.64];
    let wood = [0.72, 0.55, 0.38];
    let cloth = shade(owner, 1.05);
    room_shell(m, b, floor, wall, h, b.hx * 0.34);
    // 창 두 개 — 뒷벽
    room_window(m, b, -b.hx * 0.45, h * 0.62, b.hx * 0.26, h * 0.20, true);
    room_window(m, b, b.hx * 0.48, h * 0.62, b.hx * 0.22, h * 0.20, true);
    // 러그
    m.boxat(b.at(0.0, 0.075, 0.05), b.yaw, b.hx * 0.52, 0.015, b.hz * 0.40, cloth);
    m.boxat(b.at(0.0, 0.082, 0.05), b.yaw, b.hx * 0.40, 0.010, b.hz * 0.30, shade(cloth, 0.92));
    // 침대 — 오른쪽 벽
    let bed_a = b.hx * 0.52;
    let bed_b = -b.hz * 0.34;
    m.boxat(b.at(bed_a, 0.20, bed_b), b.yaw, b.hx * 0.34, 0.16, b.hz * 0.42, wood);
    m.boxat(b.at(bed_a, 0.40, bed_b), b.yaw, b.hx * 0.31, 0.06, b.hz * 0.38, [0.97, 0.96, 0.99]);
    m.boxat(b.at(bed_a, 0.44, bed_b - b.hz * 0.16), b.yaw, b.hx * 0.26, 0.05, b.hz * 0.14, cloth);
    m.boxat(b.at(bed_a, 0.36, bed_b + b.hz * 0.02), b.yaw, b.hx * 0.30, 0.04, b.hz * 0.22, shade(owner, 1.12));
    // 머리맡 협탁 + 스탠드(불 켜짐)
    m.boxat(b.at(bed_a - b.hx * 0.42, 0.26, bed_b - b.hz * 0.02), b.yaw, 0.16, 0.22, 0.18, wood);
    m.cylinder(b.at(bed_a - b.hx * 0.42, 0.0, bed_b - b.hz * 0.02)[0], b.at(bed_a - b.hx * 0.42, 0.0, bed_b - b.hz * 0.02)[2], 0.48, 0.72, 0.03, 6, [0.86, 0.82, 0.72]);
    m.with_glow(0.85, |m| {
        let c = b.at(bed_a - b.hx * 0.42, 0.80, bed_b - b.hz * 0.02);
        m.sphere(c, 0.14, 0.12, 0.14, 8, 5, [1.0, 0.93, 0.70]);
    });
    // 책상·의자 — 왼쪽 벽
    if tier >= 2 {
        let da = -b.hx * 0.50;
        let db = -b.hz * 0.04;
        m.boxat(b.at(da, 0.42, db), b.yaw, b.hx * 0.34, 0.04, b.hz * 0.26, shade(wood, 1.10));
        for (sa, sb) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            m.boxat(
                b.at(da + sa * b.hx * 0.30, 0.20, db + sb * b.hz * 0.22),
                b.yaw,
                0.03,
                0.20,
                0.03,
                wood,
            );
        }
        m.boxat(b.at(da + b.hx * 0.16, 0.50, db), b.yaw, 0.13, 0.06, 0.16, [0.34, 0.36, 0.42]);
        m.boxat(b.at(da + b.hx * 0.16, 0.60, db), b.yaw, 0.11, 0.04, 0.14, [0.20, 0.22, 0.28]);
        // 의자
        m.boxat(b.at(da + b.hx * 0.05, 0.26, db + b.hz * 0.36), b.yaw, 0.16, 0.04, 0.16, shade(owner, 0.95));
        m.boxat(b.at(da + b.hx * 0.05, 0.44, db + b.hz * 0.48), b.yaw, 0.16, 0.18, 0.03, shade(owner, 0.88));
    }
    // 책장
    if tier >= 3 {
        let sa = -b.hx * 0.62;
        let sb = -b.hz * 0.84;
        m.boxat(b.at(sa, 0.62, sb), b.yaw, b.hx * 0.26, 0.62, 0.10, wood);
        for k in 0..3 {
            let y = 0.30 + k as f32 * 0.34;
            m.boxat(b.at(sa, y, sb - 0.02), b.yaw, b.hx * 0.24, 0.02, 0.13, shade(wood, 1.15));
            for j in 0..3 {
                m.boxat(
                    b.at(sa - b.hx * 0.14 + j as f32 * 0.11, y + 0.12, sb - 0.02),
                    b.yaw,
                    0.035,
                    0.10,
                    0.08,
                    [[0.86, 0.42, 0.40], [0.42, 0.58, 0.84], [0.90, 0.76, 0.34]][j % 3],
                );
            }
        }
    }
    // 화분
    m.cylinder(b.at(b.hx * 0.66, 0.0, b.hz * 0.60)[0], b.at(b.hx * 0.66, 0.0, b.hz * 0.60)[2], 0.08, 0.30, 0.13, 8, [0.84, 0.56, 0.42]);
    m.with_glow(0.15, |m| {
        let c = b.at(b.hx * 0.66, 0.48, b.hz * 0.60);
        m.sphere(c, 0.18, 0.16, 0.18, 7, 4, [0.44, 0.72, 0.42]);
    });
    // 들보 한 장 — 지붕은 걷어 냈지만 이 들보에 등을 매단다(방의 천장 높이를 읽게).
    m.boxat(b.at(0.0, h + 0.10, 0.0), b.yaw, b.hx + 0.14, 0.07, 0.10, [0.62, 0.52, 0.40]);
    m.beam(b.at(0.0, h + 0.10, 0.0), b.at(0.0, h - 0.06, 0.0), 0.03, 0.03, [0.32, 0.32, 0.34]);
    m.with_glow(0.9, |m| {
        let c = b.at(0.0, h - 0.14, 0.0);
        m.sphere(c, 0.17, 0.10, 0.17, 9, 5, [1.0, 0.95, 0.76]);
    });
}

/// 차고 안 — 주차선·리프트·공구대·차량·현수등.
fn garage_room(w: &World, b: &Building, _clock: f32, m: &mut Mesh) {
    let h = b.wall_height();
    room_shell(m, b, [0.58, 0.58, 0.60], [0.70, 0.62, 0.52], h, b.hx * 0.42);
    let floor = b.at(0.0, 0.09, 0.0);
    m.boxat(floor, b.yaw, b.hx - 0.1, 0.02, b.hz - 0.1, [0.52, 0.53, 0.56]);
    // 주차선 — 앞뒤 두 줄
    for s in [-1.0f32, 1.0] {
        m.boxat(b.at(0.0, 0.10, s * b.hz * 0.55), b.yaw, b.hx - 0.3, 0.012, 0.03, [0.96, 0.94, 0.84]);
    }
    // 차량 두 대 — 실제 로봇들의 차를 세운다(없으면 전시용).
    let mut cars: Vec<&Pet> = w.pets.iter().filter(|p| p.wallet.car > 0).collect();
    cars.sort_by_key(|p| std::cmp::Reverse(p.wallet.car));
    for (k, p) in cars.iter().take(2).enumerate() {
        let c = b.at((k as f32 - 0.5) * b.hx * 0.78, 0.11, -b.hz * 0.10);
        car(m, c, b.yaw + PI, p.wallet.car, k == 1);
    }
    // 리프트 — 오른쪽
    let la = b.hx * 0.58;
    m.boxat(b.at(la, 0.20, b.hz * 0.40), b.yaw, b.hx * 0.30, 0.12, b.hz * 0.30, [0.94, 0.78, 0.22]);
    for s in [-1.0f32, 1.0] {
        let p = b.at(la + s * b.hx * 0.24, 0.0, b.hz * 0.40);
        m.cylinder(p[0], p[2], 0.1, 2.0, 0.10, 8, [0.88, 0.34, 0.28]);
    }
    // 공구대·부품 선반 — 뒤 벽
    m.boxat(b.at(-b.hx * 0.42, 0.50, -b.hz * 0.82), b.yaw, b.hx * 0.40, 0.50, 0.30, [0.52, 0.42, 0.34]);
    for k in 0..3 {
        let y = 0.42 + k as f32 * 0.22;
        m.boxat(b.at(-b.hx * 0.42, y, -b.hz * 0.86), b.yaw, b.hx * 0.42, 0.03, 0.34, [0.82, 0.68, 0.50]);
        for j in 0..3 {
            m.boxat(
                b.at(-b.hx * 0.42 + (j as f32 - 1.0) * b.hx * 0.26, y + 0.10, -b.hz * 0.84),
                b.yaw,
                0.10,
                0.10,
                0.10,
                [[0.86, 0.44, 0.36], [0.44, 0.52, 0.60], [0.90, 0.76, 0.34]][j % 3],
            );
        }
    }
    // 오일 드럼·공구 상자
    m.cylinder(b.at(b.hx * 0.30, 0.0, b.hz * 0.72)[0], b.at(b.hx * 0.30, 0.0, b.hz * 0.72)[2], 0.10, 0.86, 0.22, 10, [0.36, 0.44, 0.56]);
    m.boxat(b.at(-b.hx * 0.10, 0.22, b.hz * 0.74), b.yaw, 0.30, 0.20, 0.24, [0.86, 0.32, 0.28]);
    // 현수등 두 개
    for s in [-0.5f32, 0.5] {
        m.beam(b.at(s * b.hx, h + 0.5, 0.0), b.at(s * b.hx, h - 0.10, 0.0), 0.03, 0.03, [0.30, 0.30, 0.32]);
        m.with_glow(0.85, |m| {
            let c = b.at(s * b.hx, h - 0.18, 0.0);
            m.sphere(c, 0.15, 0.10, 0.15, 8, 5, [1.0, 0.94, 0.74]);
        });
    }
}

/// 수리소 안 — 리프트에 올린 차·공구 벽·작업대·기름 통.
fn repair_room(_w: &World, b: &Building, _clock: f32, m: &mut Mesh) {
    let h = b.wall_height();
    room_shell(m, b, [0.62, 0.63, 0.64], [0.62, 0.68, 0.74], h, b.hx * 0.34);
    // 리프트 — 가운데, 차 한 대를 들어 올린 채
    m.boxat(b.at(0.0, 0.18, -b.hz * 0.05), b.yaw, b.hx * 0.34, 0.10, b.hz * 0.34, [0.94, 0.78, 0.22]);
    m.boxat(b.at(0.0, 0.26, -b.hz * 0.05), b.yaw, b.hx * 0.30, 0.04, b.hz * 0.30, [0.82, 0.66, 0.18]);
    for s in [-1.0f32, 1.0] {
        let p = b.at(s * b.hx * 0.36, 0.0, -b.hz * 0.05);
        m.cylinder(p[0], p[2], 0.1, 2.15, 0.09, 8, [0.88, 0.34, 0.28]);
        m.boxat(b.at(s * b.hx * 0.36, 2.18, -b.hz * 0.05), b.yaw, 0.12, 0.06, 0.12, [0.70, 0.26, 0.22]);
    }
    car(m, b.at(0.0, 0.34, -b.hz * 0.05), b.yaw + PI, 2, false);
    // 공구 벽 — 뒤 벽면
    m.boxat(b.at(0.0, 1.40, -b.hz * 0.90), b.yaw, b.hx * 0.55, 0.55, 0.05, [0.44, 0.48, 0.54]);
    for k in 0..7 {
        let a = (k as f32 - 3.0) * b.hx * 0.14;
        m.boxat(b.at(a, 1.55, -b.hz * 0.86), b.yaw, 0.02, 0.22, 0.03, [0.88, 0.90, 0.94]);
        m.boxat(b.at(a, 1.32, -b.hz * 0.86), b.yaw, 0.03, 0.10, 0.03, [0.96, 0.72, 0.26]);
    }
    // 작업대·부품 상자
    m.boxat(b.at(-b.hx * 0.56, 0.42, b.hz * 0.34), b.yaw, b.hx * 0.18, 0.42, b.hz * 0.16, [0.66, 0.34, 0.28]);
    m.boxat(b.at(-b.hx * 0.56, 0.86, b.hz * 0.34), b.yaw, b.hx * 0.20, 0.03, b.hz * 0.18, [0.86, 0.74, 0.52]);
    m.cylinder(b.at(-b.hx * 0.62, 0.0, b.hz * 0.78)[0], b.at(-b.hx * 0.62, 0.0, b.hz * 0.78)[2], 0.10, 0.82, 0.20, 10, [0.92, 0.60, 0.24]);
    // 타이어 두 개
    for k in 0..2 {
        let c = b.at(b.hx * 0.62 - k as f32 * 0.42, 0.22 + k as f32 * 0.02, b.hz * 0.62);
        m.torus(c, [0.0, 1.0, 0.0], 0.22, 0.085, 12, 5, [0.18, 0.18, 0.20]);
    }
    // 현수등
    for s in [-0.55f32, 0.55] {
        m.beam(b.at(s * b.hx, h + 0.5, 0.0), b.at(s * b.hx, h - 0.10, 0.0), 0.03, 0.03, [0.30, 0.30, 0.32]);
        m.with_glow(0.85, |m| {
            let c = b.at(s * b.hx, h - 0.18, 0.0);
            m.sphere(c, 0.15, 0.10, 0.15, 8, 5, [1.0, 0.94, 0.74]);
        });
    }
}

/// 공장 안 — 컨베이어 라인·기계·창고·천장 트러스.
fn factory_room(w: &World, b: &Building, _clock: f32, m: &mut Mesh) {
    let h = b.wall_height();
    room_shell(m, b, [0.62, 0.63, 0.65], [0.56, 0.62, 0.78], h, b.hx * 0.24);
    // 높은 창 — 뒷벽
    for s in [-1.0f32, 1.0] {
        room_window(m, b, s * b.hx * 0.55, h * 0.68, b.hx * 0.24, h * 0.16, true);
    }
    // 컨베이어 — 두 줄의 롤러 벨트
    for s in [-1.0f32, 1.0] {
        let dep = s * b.hz * 0.22;
        m.boxat(b.at(0.0, 0.62, dep), b.yaw, b.hx * 0.78, 0.06, 0.30, [0.30, 0.32, 0.36]);
        for k in 0..9 {
            let a = (k as f32 - 4.0) * b.hx * 0.17;
            m.boxat(b.at(a, 0.68, dep), b.yaw, 0.05, 0.03, 0.30, [0.62, 0.64, 0.68]);
        }
        // 상자 몇 개
        for k in 0..3 {
            let a = (k as f32 - 1.0) * b.hx * 0.44;
            m.boxat(b.at(a, 0.80, dep), b.yaw, 0.16, 0.11, 0.14, [0.84, 0.68, 0.44]);
        }
    }
    // 기계 3대 — 뒤쪽
    for k in 0..3 {
        let a = (k as f32 - 1.0) * b.hx * 0.50;
        let dep = -b.hz * 0.68;
        m.boxat(b.at(a, 0.60, dep), b.yaw, b.hx * 0.16, 0.60, b.hz * 0.16, [0.80, 0.62, 0.30]);
        m.boxat(b.at(a, 1.26, dep), b.yaw, b.hx * 0.13, 0.08, b.hz * 0.13, [0.62, 0.48, 0.24]);
        m.with_glow(0.8, |m| {
            let c = b.at(a, 1.10, dep + b.hz * 0.14);
            m.sphere(c, 0.07, 0.07, 0.07, 6, 4, [0.52, 0.90, 0.72]);
        });
        // 배관
        m.tube(b.at(a, 1.40, dep), b.at(a, h - 0.12, dep), 0.05, 0.05, 6, [0.52, 0.56, 0.62]);
    }
    // 창고 — 왼쪽 구석 상자 더미
    for k in 0..4 {
        let a = -b.hx * 0.78 + (k % 2) as f32 * 0.38;
        let dep = b.hz * 0.62 + (k / 2) as f32 * 0.36;
        m.boxat(b.at(a, 0.26, dep), b.yaw, 0.17, 0.22, 0.17, [0.72, 0.58, 0.38]);
    }
    // 천장 트러스
    for k in 0..5 {
        let a = (k as f32 - 2.0) * b.hx * 0.40;
        m.beam(b.at(a, h + 0.28, -b.hz), b.at(a, h + 0.28, b.hz), 0.08, 0.10, [0.46, 0.50, 0.58]);
    }
    m.beam(b.at(-b.hx, h + 0.28, 0.0), b.at(b.hx, h + 0.28, 0.0), 0.10, 0.12, [0.40, 0.44, 0.52]);
    // 매달린 산업용 등
    for s in [-0.6f32, 0.0, 0.6] {
        m.beam(b.at(s * b.hx, h + 0.3, 0.0), b.at(s * b.hx, h - 0.16, 0.0), 0.03, 0.03, [0.28, 0.28, 0.30]);
        m.with_glow(0.8, |m| {
            let c = b.at(s * b.hx, h - 0.24, 0.0);
            m.sphere(c, 0.16, 0.09, 0.16, 8, 5, [1.0, 0.95, 0.80]);
        });
    }
    let _ = w;
}

/// 은행 안 — 창구 카운터·금고·대기 줄·대리석 바닥.
fn bank_room(_w: &World, b: &Building, _clock: f32, m: &mut Mesh) {
    let h = b.wall_height();
    room_shell(m, b, [0.86, 0.85, 0.82], [0.64, 0.72, 0.82], h, b.hx * 0.30);
    // 대리석 격자
    for k in 0..5 {
        let a = (k as f32 - 2.0) * b.hx * 0.36;
        m.boxat(b.at(a, 0.085, 0.0), b.yaw, 0.02, 0.012, b.hz * 0.9, [0.72, 0.72, 0.70]);
    }
    // 창구 카운터 — 뒤쪽 가로
    m.boxat(b.at(0.0, 0.52, -b.hz * 0.42), b.yaw, b.hx * 0.80, 0.52, 0.34, [0.62, 0.48, 0.34]);
    m.boxat(b.at(0.0, 1.06, -b.hz * 0.42), b.yaw, b.hx * 0.82, 0.04, 0.38, [0.90, 0.88, 0.82]);
    // 유리 칸막이 두 개
    for s in [-1.0f32, 1.0] {
        m.with_glow(0.20, |m| {
            m.boxat(b.at(s * b.hx * 0.34, 1.42, -b.hz * 0.42), b.yaw, b.hx * 0.30, 0.34, 0.03, [0.82, 0.92, 0.98]);
        });
        m.with_glow(0.75, |m| {
            let c = b.at(s * b.hx * 0.34, 1.95, -b.hz * 0.46);
            m.sphere(c, 0.10, 0.08, 0.10, 7, 4, [1.0, 0.95, 0.78]);
        });
    }
    // 금고 문 — 오른쪽 뒤
    let sa = b.hx * 0.70;
    let sd = -b.hz * 0.80;
    let c = b.at(sa, 1.05, sd);
    m.boxat(c, b.yaw, 0.46, 1.05, 0.12, [0.56, 0.58, 0.62]);
    m.torus(b.at(sa, 1.05, sd + 0.14), b.front(), 0.30, 0.06, 14, 5, [0.78, 0.80, 0.84]);
    m.with_glow(0.4, |m| {
        let c = b.at(sa, 1.05, sd + 0.16);
        m.sphere(c, 0.07, 0.07, 0.07, 6, 4, [0.96, 0.82, 0.42]);
    });
    // 대기 줄 난간
    for s in [-1.0f32, 1.0] {
        for k in 0..3 {
            let dep = b.hz * 0.10 + k as f32 * b.hz * 0.22;
            let p = b.at(s * b.hx * 0.26, 0.0, dep);
            m.cylinder(p[0], p[2], 0.06, 0.82, 0.04, 5, [0.90, 0.88, 0.84]);
            if k > 0 {
                let q = b.at(s * b.hx * 0.26, 0.0, dep - b.hz * 0.22);
                m.beam([p[0], 0.78, p[2]], [q[0], 0.78, q[2]], 0.05, 0.02, [0.80, 0.32, 0.34]);
            }
        }
    }
    // 가판대(번호표 기계)
    m.boxat(b.at(-b.hx * 0.55, 0.55, b.hz * 0.45), b.yaw, 0.16, 0.55, 0.16, [0.48, 0.50, 0.56]);
    m.with_glow(0.6, |m| {
        let c = b.at(-b.hx * 0.55, 1.10, b.hz * 0.45);
        m.boxat(c, b.yaw, 0.13, 0.05, 0.13, [0.70, 0.90, 1.0]);
    });
    // 샹들리에
    m.beam(b.at(0.0, h + 0.6, 0.0), b.at(0.0, h - 0.10, 0.0), 0.03, 0.03, [0.52, 0.50, 0.42]);
    m.with_glow(0.9, |m| {
        let c = b.at(0.0, h - 0.18, 0.0);
        m.sphere(c, 0.26, 0.12, 0.26, 10, 5, [1.0, 0.95, 0.78]);
    });
}

/// 상가 한 칸 안 — 카운터·진열 선반·금전 등록기·사은품.
fn shop_room(_w: &World, b: &Building, _clock: f32, m: &mut Mesh, k: usize) {
    let h = b.wall_height();
    let sp = layout::SHOPS.get(k);
    let col = sp.map(|s| rgb(s.color[0], s.color[1], s.color[2])).unwrap_or([0.86, 0.72, 0.56]);
    let wall = shade(col, 1.22);
    room_shell(m, b, [0.88, 0.84, 0.76], wall, h, b.hx * 0.34);
    // 진열 선반 — 뒤 벽 3단
    for r in 0..3 {
        let y = 0.62 + r as f32 * 0.46;
        m.boxat(b.at(0.0, y, -b.hz * 0.86), b.yaw, b.hx * 0.78, 0.04, 0.22, [0.72, 0.62, 0.48]);
        for j in 0..5 {
            let a = (j as f32 - 2.0) * b.hx * 0.30;
            m.boxat(
                b.at(a, y + 0.14, -b.hz * 0.84),
                b.yaw,
                0.10,
                0.13,
                0.10,
                [[0.90, 0.44, 0.40], [0.42, 0.62, 0.86], [0.94, 0.78, 0.34], [0.54, 0.78, 0.52]][(r + j) % 4],
            );
        }
    }
    // 카운터 — 앞 가운데
    m.boxat(b.at(0.0, 0.46, b.hz * 0.30), b.yaw, b.hx * 0.62, 0.46, 0.26, shade(col, 0.92));
    m.boxat(b.at(0.0, 0.94, b.hz * 0.30), b.yaw, b.hx * 0.66, 0.04, 0.30, [0.96, 0.94, 0.86]);
    // 금전 등록기
    m.boxat(b.at(b.hx * 0.26, 1.06, b.hz * 0.30), b.yaw, 0.14, 0.10, 0.12, [0.38, 0.40, 0.46]);
    m.with_glow(0.7, |m| {
        let c = b.at(b.hx * 0.26, 1.14, b.hz * 0.34);
        m.boxat(c, b.yaw, 0.10, 0.03, 0.08, [0.66, 0.94, 0.86]);
    });
    // 계산대 위 상품 더미
    for j in 0..3 {
        m.boxat(
            b.at(-b.hx * 0.22 + j as f32 * 0.16, 1.02, b.hz * 0.28),
            b.yaw,
            0.07,
            0.06,
            0.07,
            [[0.92, 0.86, 0.62], [0.88, 0.62, 0.60], [0.62, 0.80, 0.86]][j % 3],
        );
    }
    // 바닥 러그·화분
    m.boxat(b.at(0.0, 0.08, b.hz * 0.62), b.yaw, b.hx * 0.40, 0.012, 0.34, shade(col, 1.12));
    let p = b.at(-b.hx * 0.72, 0.0, b.hz * 0.74);
    m.cylinder(p[0], p[2], 0.08, 0.30, 0.12, 8, [0.84, 0.56, 0.42]);
    m.with_glow(0.12, |m| {
        let c = b.at(-b.hx * 0.72, 0.46, b.hz * 0.74);
        m.sphere(c, 0.16, 0.14, 0.16, 7, 4, [0.46, 0.74, 0.44]);
    });
    // 천장 등
    m.beam(b.at(0.0, h + 0.5, 0.0), b.at(0.0, h - 0.08, 0.0), 0.03, 0.03, [0.34, 0.34, 0.36]);
    m.with_glow(0.85, |m| {
        let c = b.at(0.0, h - 0.16, 0.0);
        m.sphere(c, 0.18, 0.09, 0.18, 9, 5, [1.0, 0.95, 0.78]);
    });
}

/// 매표소 안 — 창구 카운터·티켓 보관함·요금판.
fn ticket_room(_w: &World, b: &Building, _clock: f32, m: &mut Mesh) {
    let h = b.wall_height();
    room_shell(m, b, [0.90, 0.86, 0.76], [0.96, 0.86, 0.62], h, b.hx * 0.30);
    // 창구 카운터 — 좁은 매표소에 맞게 낮고 작게
    m.boxat(b.at(0.0, 0.42, b.hz * 0.26), b.yaw, b.hx * 0.58, 0.42, 0.18, [0.86, 0.56, 0.40]);
    m.boxat(b.at(0.0, 0.86, b.hz * 0.26), b.yaw, b.hx * 0.62, 0.04, 0.22, [0.98, 0.94, 0.84]);
    // 티켓 보관함 — 카운터 위에 가지런히
    for j in 0..3 {
        for r in 0..2 {
            m.boxat(
                b.at((j as f32 - 1.0) * b.hx * 0.30, 0.96 + r as f32 * 0.12, b.hz * 0.22),
                b.yaw,
                0.06,
                0.05,
                0.07,
                [[0.94, 0.82, 0.40], [0.92, 0.52, 0.52]][j % 2],
            );
        }
    }
    // 요금판 — 뒤 벽
    m.boxat(b.at(0.0, 1.45, -b.hz * 0.88), b.yaw, b.hx * 0.66, 0.34, 0.04, [0.30, 0.34, 0.44]);
    for r in 0..3 {
        m.boxat(b.at(0.0, 1.58 - r as f32 * 0.12, -b.hz * 0.84), b.yaw, b.hx * 0.50, 0.02, 0.02, [0.92, 0.94, 0.98]);
    }
    // 줄 난간 두 줄
    for s in [-1.0f32, 1.0] {
        let p = b.at(s * b.hx * 0.55, 0.0, b.hz * 0.80);
        m.cylinder(p[0], p[2], 0.06, 0.80, 0.04, 5, [0.90, 0.88, 0.84]);
    }
    m.beam(b.at(b.hx * 0.62, h + 0.35, b.hz * 0.30), b.at(b.hx * 0.62, h - 0.08, b.hz * 0.30), 0.025, 0.025, [0.32, 0.32, 0.34]);
    m.with_glow(0.8, |m| {
        let c = b.at(b.hx * 0.62, h - 0.16, b.hz * 0.30);
        m.sphere(c, 0.13, 0.08, 0.13, 8, 5, [1.0, 0.94, 0.74]);
    });
}

// ---------------------------------------------------------------- 3D 감정 아이콘 · 신호 구슬

/// 감정 아이콘 하나를 그린다 — `states::Face::effect` 이름을 3D 모양으로.
///
/// `c` 는 아이콘 중심, `size` 는 반지름(로봇 키의 1/5쯤), `spin` 은 아이콘 평면의 회전,
/// `phase` 는 둥실거림의 위상이다. 모양은 **작은 구·원기둥**만 써서 어느 각도에서 봐도 입체다.
pub fn emotion_icon(m: &mut Mesh, effect: &str, c: [f32; 3], size: f32, spin: f32, phase: f32, col: Col) {
    let bob = (phase).sin() * size * 0.30;
    let pulse = 1.0 + 0.10 * (phase * 2.1).sin();
    let center = [c[0], c[1] + bob, c[2]];
    let s = size * pulse;
    let u = [spin.sin(), 0.0, spin.cos()];
    let p = |a: f32, b: f32| -> [f32; 3] {
        [center[0] + u[0] * a * s, center[1] + b * s, center[2] + u[2] * a * s]
    };
    // 감정 색에 아이콘 고유색을 섞는다 — 하늘 배경에서도 또렷하게 보이도록.
    let base = effect_color(effect);
    let col = [
        base[0] * 0.78 + col[0] * 0.22,
        base[1] * 0.78 + col[1] * 0.22,
        base[2] * 0.78 + col[2] * 0.22,
    ];
    let bright = [col[0] * 0.86 + 0.10, col[1] * 0.86 + 0.10, col[2] * 0.86 + 0.10];
    m.with_glow(0.92, |m| {
        match effect {
            "heart" => {
                // 위 두 봉우리 + 아래로 모이는 뾰족한 끝 — 멀리서도 하트로 읽힌다.
                m.sphere(p(-0.50, 0.40), 0.40 * s, 0.40 * s, 0.40 * s, 7, 4, [0.98, 0.32, 0.42]);
                m.sphere(p(0.50, 0.40), 0.40 * s, 0.40 * s, 0.40 * s, 7, 4, [0.98, 0.32, 0.42]);
                m.sphere(p(0.0, 0.20), 0.44 * s, 0.36 * s, 0.44 * s, 7, 4, [0.96, 0.28, 0.38]);
                m.tube(p(-0.34, -0.10), p(0.02, -1.05), 0.30 * s, 0.02 * s, 6, [0.92, 0.24, 0.36]);
                m.tube(p(0.34, -0.10), p(0.02, -1.05), 0.30 * s, 0.02 * s, 6, [0.92, 0.24, 0.36]);
            }
            "star" => {
                m.sphere(p(0.0, 0.0), 0.30 * s, 0.30 * s, 0.30 * s, 6, 4, [1.0, 0.86, 0.34]);
                for k in 0..5 {
                    let ang = k as f32 / 5.0 * TAU - PI * 0.5;
                    let a = [ang.cos() * 0.95, ang.sin() * 0.95];
                    m.tube(p(a[0] * 0.15, a[1] * 0.15), p(a[0], a[1]), 0.19 * s, 0.0, 6, [1.0, 0.84, 0.30]);
                }
            }
            "note" => {
                m.sphere(p(-0.10, -0.50), 0.36 * s, 0.32 * s, 0.36 * s, 7, 4, bright);
                m.tube(p(0.20, -0.34), p(0.20, 0.86), 0.11 * s, 0.11 * s, 6, bright);
                m.tube(p(0.20, 0.86), p(0.66, 0.56), 0.10 * s, 0.06 * s, 6, bright);
            }
            "bolt" => {
                let col2 = [1.0, 0.90, 0.36];
                m.tube(p(-0.28, 0.92), p(0.26, 0.18), 0.17 * s, 0.14 * s, 6, col2);
                m.tube(p(0.26, 0.18), p(-0.04, 0.18), 0.16 * s, 0.16 * s, 6, col2);
                m.tube(p(-0.04, 0.18), p(0.30, -0.92), 0.16 * s, 0.14 * s, 6, col2);
            }
            "question" => {
                m.tube(p(-0.36, 0.52), p(0.0, 0.92), 0.17 * s, 0.17 * s, 6, bright);
                m.tube(p(0.0, 0.92), p(0.38, 0.52), 0.17 * s, 0.17 * s, 6, bright);
                m.tube(p(0.38, 0.52), p(0.06, 0.12), 0.17 * s, 0.15 * s, 6, bright);
                m.sphere(p(0.06, -0.56), 0.22 * s, 0.22 * s, 0.22 * s, 6, 4, bright);
            }
            "zzz" => {
                let col2 = [0.76, 0.84, 1.0];
                for (k, sc) in [(0.0f32, 1.0f32), (1.0, 0.66), (2.0, 0.44)] {
                    let ox = k * 0.52;
                    let oy = k * 0.60;
                    m.tube(p(ox - 0.42 * sc, oy + 0.34 * sc), p(ox + 0.34 * sc, oy + 0.34 * sc), 0.09 * s * sc.max(0.6), 0.09 * s * sc.max(0.6), 5, col2);
                    m.tube(p(ox + 0.34 * sc, oy + 0.34 * sc), p(ox - 0.42 * sc, oy - 0.34 * sc), 0.09 * s * sc.max(0.6), 0.09 * s * sc.max(0.6), 5, col2);
                    m.tube(p(ox - 0.42 * sc, oy - 0.34 * sc), p(ox + 0.34 * sc, oy - 0.34 * sc), 0.09 * s * sc.max(0.6), 0.09 * s * sc.max(0.6), 5, col2);
                }
            }
            "drop" | "tear" => {
                let col2 = if effect == "tear" { [0.52, 0.74, 1.0] } else { [0.52, 0.80, 1.0] };
                m.sphere(p(0.0, -0.24), 0.52 * s, 0.52 * s, 0.52 * s, 8, 5, col2);
                m.tube(p(0.0, 0.10), p(0.0, 1.00), 0.36 * s, 0.02 * s, 7, col2);
            }
            "exclaim" => {
                m.tube(p(0.0, 0.92), p(0.0, 0.04), 0.20 * s, 0.16 * s, 7, [1.0, 0.52, 0.44]);
                m.sphere(p(0.0, -0.58), 0.20 * s, 0.20 * s, 0.20 * s, 6, 4, [1.0, 0.52, 0.44]);
            }
            "sparkle" => {
                for k in 0..4 {
                    let ang = k as f32 / 4.0 * TAU;
                    let a = [ang.cos(), ang.sin()];
                    m.tube(p(a[0] * 0.10, a[1] * 0.10), p(a[0] * 0.95, a[1] * 0.95), 0.14 * s, 0.0, 5, [1.0, 0.98, 0.86]);
                }
                m.sphere(p(0.0, 0.0), 0.22 * s, 0.22 * s, 0.22 * s, 6, 4, [1.0, 1.0, 0.98]);
            }
            "anger" => {
                let col2 = [1.0, 0.42, 0.36];
                m.tube(p(-0.6, 0.6), p(0.6, -0.6), 0.15 * s, 0.15 * s, 5, col2);
                m.tube(p(-0.6, -0.6), p(0.6, 0.6), 0.15 * s, 0.15 * s, 5, col2);
                m.sphere(p(-0.62, 0.62), 0.18 * s, 0.18 * s, 0.18 * s, 5, 3, col2);
                m.sphere(p(0.62, 0.62), 0.18 * s, 0.18 * s, 0.18 * s, 5, 3, col2);
            }
            "cloud" => {
                let col2 = [0.86, 0.90, 0.96];
                m.sphere(p(-0.52, 0.06), 0.44 * s, 0.44 * s, 0.44 * s, 7, 4, col2);
                m.sphere(p(0.06, 0.34), 0.54 * s, 0.54 * s, 0.54 * s, 7, 4, col2);
                m.sphere(p(0.58, 0.04), 0.42 * s, 0.42 * s, 0.42 * s, 7, 4, col2);
            }
            "dots" => {
                for k in 0..3 {
                    let a = (k as f32 - 1.0) * 0.62;
                    m.sphere(p(a, 0.0), 0.20 * s, 0.20 * s, 0.20 * s, 6, 4, bright);
                }
            }
            "food" => {
                m.sphere(p(0.0, -0.22), 0.54 * s, 0.44 * s, 0.54 * s, 8, 5, [0.94, 0.72, 0.40]);
                m.tube(p(0.0, 0.22), p(0.0, 0.78), 0.10 * s, 0.08 * s, 6, [0.86, 0.54, 0.30]);
            }
            "steam" => {
                for (k, r) in [(0.0f32, 0.22f32), (1.0, 0.18), (2.0, 0.14)] {
                    let a = if k as i32 % 2 == 0 { -0.16 } else { 0.16 };
                    m.sphere(p(a, -0.60 + k * 0.62), r * s, r * s, r * s, 6, 4, [0.94, 0.96, 0.98]);
                }
            }
            _ => {
                // 모르는 이펙트 — 작은 반짝임 하나.
                m.sphere(p(0.0, 0.0), 0.26 * s, 0.26 * s, 0.26 * s, 6, 4, bright);
            }
        }
    });
}


/// 감정 아이콘의 고유색 — 모양마다 뜻이 통하는 색으로.
fn effect_color(effect: &str) -> Col {
    match effect {
        "heart" => [0.98, 0.30, 0.42],
        "note" => [0.34, 0.70, 0.98],
        "star" | "sparkle" => [1.0, 0.80, 0.28],
        "bolt" => [1.0, 0.86, 0.26],
        "question" => [1.0, 0.58, 0.26],
        "zzz" => [0.52, 0.60, 0.95],
        "drop" | "tear" => [0.40, 0.72, 1.0],
        "exclaim" => [1.0, 0.40, 0.34],
        "anger" => [1.0, 0.30, 0.28],
        "cloud" => [0.90, 0.93, 0.99],
        "dots" => [0.78, 0.86, 0.98],
        "food" => [0.96, 0.70, 0.38],
        "steam" => [0.94, 0.97, 1.0],
        _ => [1.0, 0.93, 0.78],
    }
}

/// `emotion_into` — 감정 이펙트를 "지금 보일 때만" 그린다.
///
/// 로봇 15마리가 모두 머리 위에 아이콘을 달면 정신없으므로, 로봇마다 차례를 돌려
/// 4.5초 보이고 7.5초 쉰다(위상은 로봇 번호로 벌려 둔다).
#[allow(clippy::too_many_arguments)]
pub fn emotion_into(m: &mut Mesh, on: f32, effect: &str, top: [f32; 3], size: f32, spin: f32, phase: f32, col: Col) {
    if on <= 0.01 || effect == "none" || effect.is_empty() {
        return;
    }
    let c = [top[0], top[1] + 0.28, top[2]];
    emotion_icon(m, effect, c, size * (0.9 + 0.2 * on), spin, phase, col);
}

/// 로봇의 지금 아이콘을 보일 때인가 — 로봇마다 4.5초 보이고 7.5초 쉰다.
pub fn icon_visible(id: usize, clock: f32, talking: bool) -> f32 {
    if talking {
        return 1.0;
    }
    let t = (clock + id as f32 * 1.9) % 12.0;
    if t < 4.5 {
        1.0
    } else {
        0.0
    }
}

/// 두 안테나 사이를 나는 신호 빛 구슬 — 포물선을 그리며 오간다.
pub fn signal_orbs(m: &mut Mesh, a: [f32; 3], b: [f32; 3], clock: f32, started: f32, until: f32) {
    let life = (until - started).max(0.4);
    let age = (clock - started).clamp(0.0, life);
    if age <= 0.0 {
        return;
    }
    let arc = 0.72 + 0.10 * (a[0] - b[0]).abs().min(1.0);
    for k in 0..3 {
        // 왕복 — 짝수는 from→to, 홀수는 to→from.
        let speed = 0.85f32;
        let ph = ((age * speed + k as f32 * 0.34).fract()).clamp(0.0, 1.0);
        let t = if k % 2 == 0 { ph } else { 1.0 - ph };
        let x = a[0] + (b[0] - a[0]) * t;
        let z = a[2] + (b[2] - a[2]) * t;
        let base = a[1] + (b[1] - a[1]) * t;
        let y = base + (PI * t).sin() * arc;
        let fade = (1.0 - (ph * 2.0 - 1.0).abs()).clamp(0.15, 1.0);
        let r = 0.100 + 0.055 * fade;
        let col = if k % 2 == 0 { [1.0, 0.86, 0.34] } else { [0.46, 1.0, 0.78] };
        m.with_glow(1.0, |m| {
            m.sphere([x, y, z], r, r, r, 6, 4, col);
            // 꼬리 — 조금 뒤쪽에 작은 빛
            let tp = (t - 0.06).clamp(0.0, 1.0);
            let tx = a[0] + (b[0] - a[0]) * tp;
            let tz = a[2] + (b[2] - a[2]) * tp;
            let ty = a[1] + (b[1] - a[1]) * tp + (PI * tp).sin() * arc;
            m.sphere([tx, ty, tz], r * 0.62, r * 0.62, r * 0.62, 5, 3, col);
        });
    }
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
    /// Some 이면 건물 실내를 들여다보는 중(그 건물의 실내 카메라 기준값).
    pub interior: Option<InteriorCam>,
}

impl Default for Camera {
    fn default() -> Self {
        home_camera()
    }
}

/// 기본 마을 전체 시점 — 세로 화면에서도 마을·놀이공원·서킷이 한눈에 들어오게 비스듬히 높이.
///
/// v2.3.2: 사용자가 실기기 화면(2026-12-08)에서 "마을이 너무 멀리 작고 아래쪽이 빈 잔디로 가득하다"고
/// 알려 왔다. 거리를 132 → 96 으로 당기고 시선을 눕혀(pitch 0.90 → 0.58) **하늘·강·먼 산이 위에
/// 남으면서 마을이 화면을 가득 채우는** 선을 찾았다(`snapshot3d` 로 여러 각도를 렌더해 비교).
pub fn home_camera() -> Camera {
    Camera {
        yaw: 1.40,
        pitch: 0.58,
        dist: 96.0,
        target: [6.0, 0.0, 2.0],
        eye_pet: None,
        eye_pitch: -0.05,
        interior: None,
    }
}

impl Camera {
    /// 건물 실내로 들어간다 — 그 건물을 정면에서 내려다보는 시점.
    ///
    /// 마을 시점·1인칭에서 언제든 들어갈 수 있고, 나가는 것은 `exit_interior()`.
    pub fn enter_interior(&mut self, index: usize, b: &Building) {
        let f = b.front();
        let dist = b.view_dist();
        let cy = f[0].atan2(f[2]);
        self.eye_pet = None;
        self.yaw = cy;
        self.pitch = 0.58;
        self.dist = dist;
        self.target = b.at(0.0, b.wall_height() * 0.34, 0.0);
        self.interior = Some(InteriorCam {
            index,
            yaw0: cy,
            center: self.target,
            half: (b.hx, b.hz),
            zoom: (dist * 0.55, dist * 2.1),
        });
    }

    pub fn exit_interior(&mut self) {
        self.interior = None;
    }

    /// 이 화면 좌표에 있는 건물 — 로봇이 먼저 찍히지 않았을 때만 쓴다.
    pub fn pick_building(&self, w: &World, width: f32, height: f32, sx: f32, sy: f32) -> Option<usize> {
        if self.interior.is_some() {
            return None;
        }
        let (o, d) = self.ray(w, width, height, sx, sy);
        let mut best: Option<(f32, usize)> = None;
        for (i, b) in buildings(w).iter().enumerate() {
            if let Some(t) = ray_building(o, d, b) {
                if best.map(|(bt, _)| t < bt).unwrap_or(true) {
                    best = Some((t, i));
                }
            }
        }
        best.map(|(_, i)| i)
    }
}

/// 광선과 건물 상자의 교점 — 건물 좌표로 옮겨 축별 슬랩 검사를 한다.
fn ray_building(o: [f32; 3], d: [f32; 3], b: &Building) -> Option<f32> {
    let r = b.right();
    let f = b.front();
    let rel = [o[0] - b.cx, o[1], o[2] - b.cz];
    let oa = rel[0] * r[0] + rel[2] * r[2];
    let ob = rel[0] * f[0] + rel[2] * f[2];
    let da = d[0] * r[0] + d[2] * r[2];
    let db = d[0] * f[0] + d[2] * f[2];
    let mut t0 = 0.0f32;
    let mut t1 = 1.0e9f32;
    for (oo, dd, lo, hi) in [(oa, da, -b.hx, b.hx), (o[1], d[1], 0.0, b.top), (ob, db, -b.hz, b.hz)] {
        if dd.abs() < 1e-6 {
            if oo < lo || oo > hi {
                return None;
            }
        } else {
            let mut ta = (lo - oo) / dd;
            let mut tb = (hi - oo) / dd;
            if ta > tb {
                std::mem::swap(&mut ta, &mut tb);
            }
            t0 = t0.max(ta);
            t1 = t1.min(tb);
            if t0 > t1 {
                return None;
            }
        }
    }
    if t1 <= 0.0 {
        None
    } else {
        Some(t0.max(0.0))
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
        // 땅을 비스듬히 내려다보므로 앞뒤 이동은 1/sin(pitch) 만큼 늘려야 지도처럼 1:1 로 붙는다.
        let kd = k / self.pitch.sin().max(0.30);
        self.target[0] = (self.target[0] - right[0] * dx * k + fwd[0] * dy * kd)
            .clamp(PAN_X.0, PAN_X.1);
        self.target[2] = (self.target[2] - right[2] * dx * k + fwd[2] * dy * kd)
            .clamp(PAN_Z.0, PAN_Z.1);
    }

    /// 줌 한계 — 로봇 코앞(2)에서 마을 전체(260)까지.
    ///
    /// v2.3.2: 예전 하한 6.0 은 로봇 15마리를 모아 놓은 마을에서도 너무 멀어, 로봇 눈·가슴 LED 를
    /// 볼 수 없다는 요청으로 2.0 까지 당길 수 있게 했다(로봇 키 1m 남짓 — 2 이면 얼굴이 화면을 채운다).
    pub const ZOOM_MIN: f32 = 2.0;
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
    ///
    /// 두 단계로 찾는다.
    /// 1) 가슴 높이 반지름 0.85 구와 광선의 교차(탑승 중이면 `p.pos` 가 기구를 따라가므로 그 자리)
    /// 2) 그래도 안 맞으면 — 화면에서 손가락에 가장 가까운 로봇(이름표를 눌러도 선택된다)
    ///
    /// 예전 반지름 0.62 는 멀리서 보면 로봇이 몇 픽셀이라 사실상 안 찍혔다(개선3 "로봇 선택 안됨" 의
    /// 한 원인). 2) 단계는 그런 먼 곳·이름표 탭까지 받아 준다.
    pub fn pick(&self, w: &World, width: f32, height: f32, sx: f32, sy: f32) -> Option<usize> {
        // 실내에서는 마을 로봇이 보이지 않는다 — 실내 로봇 고르기는 gles 가 따로 한다.
        if self.interior.is_some() {
            return None;
        }
        let (o, d) = self.ray(w, width, height, sx, sy);
        let mut best: Option<(f32, usize)> = None;
        for p in w.pets.iter() {
            let c = [p.pos[0], 0.62, p.pos[2]];
            let oc = sub(o, c);
            let b = dot(oc, d);
            let cc = dot(oc, oc) - 0.85 * 0.85;
            let disc = b * b - cc;
            if disc < 0.0 {
                continue;
            }
            let t = -b - disc.sqrt();
            if t > 0.0 && best.map(|(bt, _)| t < bt).unwrap_or(true) {
                best = Some((t, p.id));
            }
        }
        if let Some((_, id)) = best {
            return Some(id);
        }
        // 화면 거리 보조 — 손가락 굵기만큼은 봐준다(화면이 클수록 넉넉히).
        let limit = (height * 0.055).clamp(34.0, 96.0);
        let mut near: Option<(f32, usize)> = None;
        for p in w.pets.iter() {
            let head = [p.pos[0], p.pos[1] + 0.55, p.pos[2]];
            if let Some((px, py)) = self.project(w, width, height, head) {
                let dd = ((px - sx) * (px - sx) + (py - sy) * (py - sy)).sqrt();
                if dd < limit && near.map(|(bd, _)| dd < bd).unwrap_or(true) {
                    near = Some((dd, p.id));
                }
            }
        }
        near.map(|(_, id)| id)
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
    fn every_village_building_can_be_tapped_and_has_info() {
        let w = World::new();
        let bs = buildings(&w);
        // 집 10 + 단지 5 + 차고·수리소·공장·은행 4 + 상가 6 + 매표소 1
        assert_eq!(bs.len(), 10 + 5 + 4 + layout::SHOP_COUNT + 1);
        for (i, b) in bs.iter().enumerate() {
            assert!(b.hx > 0.4 && b.hz > 0.4, "{i}번 건물이 너무 작다");
            assert!(b.top > 1.5, "{i}번 건물이 너무 낮다");
            let info = b.info(&w);
            assert!(info.contains("name="), "{i}번 건물 정보에 이름이 없다: {info}");
            assert!(info.contains("detail="), "{i}번 건물 정보에 시설이 없다: {info}");
            assert!(!b.name(&w).is_empty());
        }
    }

    #[test]
    fn tapping_a_building_picks_it_under_the_finger() {
        let w = World::new();
        let bs = buildings(&w);
        let (wpx, hpx) = (800.0f32, 1400.0f32);
        for (i, b) in bs.iter().enumerate() {
            let f = b.front();
            let mut cam = Camera::default();
            cam.target = [b.cx, b.top * 0.45, b.cz];
            cam.dist = b.view_dist();
            cam.yaw = f[0].atan2(f[2]);
            cam.pitch = 0.5;
            let hit = cam.pick_building(&w, wpx, hpx, wpx * 0.5, hpx * 0.5);
            assert_eq!(hit, Some(i), "{i}번 건물({})이 화면 가운데서 안 찍힌다", b.name(&w));
        }
    }

    #[test]
    fn a_ray_through_empty_sky_picks_no_building() {
        let w = World::new();
        let cam = home_camera();
        assert_eq!(cam.pick_building(&w, 800.0, 1400.0, 400.0, 20.0), None, "하늘을 눌렀는데 건물이 골라졌다");
    }

    #[test]
    fn a_house_interior_holds_its_owner_and_stays_inside_the_house() {
        let mut w = World::new();
        w.pets[2].state_id = 0;
        let bs = buildings(&w);
        let b = *bs.iter().find(|b| b.kind == BuildingKind::Home(2)).expect("집 2");
        let mut m = Mesh::new();
        let mut inside = Vec::new();
        interior_into(&w, &b, 3.0, &mut m, &mut inside);
        assert!(m.len() > 600, "실내 매시가 너무 작다: {}", m.len());
        assert!(inside.iter().any(|i| i.pet == 2), "집 주인이 실내에 없다");
        for v in m.v.chunks(FLOATS_PER_VERTEX) {
            assert!((v[0] - b.cx).abs() < b.hx + 6.0, "실내 정점이 집에서 너무 멀다: {}", v[0]);
            assert!((v[2] - b.cz).abs() < b.hz + 6.0);
            assert!(v[1] > -1.0 && v[1] < b.top + 2.0, "실내 높이가 이상하다: {}", v[1]);
        }
    }

    #[test]
    fn every_trade_building_has_an_interior_worth_looking_at() {
        let w = World::new();
        for b in buildings(&w) {
            if matches!(b.kind, BuildingKind::Home(_) | BuildingKind::District(_)) {
                continue;
            }
            let mut m = Mesh::new();
            let mut inside = Vec::new();
            interior_into(&w, &b, 4.0, &mut m, &mut inside);
            assert!(m.len() > 300, "{} 실내가 비었다: {}", b.name(&w), m.len());
        }
    }

    #[test]
    fn every_emotion_icon_draws_a_small_mesh_above_the_head() {
        for fx in [
            "heart", "note", "bolt", "zzz", "question", "star", "sparkle", "drop", "tear",
            "exclaim", "anger", "cloud", "dots", "food", "steam",
        ] {
            let mut m = Mesh::new();
            let c = [1.0, 2.0, 3.0];
            emotion_icon(&mut m, fx, c, 0.3, 0.4, 1.1, [0.9, 0.6, 0.4]);
            assert!(m.len() > 30, "{fx} 아이콘이 너무 작다: {}", m.len());
            for v in m.v.chunks(FLOATS_PER_VERTEX) {
                assert!((v[0] - c[0]).abs() < 1.2 && (v[1] - c[1]).abs() < 1.2, "{fx} 아이콘이 너무 크다");
            }
        }
        // 모르는 이름도 반짝임 하나는 그린다(빈 손으로 돌아오지 않는다).
        let mut m = Mesh::new();
        emotion_icon(&mut m, "???", [0.0; 3], 0.3, 0.0, 0.0, [1.0; 3]);
        assert!(m.len() > 30);
    }

    #[test]
    fn icons_show_in_turns_so_fifteen_robots_do_not_clutter() {
        let mut visible = 0;
        for id in 0..crate::world::ACTOR_COUNT {
            for k in 0..24 {
                if icon_visible(id, k as f32 * 0.5, false) > 0.0 {
                    visible += 1;
                }
            }
        }
        let all = crate::world::ACTOR_COUNT * 24;
        assert!(visible > all / 4 && visible < all * 3 / 4, "아이콘 노출 비율이 이상하다: {visible}/{all}");
        assert!(icon_visible(3, 99.0, true) > 0.0, "대화 중이면 늘 보여야 한다");
    }

    #[test]
    fn a_signal_orb_flies_between_two_antennas() {
        let a = [0.0, 1.34, 0.0];
        let b = [1.6, 1.34, 0.0];
        let mut m = Mesh::new();
        signal_orbs(&mut m, a, b, 2.0, 1.0, 5.0);
        assert!(m.len() > 20, "신호 구슬이 없다");
        for v in m.v.chunks(FLOATS_PER_VERTEX) {
            assert!(v[0] > -0.4 && v[0] < 2.0, "구슬이 두 안테나 밖으로 샜다: {}", v[0]);
            assert!(v[1] > 1.2 && v[1] < 2.4, "구슬이 포물선을 벗어났다: {}", v[1]);
        }
        // 대화가 시작되기 전에는 아무것도 나오지 않는다.
        let mut m2 = Mesh::new();
        signal_orbs(&mut m2, a, b, 0.5, 1.0, 5.0);
        assert!(m2.is_empty());
    }

    #[test]
    fn the_village_robots_now_carry_emotion_icons() {
        let mut w = World::new();
        for p in w.pets.iter_mut() {
            p.state_id = 7 * 4 + 3; // 신남 · 아주
            p.pos = [0.0, 0.0, 0.0];
        }
        w.clock = 2.0;
        let plain = {
            let mut m = Mesh::new();
            robot(&mut m, [0.0, 0.0, 0.0], 0.0, &w.pets[0], false, 2.0, false);
            m.len()
        };
        let mut m = Mesh::new();
        dynamic_mesh_into(&w, &mut m);
        assert!(m.len() > plain * 2, "동적 매시에 감정 아이콘이 빠졌다");
    }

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
        // 좌표가 모두 대지·먼 산 근처에 있다(터무니없는 값이 없다).
        let mut far = 0usize;
        for v in m.v.chunks(FLOATS_PER_VERTEX) {
            assert!(v[0].abs() < 500.0 && v[1].abs() < 120.0 && v[2].abs() < 500.0, "{:?}", &v[..3]);
            if v[0].abs() > 200.0 || v[2].abs() > 200.0 {
                far += 1;
            }
        }
        // 마을 판이 허공에 뜨지 않도록 외곽 평원·강·먼 산이 실제로 들어 있어야 한다.
        assert!(far > 500, "외곽 풍경(평원·강·먼 산)이 없다: {far}");
    }

    #[test]
    fn the_outskirts_ground_the_village_and_clouds_float_above() {
        // 외곽 평원은 마을 판보다 아주 조금 아래 — 판 끝이 떠 보이지 않게 받친다.
        let m = static_mesh();
        let mut plain = 0usize;
        let mut mountain = 0usize;
        for v in m.v.chunks(FLOATS_PER_VERTEX) {
            let (x, y, z) = (v[0], v[1], v[2]);
            let r = (x * x + z * z).sqrt();
            // 외곽 평원은 y = -0.06 에 깔린 큰 원판 — 마을 판(반지름 100 남짓)보다 훨씬 멀리까지.
            if (y + 0.06).abs() < 0.005 && r > 380.0 {
                plain += 1;
            }
            if r > 200.0 && y > 8.0 {
                mountain += 1;
            }
        }
        assert!(plain > 100, "외곽 평원이 없다: {plain}");
        assert!(mountain > 50, "지평선의 먼 산이 없다: {mountain}");

        // 구름은 하늘(40m 위)에 떠 있어야 한다.
        let w = World::new();
        let d = dynamic_mesh(&w);
        let high = d
            .v
            .chunks(FLOATS_PER_VERTEX)
            .filter(|v| v[1] > 35.0)
            .count();
        assert!(high > 200, "하늘의 구름이 없다: {high}");
    }

    #[test]
    fn a_rider_is_drawn_where_the_ride_sits() {
        use crate::world::{Mode, Ride};
        let mut w = World::new();
        let rides = [Ride::Coaster, Ride::Ferris, Ride::Carousel];
        for (k, ride) in rides.iter().enumerate() {
            w.pets[k + 1].mode = Mode::Park;
            w.pets[k + 1].ride = Some(*ride);
            w.pets[k + 1].seat = 0;
        }
        let m = dynamic_mesh(&w);
        for ride in rides.iter() {
            let (pos, _) = ride.seat_pose(w.clock, 0);
            // 로봇의 눈·안테나는 스스로 빛난다(glow=1) — 기구에는 그런 정점이 없다.
            // 그래서 좌석 자리에 빛나는 정점이 있으면 로봇이 거기 앉은 것이다.
            let glow = m
                .v
                .chunks(FLOATS_PER_VERTEX)
                .filter(|v| {
                    v[9] > 0.5
                        && (v[0] - pos[0]).abs() < 0.6
                        && (v[1] - pos[1] - 0.7).abs() < 0.5
                        && (v[2] - pos[2]).abs() < 0.6
                })
                .count();
            assert!(glow > 20, "{} 좌석에 로봇이 앉아 있지 않다: {glow}개", ride.label());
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

    #[test]
    fn a_tap_near_the_head_still_selects_the_robot() {
        // 멀리서 보면 로봇이 몇 픽셀이라 손가락이 살짝 빗나간다 — 화면 거리 보조가 받아 줘야 한다.
        let mut w = World::new();
        // 다른 로봇은 멀리 치워 두고 한 마리만 화면 가운데에.
        for (i, p) in w.pets.iter_mut().enumerate() {
            if i != 3 {
                p.pos = [300.0, 0.0, 300.0];
            }
        }
        w.pets[3].pos = [cam_target().0, 0.0, cam_target().2];
        let cam = Camera::default();
        let (px, py) = cam
            .project(&w, 1080.0, 2340.0, [w.pets[3].pos[0], w.pets[3].pos[1] + 0.55, w.pets[3].pos[2]])
            .unwrap();
        // 머리에서 조금 위(이름표 자리)를 눌러도 그 로봇.
        assert_eq!(cam.pick(&w, 1080.0, 2340.0, px, py - 40.0), Some(3));
        // 반대로 아주 먼 곳은 아무도 아니다.
        assert_eq!(cam.pick(&w, 1080.0, 2340.0, px + 400.0, py + 400.0), None);
    }

    #[test]
    fn a_riding_robot_is_picked_where_the_ride_carries_it() {
        use crate::world::{Mode, Ride};
        let mut w = World::new();
        w.pets[2].mode = Mode::Park;
        w.pets[2].ride = Some(Ride::Coaster);
        w.pets[2].seat = 0;
        w.pets[2].mode_until = w.clock + 90.0;
        w.tick(1.0);
        let cam = Camera::default();
        let p = w.pets[2].pos;
        let (px, py) = cam.project(&w, 1080.0, 2340.0, [p[0], p[1] + 0.55, p[2]]).unwrap();
        assert_eq!(cam.pick(&w, 1080.0, 2340.0, px, py), Some(2), "탑승 중 로봇이 안 찍힌다");
    }

    #[test]
    fn water_is_glossy_and_grass_stays_matte() {
        let m = static_mesh();
        let mut water = 0usize;
        let mut matte = 0usize;
        let mut bad = 0usize;
        for v in m.v.chunks(FLOATS_PER_VERTEX) {
            let mat = v[10];
            if !(0.0..=1.0).contains(&mat) {
                bad += 1;
            }
            if (mat - MAT_WATER).abs() < 1e-4 {
                water += 1;
            }
            if mat == MAT_MATTE {
                matte += 1;
            }
        }
        assert_eq!(bad, 0, "재질 값이 0..1 밖이다: {bad}");
        assert!(water > 200, "강·분수 물이 물 재질이 아니다: {water}");
        assert!(matte * 4 > m.len(), "잔디·흙·천이 대부분 매트해야 한다: {matte}/{}", m.len());

        // 로봇 몸(금속)도 재질이 붙어 있어야 한다.
        let w = World::new();
        let d = dynamic_mesh(&w);
        let metal = d
            .v
            .chunks(FLOATS_PER_VERTEX)
            .filter(|v| (v[10] - MAT_METAL).abs() < 1e-4)
            .count();
        assert!(metal > 500, "로봇 몸이 금속 재질이 아니다: {metal}");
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
    fn a_gable_roof_faces_upward() {
        let mut m = Mesh::new();
        gable_roof(&mut m, 0.0, 0.0, 0.0, 1.2, 1.1, 2.0, 1.15, [0.9, 0.8, 0.7], [1.0, 1.0, 1.0]);
        let mut down = 0usize;
        for (i, v) in m.v.chunks(FLOATS_PER_VERTEX).enumerate() {
            if v[3] * v[3] + v[4] * v[4] + v[5] * v[5] < 0.5 {
                continue;
            }
            if v[4] < -0.20 {
                down += 1;
                if i < 30 {
                    eprintln!("아래를 보는 면: 법선 {:?}", &v[3..6]);
                }
            }
        }
        // 아래를 보는 면은 처마 단면뿐이어야 한다(전체 정점의 1/3 미만).
        assert!(down * 3 < m.len(), "지붕 법선이 아래를 본다: {down}/{}", m.len());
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
