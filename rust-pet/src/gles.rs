//! 안드로이드 OpenGL ES 3.0 렌더러 `v2.3.0` — **외부 크레이트 0개**로 `libGLESv2.so` 의 C 함수를
//! 직접 선언해 쓴다. 화면(`GLSurfaceView`)의 GL 스레드에서 매 프레임 [`frame`] 이 불린다.
//!
//! * 정적 매시(마을·트랙·놀이공원)는 처음 한 번 GPU 에 올리고,
//! * 동적 매시(로봇·자동차·집·놀이기구)는 매 프레임 새로 만들어 `glBufferSubData` 로 갈아 끼운다.
//! * **두 패스**: 태양 시점의 깊이 텍스처(그림자 맵 2048²)를 먼저 채운 뒤, 메인 패스에서
//!   태양광 + 하늘/땅 반구광 + 반사광 하이라이트 + 그림자(PCF 3×3)로 그린다.
//! * 색은 저자 색(sRGB) → 제곱(선형화) → 조명 → 제곱근(파스텔 톤) — 화사하고 부드럽다.
//!
//! PC 에서는 GL 호출이 빈 함수로 바뀌어 카메라·투영·조명 수학만 시험할 수 있다.

use std::ffi::c_char;
use std::sync::Mutex;

use crate::scene::{self, Camera, Mesh, FLOATS_PER_VERTEX, STRIDE};
use crate::world::World;

// ---------------------------------------------------------------- GL 상수

const GL_DEPTH_BUFFER_BIT: u32 = 0x0100;
const GL_COLOR_BUFFER_BIT: u32 = 0x4000;
const GL_TRIANGLES: u32 = 0x0004;
const GL_DEPTH_TEST: u32 = 0x0B71;
const GL_CULL_FACE: u32 = 0x0B44;
const GL_BACK: u32 = 0x0405;
const GL_LEQUAL: u32 = 0x0203;
const GL_FLOAT: u32 = 0x1406;
const GL_ARRAY_BUFFER: u32 = 0x8892;
const GL_STATIC_DRAW: u32 = 0x88E4;
const GL_DYNAMIC_DRAW: u32 = 0x88E8;
const GL_VERTEX_SHADER: u32 = 0x8B31;
const GL_FRAGMENT_SHADER: u32 = 0x8B30;
const GL_COMPILE_STATUS: u32 = 0x8B81;
const GL_LINK_STATUS: u32 = 0x8B82;

// 그림자 맵 · 텍스처
const GL_FRAMEBUFFER: u32 = 0x8D40;
const GL_FRAMEBUFFER_COMPLETE: u32 = 0x8CD5;
const GL_DEPTH_ATTACHMENT: u32 = 0x8D00;
const GL_TEXTURE_2D: u32 = 0x0DE1;
const GL_TEXTURE0: u32 = 0x84C0;
const GL_TEXTURE_MIN_FILTER: u32 = 0x2801;
const GL_TEXTURE_MAG_FILTER: u32 = 0x2800;
const GL_TEXTURE_WRAP_S: u32 = 0x2802;
const GL_TEXTURE_WRAP_T: u32 = 0x2803;
const GL_NEAREST: u32 = 0x2600;
const GL_CLAMP_TO_EDGE: u32 = 0x812F;
const GL_DEPTH_COMPONENT24: i32 = 0x81A6;
const GL_DEPTH_COMPONENT: u32 = 0x1902;
const GL_UNSIGNED_INT: u32 = 0x1405;
const GL_NONE: u32 = 0;

// ---------------------------------------------------------------- 조명 상수
//
// 렌더러(GLSL)와 소프트웨어 미리보기(`snapshot3d`)·시험이 **같은 값**을 쓴다.
// 색은 저자 색(0..1 sRGB)이고, 셰이더가 제곱해 선형으로 만든 뒤 더하고 마지막에 제곱근으로 되돌린다.

/// 태양이 있는 쪽(정규화 전) — 남서쪽 하늘에서 마을을 비춘다.
pub const SUN_DIR: [f32; 3] = [0.44, 0.60, 0.68];
/// 태양빛 색(따뜻한 흰색)
pub const SUN_COLOR: [f32; 3] = [1.00, 0.96, 0.88];
/// 태양빛 세기
pub const SUN_STRENGTH: f32 = 0.92;
/// 하늘 반사광(위에서 내려오는 빛) — 살짝 푸르다
pub const SKY_AMBIENT: [f32; 3] = [0.42, 0.50, 0.62];
/// 땅 반사광(아래에서 올라오는 빛) — 따뜻하다
pub const GROUND_AMBIENT: [f32; 3] = [0.38, 0.34, 0.28];
/// 반구광의 전체 세기
pub const AMBIENT: f32 = 0.50;
/// 반사광 하이라이트 세기(매트한 면의 바탕값) — 재질이 금속·물일수록 셰이더가 더 세게 준다.
pub const SPECULAR: f32 = 0.06;
/// 금속·물의 반사광 최대 세기
pub const SPECULAR_MAX: f32 = 0.95;
/// 밝기 보정 — 0.5 면 제곱근(파스텔), 1.0 이면 보정 없음.
pub const GAMMA_POW: f32 = 0.5;
/// 거리 안개 시작(월드 단위)과 계수.
///
/// v2.3.0 부터 마을 밖으로 **외곽 평원·강·먼 산**이 이어지므로, 안개를 조금 일찍
/// 시작해 먼 풍경이 지평선 색으로 은은하게 섞이도록 맞췄다(마을은 150 아래라 영향 없음).
pub const FOG_START: f32 = 160.0;
pub const FOG_K: f32 = 0.0032;

/// 그림자 맵 한 변(픽셀) — 2048 이면 마을이 가까울 때 텍셀 3cm 대로 또렷하다.
pub const SHADOW_SIZE: i32 = 2048;
/// 태양 시점으로 장면을 담는 거리 — 그림자 맵의 절반 폭(월드 단위)을 카메라 거리에 맞춘다.
/// 너무 넓으면 텍셀이 커져 그림자 가장자리가 계단처럼 뭉개지므로 화면에 보이는 만큼만 담는다.
pub fn shadow_half_extent(dist: f32) -> f32 {
    (16.0 + dist * 0.30).clamp(24.0, 110.0)
}

fn v3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn v3m(a: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn v3mul(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] * b[0], a[1] * b[1], a[2] * b[2]]
}
fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// 태양 방향(단위 벡터).
pub fn sun_dir() -> [f32; 3] {
    let n = dot3(SUN_DIR, SUN_DIR).sqrt().max(1e-6);
    v3m(SUN_DIR, 1.0 / n)
}

fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// 한 조각의 색 — 셰이더의 메인 패스와 **같은 계산**을 러스트로 한 것.
/// `shadow` 는 0(완전 그늘)..1(햇빛). 결과는 화면에 나갈 값(0..1).
pub fn shade_color(albedo: [f32; 3], normal: [f32; 3], shadow: f32) -> [f32; 3] {
    let n_len = dot3(normal, normal).sqrt().max(1e-6);
    let n = v3m(normal, 1.0 / n_len);
    let sun = sun_dir();
    let ndl = dot3(n, sun).max(0.0) * shadow.clamp(0.0, 1.0);
    // 반구광 — 위를 보면 하늘색, 아래를 보면 땅색
    let hemi = mix3(GROUND_AMBIENT, SKY_AMBIENT, 0.5 + 0.5 * n[1]);
    let ambient = v3m(hemi, AMBIENT);
    let sun_light = v3m(SUN_COLOR, SUN_STRENGTH * (0.16 + 0.84 * ndl));
    let light = v3(ambient, sun_light);
    let lin = v3mul(v3mul(albedo, albedo), light);
    [
        lin[0].max(0.0).powf(GAMMA_POW),
        lin[1].max(0.0).powf(GAMMA_POW),
        lin[2].max(0.0).powf(GAMMA_POW),
    ]
}

/// 안개 — 화면에 나갈 색에 거리만큼 하늘색을 섞는다.
pub fn fog_mix(c: [f32; 3], dist: f32, fog: [f32; 3]) -> [f32; 3] {
    let f = ((dist - FOG_START) * FOG_K).clamp(0.0, 1.0);
    mix3(c, fog, f)
}

/// 반사가 비추는 하늘 — 셰이더의 `sky_color` 와 같은 식(지평선 → 꼭대기, 태양 쪽은 밝게).
pub fn sky_color(dir: [f32; 3], sky_top: [f32; 3], horizon: [f32; 3], sun_col: [f32; 3], sun: [f32; 3]) -> [f32; 3] {
    let up = (dir[1] * 0.5 + 0.5).clamp(0.0, 1.0);
    let t = smoothstep(0.48, 1.0, up);
    let mut c = mix3(horizon, sky_top, t);
    let sl = dot3(dir, sun).max(0.0);
    let g = sl.powf(8.0) * 0.20;
    c = v3(c, v3m(sun_col, g));
    c
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a).abs().max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// 한 프래그먼트의 색 — **셰이더의 main() 과 같은 식**을 러스트로 둔 것(v2.3.2 RT 느낌).
///
/// 소프트웨어 미리보기(`snapshot3d`)와 시험이 이 함수를 쓴다. GLSL 과 어긋나지 않게
/// 재질·프레넬·스페큘러·대기 산란·발광·안개 순서를 똑같이 둔다.
#[allow(clippy::too_many_arguments)]
pub fn shade_surface(
    albedo: [f32; 3],
    normal: [f32; 3],
    mat: f32,
    world: [f32; 3],
    eye: [f32; 3],
    shadow: f32,
    glow: f32,
    sky_top: [f32; 3],
    horizon: [f32; 3],
    sun_col: [f32; 3],
) -> [f32; 3] {
    let sun = sun_dir();
    let mut n = normalize3(normal);
    let gloss = mat.clamp(0.0, 1.0);
    let wet = smoothstep(0.86, 1.0, gloss);
    if wet > 0.001 {
        let p1 = world[0] * 0.85 + world[2] * 0.62;
        let p2 = world[0] * 0.33 - world[2] * 0.51 + 1.7;
        let dx = 0.85 * p1.cos() + 0.33 * p2.cos();
        let dz = 0.62 * p1.cos() - 0.51 * p2.cos();
        n = normalize3(v3(n, [dx * 0.030 * wet, 0.0, dz * 0.030 * wet]));
    }
    let view = normalize3([eye[0] - world[0], eye[1] - world[1], eye[2] - world[2]]);
    let ndl = dot3(n, sun).max(0.0) * shadow;
    let hemi = mix3(GROUND_AMBIENT, SKY_AMBIENT, 0.5 + 0.5 * n[1]);
    let light = v3(
        v3m(hemi, AMBIENT),
        v3m(SUN_COLOR, SUN_STRENGTH * (0.16 + 0.84 * ndl)),
    );
    let lin = v3mul(v3mul(albedo, albedo), light);
    let mut c = lin;

    // 재질이 있는 면(물·금속·유리)만 — 셰이더의 `if (gloss > 0.01)` 과 같다.
    if gloss > 0.01 {
        // 프레넬 환경 반사
        let ndv = dot3(n, view).clamp(0.0, 1.0);
        let fres = (1.0 - ndv).powf(5.0);
        let refl_k = ((0.03 + 0.97 * fres) * gloss).clamp(0.0, 0.72);
        let rdir = [
            -view[0] + 2.0 * ndv * n[0],
            -view[1] + 2.0 * ndv * n[1],
            -view[2] + 2.0 * ndv * n[2],
        ];
        // 셰이더와 같게 — 하늘 색을 제곱해 선형으로 만든 뒤 섞는다.
        let env = sky_color(rdir, sky_top, horizon, sun_col, sun);
        c = mix3(c, v3m(v3mul(env, env), 0.94), refl_k);

        // 태양 스페큘러
        let half_v = normalize3(v3(view, sun));
        let ndh = dot3(n, half_v).max(0.0);
        let expo = 12.0 + (160.0 - 12.0) * gloss;
        let spec_k = SPECULAR + (SPECULAR_MAX - SPECULAR) * gloss;
        c = v3(c, v3m(sun_col, ndh.powf(expo) * spec_k * shadow));
        c = v3(c, v3m(sun_col, ndh.powf(9.0) * 0.06 * gloss * shadow));
    }

    // 지평선 대기 산란
    let to_frag = normalize3([world[0] - eye[0], world[1] - eye[1], world[2] - eye[2]]);
    let glare = dot3(to_frag, sun).max(0.0).powf(12.0);
    c = v3(c, v3m(sun_col, glare * 0.16));

    // 발광
    c = mix3(c, v3m(v3mul(albedo, albedo), 1.40), glow.clamp(0.0, 1.0));

    let d = ((world[0] - eye[0]).powi(2) + (world[1] - eye[1]).powi(2) + (world[2] - eye[2]).powi(2)).sqrt();
    let c = [
        c[0].max(0.0).powf(GAMMA_POW),
        c[1].max(0.0).powf(GAMMA_POW),
        c[2].max(0.0).powf(GAMMA_POW),
    ];
    fog_mix(c, d, horizon)
}

fn normalize3(a: [f32; 3]) -> [f32; 3] {
    let n = dot3(a, a).sqrt().max(1e-6);
    v3m(a, 1.0 / n)
}

// ---------------------------------------------------------------- C FFI

#[cfg(target_os = "android")]
#[allow(dead_code, non_snake_case)]
mod sys {
    use std::ffi::{c_char, c_void};

    #[link(name = "GLESv2")]
    extern "C" {
        pub fn glClearColor(r: f32, g: f32, b: f32, a: f32);
        pub fn glClear(mask: u32);
        pub fn glViewport(x: i32, y: i32, w: i32, h: i32);
        pub fn glEnable(cap: u32);
        pub fn glDisable(cap: u32);
        pub fn glDepthFunc(f: u32);
        pub fn glDepthMask(flag: u8);
        pub fn glCullFace(m: u32);
        pub fn glCreateShader(t: u32) -> u32;
        pub fn glShaderSource(s: u32, count: i32, src: *const *const c_char, len: *const i32);
        pub fn glCompileShader(s: u32);
        pub fn glGetShaderiv(s: u32, name: u32, out: *mut i32);
        pub fn glGetShaderInfoLog(s: u32, max: i32, len: *mut i32, log: *mut c_char);
        pub fn glCreateProgram() -> u32;
        pub fn glAttachShader(p: u32, s: u32);
        pub fn glLinkProgram(p: u32);
        pub fn glGetProgramiv(p: u32, name: u32, out: *mut i32);
        pub fn glUseProgram(p: u32);
        pub fn glGetUniformLocation(p: u32, name: *const c_char) -> i32;
        pub fn glUniformMatrix4fv(loc: i32, count: i32, transpose: u8, v: *const f32);
        pub fn glUniform3f(loc: i32, x: f32, y: f32, z: f32);
        pub fn glUniform1f(loc: i32, v: f32);
        pub fn glUniform1i(loc: i32, v: i32);
        pub fn glGenBuffers(n: i32, out: *mut u32);
        pub fn glBindBuffer(target: u32, buf: u32);
        pub fn glBufferData(target: u32, size: isize, data: *const c_void, usage: u32);
        pub fn glBufferSubData(target: u32, offset: isize, size: isize, data: *const c_void);
        pub fn glEnableVertexAttribArray(i: u32);
        pub fn glDisableVertexAttribArray(i: u32);
        pub fn glVertexAttribPointer(i: u32, size: i32, ty: u32, normalized: u8, stride: i32, ptr: *const c_void);
        pub fn glDrawArrays(mode: u32, first: i32, count: i32);
        // 텍스처 · 프레임버퍼(그림자 맵)
        pub fn glGenTextures(n: i32, out: *mut u32);
        pub fn glBindTexture(target: u32, tex: u32);
        pub fn glActiveTexture(unit: u32);
        pub fn glTexImage2D(
            target: u32,
            level: i32,
            internal: i32,
            width: i32,
            height: i32,
            border: i32,
            format: u32,
            ty: u32,
            pixels: *const c_void,
        );
        pub fn glTexParameteri(target: u32, name: u32, value: i32);
        pub fn glGenFramebuffers(n: i32, out: *mut u32);
        pub fn glBindFramebuffer(target: u32, fbo: u32);
        pub fn glFramebufferTexture2D(target: u32, attachment: u32, textarget: u32, tex: u32, level: i32);
        pub fn glCheckFramebufferStatus(target: u32) -> u32;
        pub fn glDrawBuffers(n: i32, bufs: *const u32);
    }
}

#[cfg(not(target_os = "android"))]
#[allow(dead_code, non_snake_case, clippy::missing_safety_doc, unused_variables)]
mod sys {
    // PC 시험용 빈 구현 — 수학·매시는 그대로 검사할 수 있다.
    use std::ffi::{c_char, c_void};
    pub unsafe fn glClearColor(_r: f32, _g: f32, _b: f32, _a: f32) {}
    pub unsafe fn glClear(_m: u32) {}
    pub unsafe fn glViewport(_x: i32, _y: i32, _w: i32, _h: i32) {}
    pub unsafe fn glEnable(_c: u32) {}
    pub unsafe fn glDisable(_c: u32) {}
    pub unsafe fn glDepthFunc(_f: u32) {}
    pub unsafe fn glDepthMask(_f: u8) {}
    pub unsafe fn glCullFace(_m: u32) {}
    pub unsafe fn glCreateShader(_t: u32) -> u32 {
        1
    }
    pub unsafe fn glShaderSource(_s: u32, _c: i32, _src: *const *const c_char, _l: *const i32) {}
    pub unsafe fn glCompileShader(_s: u32) {}
    pub unsafe fn glGetShaderiv(_s: u32, _n: u32, out: *mut i32) {
        if !out.is_null() {
            *out = 1
        }
    }
    pub unsafe fn glGetShaderInfoLog(_s: u32, _m: i32, _l: *mut i32, _log: *mut c_char) {}
    pub unsafe fn glCreateProgram() -> u32 {
        1
    }
    pub unsafe fn glAttachShader(_p: u32, _s: u32) {}
    pub unsafe fn glLinkProgram(_p: u32) {}
    pub unsafe fn glGetProgramiv(_p: u32, _n: u32, out: *mut i32) {
        if !out.is_null() {
            *out = 1
        }
    }
    pub unsafe fn glUseProgram(_p: u32) {}
    pub unsafe fn glGetUniformLocation(_p: u32, _n: *const c_char) -> i32 {
        -1
    }
    pub unsafe fn glUniformMatrix4fv(_l: i32, _c: i32, _t: u8, _v: *const f32) {}
    pub unsafe fn glUniform3f(_l: i32, _x: f32, _y: f32, _z: f32) {}
    pub unsafe fn glUniform1f(_l: i32, _v: f32) {}
    pub unsafe fn glUniform1i(_l: i32, _v: i32) {}
    pub unsafe fn glGenBuffers(_n: i32, out: *mut u32) {
        if !out.is_null() {
            *out = 0
        }
    }
    pub unsafe fn glBindBuffer(_t: u32, _b: u32) {}
    pub unsafe fn glBufferData(_t: u32, _s: isize, _d: *const c_void, _u: u32) {}
    pub unsafe fn glBufferSubData(_t: u32, _o: isize, _s: isize, _d: *const c_void) {}
    pub unsafe fn glEnableVertexAttribArray(_i: u32) {}
    pub unsafe fn glDisableVertexAttribArray(_i: u32) {}
    pub unsafe fn glVertexAttribPointer(_i: u32, _s: i32, _t: u32, _n: u8, _st: i32, _p: *const c_void) {}
    pub unsafe fn glDrawArrays(_m: u32, _f: i32, _c: i32) {}
    pub unsafe fn glGenTextures(_n: i32, out: *mut u32) {
        if !out.is_null() {
            *out = 0
        }
    }
    pub unsafe fn glBindTexture(_t: u32, _tex: u32) {}
    pub unsafe fn glActiveTexture(_u: u32) {}
    pub unsafe fn glTexImage2D(
        _t: u32,
        _l: i32,
        _i: i32,
        _w: i32,
        _h: i32,
        _b: i32,
        _f: u32,
        _ty: u32,
        _p: *const c_void,
    ) {
    }
    pub unsafe fn glTexParameteri(_t: u32, _n: u32, _v: i32) {}
    pub unsafe fn glGenFramebuffers(_n: i32, out: *mut u32) {
        if !out.is_null() {
            *out = 0
        }
    }
    pub unsafe fn glBindFramebuffer(_t: u32, _f: u32) {}
    pub unsafe fn glFramebufferTexture2D(_t: u32, _a: u32, _tt: u32, _tex: u32, _l: i32) {}
    pub unsafe fn glCheckFramebufferStatus(_t: u32) -> u32 {
        0x8CD5
    }
    pub unsafe fn glDrawBuffers(_n: i32, _b: *const u32) {}
}

// ---------------------------------------------------------------- 셰이더

const VS_MAIN: &str = "\
#version 300 es
layout(location = 0) in vec3 aPos;
layout(location = 1) in vec3 aNormal;
layout(location = 2) in vec3 aColor;
layout(location = 3) in float aGlow;
layout(location = 4) in float aMat;
uniform mat4 uMvp;
out vec3 vNormal;
out vec3 vColor;
out vec3 vWorld;
out float vGlow;
out float vMat;
void main() {
    vNormal = aNormal;
    vColor = aColor;
    vWorld = aPos;
    vGlow = aGlow;
    vMat = aMat;
    gl_Position = uMvp * vec4(aPos, 1.0);
}
";

/// 그림자 패스 — 깊이만 쓴다(색 없음).
const VS_DEPTH: &str = "\
#version 300 es
layout(location = 0) in vec3 aPos;
uniform mat4 uMvp;
void main() {
    gl_Position = uMvp * vec4(aPos, 1.0);
}
";

const FS_DEPTH: &str = "\
#version 300 es
precision mediump float;
void main() {
}
";

/// 하늘 — 화면을 덮는 그라데이션(위는 맑은 파랑, 아래로 갈수록 밝은 살구빛 수평선).
const VS_SKY: &str = "\
#version 300 es
out vec2 vUv;
void main() {
    vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    vUv = p;
    gl_Position = vec4(p * 2.0 - 1.0, 1.0, 1.0);
}
";

const FS_SKY: &str = "\
#version 300 es
precision mediump float;
in vec2 vUv;
uniform vec3 uTop;
uniform vec3 uHorizon;
uniform vec3 uBottom;
out vec4 outColor;
void main() {
    float t = clamp(vUv.y, 0.0, 1.0);
    vec3 c = mix(uBottom, mix(uHorizon, uTop, smoothstep(0.0, 0.55, t)), smoothstep(0.0, 0.18, t));
    outColor = vec4(c, 1.0);
}
";

/// 메인 패스 — 태양광 + 반구광 + 그림자(PCF 3×3) + **준-레이트레이싱 느낌의 반사**.
///
/// v2.3.2 의 RT 느낌 효과(추가 패스 없이 프래그먼트 셰이더 안에서):
/// * **프레넬 환경 반사** — 시선이 표면을 스치는 각도일수록 하늘을 더 비춘다. 물(강·분수)은
///   잔물결로 반사 방향이 흔들리고, 금속 로봇·자동차는 또렷하게, 유리창은 옅게 비친다.
///   잔디·흙·천은 재질 0(매트)이라 거의 비추지 않는다 — `scene::MAT_*`.
/// * **태양 스페큘러** — 재질이 강할수록 좁고 밝은 하이라이트(Blinn-Phong 지수 12 → 160).
/// * **지평선 대기 산란** — 반사와 안개가 지평선에서 태양 쪽으로 밝게 번지고, 태양을 마주 보는
///   방향에 옅은 빛무리가 생긴다.
/// * **발광 글로우** — 로봇 눈·가슴 LED·가로등·헤드라이트는 빛을 받지 않고 스스로 밝게 빛난다.
fn fragment_source() -> String {
    format!(
        "\
#version 300 es
precision highp float;
in vec3 vNormal;
in vec3 vColor;
in vec3 vWorld;
in float vGlow;
in float vMat;
uniform vec3 uEye;
uniform vec3 uFog;
uniform vec3 uSun;
uniform vec3 uSunCol;
uniform vec3 uSkyTop;
uniform vec3 uSkyAmb;
uniform vec3 uGroundAmb;
uniform float uShadowOn;
uniform float uShadowTexel;
uniform float uShadowWorld;
uniform mat4 uLightVp;
uniform sampler2D uShadow;
out vec4 outColor;

// 광원 시점 깊이와 비교해 햇빛이 닿는지 본다 — 3×3 PCF 로 가장자리를 부드럽게.
float sunlight(vec3 wp, vec3 n) {{
    if (uShadowOn < 0.5) return 1.0;
    // 법선 방향으로 한 텍셀만큼 밀어 자기 그림자(아크네)를 없앤다.
    float off = 1.6 * uShadowWorld;
    vec3 p = wp + n * off + uSun * off * 0.5;
    vec4 lp = uLightVp * vec4(p, 1.0);
    vec3 q = lp.xyz / max(lp.w, 1e-4) * 0.5 + 0.5;
    if (q.x < 0.001 || q.x > 0.999 || q.y < 0.001 || q.y > 0.999 || q.z > 1.0) return 1.0;
    float bias = 0.00035;
    float sum = 0.0;
    // 3×3 PCF — 계단처럼 뭉개지지 않고 가장자리가 부드럽다.
    sum += step(q.z - bias, texture(uShadow, q.xy + vec2(-1.0, -1.0) * uShadowTexel).r);
    sum += step(q.z - bias, texture(uShadow, q.xy + vec2( 0.0, -1.0) * uShadowTexel).r);
    sum += step(q.z - bias, texture(uShadow, q.xy + vec2( 1.0, -1.0) * uShadowTexel).r);
    sum += step(q.z - bias, texture(uShadow, q.xy + vec2(-1.0,  0.0) * uShadowTexel).r);
    sum += step(q.z - bias, texture(uShadow, q.xy + vec2( 0.0,  0.0) * uShadowTexel).r);
    sum += step(q.z - bias, texture(uShadow, q.xy + vec2( 1.0,  0.0) * uShadowTexel).r);
    sum += step(q.z - bias, texture(uShadow, q.xy + vec2(-1.0,  1.0) * uShadowTexel).r);
    sum += step(q.z - bias, texture(uShadow, q.xy + vec2( 0.0,  1.0) * uShadowTexel).r);
    sum += step(q.z - bias, texture(uShadow, q.xy + vec2( 1.0,  1.0) * uShadowTexel).r);
    return sum / 9.0;
}}

// 반사가 비추는 하늘 — 지평선(uFog)에서 꼭대기(uSkyTop)로, 태양 쪽은 밝게 번진다.
vec3 sky_color(vec3 d) {{
    float up = clamp(d.y * 0.5 + 0.5, 0.0, 1.0);
    vec3 c = mix(uFog, uSkyTop, smoothstep(0.48, 1.0, up));
    // sl^8 — pow 대신 곱셈(mobile GPU 에서 훨씬 싸다).
    float sl = max(dot(d, uSun), 0.0);
    float s2 = sl * sl;
    float s4 = s2 * s2;
    float s8 = s4 * s4;
    c += uSunCol * s8 * 0.20;
    return c;
}}

void main() {{
    vec3 n = normalize(vNormal);
    vec3 sun = normalize(uSun);
    vec3 view = normalize(uEye - vWorld);
    float gloss = clamp(vMat, 0.0, 1.0);
    float wet = smoothstep(0.86, 1.0, gloss);
    // 물 — 바람에 잔물결. 법선을 조금 흔들어 반사·하이라이트가 살아 움직이게.
    if (wet > 0.001) {{
        float p1 = vWorld.x * 0.85 + vWorld.z * 0.62;
        float p2 = vWorld.x * 0.33 - vWorld.z * 0.51 + 1.7;
        float dx = 0.85 * cos(p1) + 0.33 * cos(p2);
        float dz = 0.62 * cos(p1) - 0.51 * cos(p2);
        n = normalize(n + vec3(dx, 0.0, dz) * 0.030 * wet);
    }}
    float sh = sunlight(vWorld, n);
    float ndl = max(dot(n, sun), 0.0) * sh;
    vec3 hemi = mix(uGroundAmb, uSkyAmb, 0.5 + 0.5 * n.y);
    vec3 light = hemi * {ambient:.6} + uSun * {strength:.6} * (0.16 + 0.84 * ndl);
    // 저자 색을 제곱해 선형으로 — 마지막에 제곱근으로 되돌린다.
    vec3 albedo = vColor * vColor;
    vec3 c = albedo * light;

    // ---- 재질이 있는 면(물·금속·유리)만 반사·스페큘러를 계산한다.
    //      화면의 대부분인 잔디·흙은 이 갈래를 그냥 지나가 60fps 에 부담이 없다.
    if (gloss > 0.01) {{
        // 프레넬 — 시선이 스칠수록 강하다(f^5 을 곱셈으로).
        float ndv = clamp(dot(n, view), 0.0, 1.0);
        float f1 = 1.0 - ndv;
        float f2 = f1 * f1;
        float fres = f2 * f2 * f1;
        float reflK = clamp((0.03 + 0.97 * fres) * gloss, 0.0, 0.72);
        // 하늘 색은 저자 색(sRGB)이라 제곱해 선형으로 만든 뒤 섞는다 — 마지막 제곱근이 되돌린다.
        vec3 env = sky_color(reflect(-view, n));
        c = mix(c, env * env * 0.94, reflK);

        // 태양 반짝임 — 재질이 강할수록 좁고 세다
        vec3 halfV = normalize(view + sun);
        float ndh = max(dot(n, halfV), 0.0);
        float expo = mix(12.0, 160.0, gloss);
        float specK = mix({specular:.6}, {specular_max:.6}, gloss);
        c += uSunCol * pow(ndh, expo) * specK * sh;
        // 유리·금속의 넓고 부드러운 두 번째 하이라이트(ndh^9 — 곱셈으로)
        float n2 = ndh * ndh;
        float n4 = n2 * n2;
        float n8 = n4 * n4;
        c += uSunCol * (n8 * ndh) * 0.06 * gloss * sh;
    }}

    float d = length(vWorld - uEye);
    // ---- 지평선 대기 산란 — 태양을 마주 보는 쪽에 옅은 빛무리(x^12 — 곱셈으로)
    vec3 toFrag = normalize(vWorld - uEye);
    float facing = dot(toFrag, sun);
    if (facing > 0.0) {{
        float g2 = facing * facing;
        float g4 = g2 * g2;
        c += uSunCol * (g4 * g4 * g4) * 0.16;
    }}

    // ---- 발광(로봇 눈·LED·가로등)은 빛을 받지 않고 스스로 빛난다
    float glow = clamp(vGlow, 0.0, 1.0);
    c = mix(c, vColor * vColor * 1.40, glow);

    c = pow(max(c, vec3(0.0)), vec3({gamma:.6}));
    float f = clamp((d - {fog_start:.6}) * {fog_k:.6}, 0.0, 1.0);
    outColor = vec4(mix(c, uFog, f), 1.0);
}}
",
        // 반드시 `{:.6}` — `{}` 는 240.0 을 ``240``(정수 리터럴)로 찍어
        // `float - int` 가 되고, GLSL ES 3.00(Qualcomm Adreno)은 암묵 형변환을 거부해
        // 셰이더 컴파일이 통째로 실패한다(화면 전체가 검게 나오던 원인).
        ambient = AMBIENT,
        strength = SUN_STRENGTH,
        specular = SPECULAR,
        specular_max = SPECULAR_MAX,
        gamma = GAMMA_POW,
        fog_start = FOG_START,
        fog_k = FOG_K,
    )
}

// ---------------------------------------------------------------- 렌더러 상태

struct Program {
    id: u32,
    uniforms: Vec<(i32, i32)>,
}

impl Program {
    fn loc(&self, i: usize) -> i32 {
        self.uniforms.get(i).map(|u| u.1).unwrap_or(-1)
    }
}

/// 셰이더 프로그램 하나를 만들고, 이름 붙은 uniform 위치를 모아 둔다.
fn program(vs: &str, fs: &str, names: &[&str]) -> Option<Program> {
    let v = compile(GL_VERTEX_SHADER, vs);
    let f = compile(GL_FRAGMENT_SHADER, fs);
    if v == 0 || f == 0 {
        return None;
    }
    unsafe {
        let p = sys::glCreateProgram();
        sys::glAttachShader(p, v);
        sys::glAttachShader(p, f);
        sys::glLinkProgram(p);
        let mut ok = 0;
        sys::glGetProgramiv(p, GL_LINK_STATUS, &mut ok);
        if ok == 0 {
            return None;
        }
        let mut uniforms = Vec::with_capacity(names.len());
        for (i, n) in names.iter().enumerate() {
            let c = std::ffi::CString::new(*n).unwrap_or_default();
            uniforms.push((i as i32, sys::glGetUniformLocation(p, c.as_ptr())));
        }
        Some(Program { id: p, uniforms })
    }
}

// 메인 프로그램 uniform 번호
const U_MVP: usize = 0;
const U_EYE: usize = 1;
const U_FOG: usize = 2;
const U_SUN: usize = 3;
const U_SKYAMB: usize = 4;
const U_GROUNDAMB: usize = 5;
const U_SHADOWON: usize = 6;
const U_SHADOWTEXEL: usize = 7;
const U_LIGHTVP: usize = 8;
const U_SHADOW: usize = 9;
const U_SHADOWWORLD: usize = 10;
const U_SUNCOL: usize = 11;
const U_SKYTOP: usize = 12;

struct Renderer {
    main: Program,
    depth: Program,
    sky: Program,
    static_vbo: u32,
    static_count: i32,
    dyn_vbo: u32,
    dyn_capacity: usize,
    /// 매 프레임 비워 다시 채우는 동적 매시 — 힙 할당을 되풀이하지 않는다.
    dyn_mesh: Mesh,
    /// 집·차고 차처럼 **가끔만** 바뀌는 매시 — 서명이 달라질 때만 다시 올린다.
    slow_vbo: u32,
    slow_capacity: usize,
    slow_mesh: Mesh,
    slow_count: i32,
    slow_key: u64,
    shadow_fbo: u32,
    shadow_tex: u32,
    shadow_size: i32,
    shadow_ok: bool,
    width: i32,
    height: i32,
    failed: bool,
}

fn renderer() -> &'static Mutex<Option<Renderer>> {
    static R: Mutex<Option<Renderer>> = Mutex::new(None);
    &R
}

fn camera() -> &'static Mutex<Option<Camera>> {
    static C: Mutex<Option<Camera>> = Mutex::new(None);
    &C
}

/// 지금 카메라(없으면 기본 마을 시점을 만들어 둔다).
fn cam() -> Camera {
    let mut g = camera().lock().unwrap_or_else(|e| e.into_inner());
    if g.is_none() {
        *g = Some(scene::home_camera());
    }
    g.unwrap_or_default()
}

/// 마지막으로 그린 화면의 행렬 — 이름표·말풍선·고르기를 월드 잠금 없이 하기 위해 남긴다.
#[derive(Clone)]
struct View {
    mvp: [f32; 16],
    width: f32,
    height: f32,
}

/// 실내에 세워 둔 로봇들 — 프레임이 끝나면 여기에 남겨 두고, 탭 고르기·이름표가 쓴다.
fn inside_cache() -> &'static Mutex<Vec<scene::Inside>> {
    static I: Mutex<Vec<scene::Inside>> = Mutex::new(Vec::new());
    &I
}

fn set_inside(v: &[scene::Inside]) {
    if let Ok(mut g) = inside_cache().lock() {
        g.clear();
        g.extend_from_slice(v);
    }
}

fn inside_now() -> Vec<scene::Inside> {
    inside_cache().lock().map(|g| g.clone()).unwrap_or_default()
}

/// 건물 실내로 들어간다 / 나온다(v2.4.0).
///
/// `index` 는 `scene::buildings()` 순서의 번호, `-1` 이면 마을로 나온다.
/// 들어갈 때는 마을 시점·1인칭·돌린 각도를 모두 그 건물 기준으로 다시 잡는다.
pub fn enter_interior(w: &World, index: i32) -> i32 {
    let mut c = cam();
    if index < 0 {
        c.exit_interior();
        set_inside(&[]);
        if let Ok(mut g) = camera().lock() {
            *g = Some(c);
        }
        return -1;
    }
    let bs = scene::buildings(w);
    let i = index as usize;
    let Some(b) = bs.get(i) else {
        return -1;
    };
    c.enter_interior(i, b);
    if let Ok(mut g) = camera().lock() {
        *g = Some(c);
    }
    i as i32
}

/// 지금 실내를 보고 있으면 그 건물 번호.
pub fn interior_index() -> i32 {
    cam().interior.map(|i| i.index as i32).unwrap_or(-1)
}

/// 화면 좌표에 있는 건물 — 로봇이 찍히지 않았을 때 쓴다.
pub fn pick_building(w: &World, sx: f32, sy: f32) -> i32 {
    let (w_px, h_px) = screen_size();
    cam().pick_building(w, w_px, h_px, sx, sy).map(|i| i as i32).unwrap_or(-1)
}

fn view() -> &'static Mutex<Option<View>> {
    static V: Mutex<Option<View>> = Mutex::new(None);
    &V
}

/// 화면이 새로 만들어졌을 때(또는 복귀했을 때) 한 번 — GPU 자원을 새로 잡는다.
pub fn reset() {
    if let Ok(mut r) = renderer().lock() {
        *r = None;
    }
}

fn compile(kind: u32, src: &str) -> u32 {
    let c = std::ffi::CString::new(src).unwrap_or_default();
    unsafe {
        let sh = sys::glCreateShader(kind);
        let ptr = c.as_ptr();
        sys::glShaderSource(sh, 1, &ptr, std::ptr::null());
        sys::glCompileShader(sh);
        let mut ok = 0;
        sys::glGetShaderiv(sh, GL_COMPILE_STATUS, &mut ok);
        if ok == 0 {
            let mut log = [0i8; 512];
            sys::glGetShaderInfoLog(sh, 512, std::ptr::null_mut(), log.as_mut_ptr() as *mut c_char);
            return 0;
        }
        sh
    }
}

fn upload_static(buf: &mut u32, mesh: &Mesh) {
    unsafe {
        if *buf == 0 {
            sys::glGenBuffers(1, buf);
        }
        sys::glBindBuffer(GL_ARRAY_BUFFER, *buf);
        sys::glBufferData(
            GL_ARRAY_BUFFER,
            (mesh.v.len() * 4) as isize,
            mesh.v.as_ptr() as *const std::ffi::c_void,
            GL_STATIC_DRAW,
        );
    }
}

/// 동적 매시 — 자리가 모자랄 때만 새로 잡고, 그 밖에는 `glBufferSubData` 로 갈아 끼운다.
fn upload_dynamic(vbo: &mut u32, capacity: &mut usize, mesh: &Mesh) {
    unsafe {
        if *vbo == 0 || mesh.v.len() > *capacity {
            *capacity = (mesh.v.len() * 2).max(4096 * FLOATS_PER_VERTEX);
            if *vbo == 0 {
                sys::glGenBuffers(1, vbo);
            }
            sys::glBindBuffer(GL_ARRAY_BUFFER, *vbo);
            sys::glBufferData(
                GL_ARRAY_BUFFER,
                (*capacity * 4) as isize,
                std::ptr::null(),
                GL_DYNAMIC_DRAW,
            );
        }
        sys::glBindBuffer(GL_ARRAY_BUFFER, *vbo);
        sys::glBufferSubData(
            GL_ARRAY_BUFFER,
            0,
            (mesh.v.len() * 4) as isize,
            mesh.v.as_ptr() as *const std::ffi::c_void,
        );
    }
}

/// 정점 속성을 묶는다 — 버퍼를 먼저 묶은 뒤에 가리킨다. 그림자 패스도 같은 모양을 쓴다.
fn bind_attribs() {
    unsafe {
        sys::glEnableVertexAttribArray(0);
        sys::glEnableVertexAttribArray(1);
        sys::glEnableVertexAttribArray(2);
        sys::glEnableVertexAttribArray(3);
        sys::glEnableVertexAttribArray(4);
        sys::glVertexAttribPointer(0, 3, GL_FLOAT, 0, STRIDE, std::ptr::null());
        sys::glVertexAttribPointer(1, 3, GL_FLOAT, 0, STRIDE, (3 * 4) as *const std::ffi::c_void);
        sys::glVertexAttribPointer(2, 3, GL_FLOAT, 0, STRIDE, (6 * 4) as *const std::ffi::c_void);
        sys::glVertexAttribPointer(3, 1, GL_FLOAT, 0, STRIDE, (9 * 4) as *const std::ffi::c_void);
        // 재질(0 매트 ~ 1 불) — 프레넬 반사·광택의 세기
        sys::glVertexAttribPointer(4, 1, GL_FLOAT, 0, STRIDE, (10 * 4) as *const std::ffi::c_void);
    }
}

/// 그림자 맵(깊이 텍스처 + FBO)을 만든다. 실패하면 `shadow_ok=false` — 그림자 없이 그린다.
///
/// 2048² 가 메모리·드라이버 한계로 FBO 를 못 만들면 1536², 1024² 로 낮춰 다시 시도한다
/// (예전 기기에서도 그림자는 남는다).
fn make_shadow_map(r: &mut Renderer) {
    for size in [SHADOW_SIZE, 1536, 1024] {
        r.shadow_size = size;
        r.shadow_ok = false;
        unsafe {
            sys::glGenTextures(1, &mut r.shadow_tex);
            sys::glActiveTexture(GL_TEXTURE0);
            sys::glBindTexture(GL_TEXTURE_2D, r.shadow_tex);
            sys::glTexImage2D(
                GL_TEXTURE_2D,
                0,
                GL_DEPTH_COMPONENT24,
                r.shadow_size,
                r.shadow_size,
                0,
                GL_DEPTH_COMPONENT,
                GL_UNSIGNED_INT,
                std::ptr::null(),
            );
            sys::glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST as i32);
            sys::glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_NEAREST as i32);
            sys::glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE as i32);
            sys::glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE as i32);
            if r.shadow_fbo == 0 {
                sys::glGenFramebuffers(1, &mut r.shadow_fbo);
            }
            sys::glBindFramebuffer(GL_FRAMEBUFFER, r.shadow_fbo);
            sys::glFramebufferTexture2D(GL_FRAMEBUFFER, GL_DEPTH_ATTACHMENT, GL_TEXTURE_2D, r.shadow_tex, 0);
            let none = [GL_NONE];
            sys::glDrawBuffers(1, none.as_ptr());
            let status = sys::glCheckFramebufferStatus(GL_FRAMEBUFFER);
            sys::glBindFramebuffer(GL_FRAMEBUFFER, 0);
            r.shadow_ok = status == GL_FRAMEBUFFER_COMPLETE;
        }
        if r.shadow_ok {
            return;
        }
    }
}

/// 태양 시점의 빛 행렬 — 마을의 지금 보이는 곳을 담는다.
pub fn light_view_proj(target: [f32; 3], dist: f32) -> [f32; 16] {
    let sun = sun_dir();
    let half = shadow_half_extent(dist);
    // 지도가 움직일 때 그림자가 흔들리지 않게 텍셀 크기로 반올림한다.
    let texel = 2.0 * half / SHADOW_SIZE as f32;
    let center = [
        (target[0] / texel).round() * texel,
        (target[1] / texel).round() * texel,
        (target[2] / texel).round() * texel,
    ];
    let eye = v3(center, v3m(sun, 260.0));
    let view = scene::look_at(eye, center, [0.0, 1.0, 0.0]);
    let proj = ortho(half, half, 1.0, 520.0);
    scene::mul4(proj, view)
}

/// 정사영 — 태양 빛은 평행하므로 상자 하나에 담는다.
pub fn ortho(half_w: f32, half_h: f32, near: f32, far: f32) -> [f32; 16] {
    let mut m = [0.0f32; 16];
    m[0] = 1.0 / half_w.max(1e-3);
    m[5] = 1.0 / half_h.max(1e-3);
    m[10] = -2.0 / (far - near);
    m[14] = -(far + near) / (far - near);
    m[15] = 1.0;
    m
}

/// 셰이더를 만들지 못했을 때의 화면 — 검은색 대신 하늘색으로 지운다.
///
/// 컴파일 실패로 `failed` 가 서도 사용자에게는 "하늘만 보이는 화면"이 남아,
/// 앱이 살아 있는지·렌더러만 죽었는지 구분할 수 있다.
fn clear_sky_fallback(width: i32, height: i32) {
    if width <= 0 || height <= 0 {
        return;
    }
    unsafe {
        sys::glViewport(0, 0, width, height);
        sys::glClearColor(0.74, 0.88, 0.97, 1.0);
        sys::glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);
    }
}

/// 한 프레임 그리기 — GL 스레드에서만 부른다.
pub fn frame(w: &World, width: i32, height: i32) {
    if width <= 0 || height <= 0 {
        return;
    }
    let mut guard = match renderer().lock() {
        Ok(g) => g,
        Err(_) => return,
    };
    if guard.is_none() {
        let Some(main) = program(
            VS_MAIN,
            &fragment_source(),
            &[
                "uMvp",
                "uEye",
                "uFog",
                "uSun",
                "uSkyAmb",
                "uGroundAmb",
                "uShadowOn",
                "uShadowTexel",
                "uLightVp",
                "uShadow",
                "uShadowWorld",
                "uSunCol",
                "uSkyTop",
            ],
        ) else {
            *guard = Some(Renderer {
                main: Program { id: 0, uniforms: Vec::new() },
                depth: Program { id: 0, uniforms: Vec::new() },
                sky: Program { id: 0, uniforms: Vec::new() },
                static_vbo: 0,
                static_count: 0,
                dyn_vbo: 0,
                dyn_capacity: 0,
                dyn_mesh: Mesh::new(),
                slow_vbo: 0,
                slow_capacity: 0,
                slow_mesh: Mesh::new(),
                slow_count: 0,
                slow_key: 0,
                shadow_fbo: 0,
                shadow_tex: 0,
                shadow_size: 0,
                shadow_ok: false,
                width,
                height,
                failed: true,
            });
            // 셰이더를 못 만들었어도 검은 화면으로 죽이지 않는다 — 하늘색으로 지운다.
            clear_sky_fallback(width, height);
            return;
        };
        let depth = program(VS_DEPTH, FS_DEPTH, &["uMvp"])
            .unwrap_or(Program { id: 0, uniforms: Vec::new() });
        let sky = program(VS_SKY, FS_SKY, &["uTop", "uHorizon", "uBottom"])
            .unwrap_or(Program { id: 0, uniforms: Vec::new() });
        let mut r = Renderer {
            main,
            depth,
            sky,
            static_vbo: 0,
            static_count: 0,
            dyn_vbo: 0,
            dyn_capacity: 0,
            dyn_mesh: Mesh::new(),
            slow_vbo: 0,
            slow_capacity: 0,
            slow_mesh: Mesh::new(),
            slow_count: 0,
            slow_key: 0,
            shadow_fbo: 0,
            shadow_tex: 0,
            shadow_size: 0,
            shadow_ok: false,
            width,
            height,
            failed: false,
        };
        let mesh = scene::static_mesh();
        upload_static(&mut r.static_vbo, &mesh);
        r.static_count = mesh.len() as i32;
        make_shadow_map(&mut r);
        *guard = Some(r);
    }
    let r = guard.as_mut().unwrap();
    if r.failed {
        // 셰이더를 못 만들었어도 검은 화면으로 죽이지 않는다 — 하늘색으로 지운다.
        clear_sky_fallback(width, height);
        return;
    }
    r.width = width;
    r.height = height;
    if let Ok(mut s) = screen().lock() {
        *s = (width, height);
    }

    let mut cam = cam();
    // ---- 건물 실내(v2.4.0) — 지붕·앞벽을 걷어 낸 방을 따로 그린다.
    let mut buildings: Vec<scene::Building> = Vec::new();
    if let Some(ic) = cam.interior {
        buildings = scene::buildings(w);
        if ic.index >= buildings.len() {
            // 세계가 다시 만들어져 그 건물이 없어졌다 — 마을로 돌아간다.
            cam.exit_interior();
            if let Ok(mut g) = camera().lock() {
                *g = Some(cam);
            }
        }
    }
    let interior = cam.interior.map(|ic| ic.index);
    let eye = cam.eye(w);
    let mvp = cam.view_proj(w, width as f32, height as f32);
    let light_vp = light_view_proj(cam.target, cam.dist);

    // 하늘 — 낮에는 맑은 파랑, 아침·저녁에는 살구빛. (화면에 그대로 나갈 색)
    let daylight = crate::world::daylight(w.hour());
    let sky_top = [0.52, 0.76, 0.93];
    let sky_horizon = [0.74 * daylight.max(0.9), 0.88 * daylight.max(0.9), 0.97];
    let sky_bottom = [0.88, 0.93, 0.97];

    // 동적 매시 — 재사용 버퍼를 비워 다시 채운다(두 패스가 같이 쓴다).
    let mut inside: Vec<scene::Inside> = Vec::new();
    if let Some(idx) = interior {
        if let Some(b) = buildings.get(idx) {
            scene::interior_into(w, b, w.clock, &mut r.dyn_mesh, &mut inside);
        } else {
            r.dyn_mesh.v.clear();
        }
    } else {
        scene::dynamic_mesh_into(w, &mut r.dyn_mesh);
    }
    set_inside(&inside);
    let dyn_count = r.dyn_mesh.len() as i32;
    upload_dynamic(&mut r.dyn_vbo, &mut r.dyn_capacity, &r.dyn_mesh);

    // 집·차고 차 — 단계가 바뀔 때만 다시 만들어 올린다(매 프레임 업로드 절약).
    // 실내에서는 마을 건물을 그리지 않는다(방 안만 보인다).
    let key = scene::scenery_signature(w);
    if interior.is_none() && (key != r.slow_key || r.slow_count == 0) {
        scene::scenery_mesh_into(w, &mut r.slow_mesh);
        upload_dynamic(&mut r.slow_vbo, &mut r.slow_capacity, &r.slow_mesh);
        r.slow_count = r.slow_mesh.len() as i32;
        r.slow_key = key;
    }
    let slow_count = if interior.is_some() { 0 } else { r.slow_count };
    let village = interior.is_none();

    unsafe {
        // ---- 1) 그림자 패스 — 태양 시점에서 깊이만 채운다.
        if r.shadow_ok {
            sys::glBindFramebuffer(GL_FRAMEBUFFER, r.shadow_fbo);
            sys::glViewport(0, 0, r.shadow_size, r.shadow_size);
            sys::glClearColor(1.0, 1.0, 1.0, 1.0);
            sys::glClear(GL_DEPTH_BUFFER_BIT);
            sys::glEnable(GL_DEPTH_TEST);
            sys::glDepthFunc(GL_LEQUAL);
            sys::glDepthMask(1);
            if r.depth.id != 0 {
                sys::glUseProgram(r.depth.id);
                sys::glUniformMatrix4fv(r.depth.loc(0), 1, 0, light_vp.as_ptr());
                if village {
                    sys::glBindBuffer(GL_ARRAY_BUFFER, r.static_vbo);
                    bind_attribs();
                    sys::glDrawArrays(GL_TRIANGLES, 0, r.static_count);
                }
                if slow_count > 0 {
                    sys::glBindBuffer(GL_ARRAY_BUFFER, r.slow_vbo);
                    bind_attribs();
                    sys::glDrawArrays(GL_TRIANGLES, 0, slow_count);
                }
                sys::glBindBuffer(GL_ARRAY_BUFFER, r.dyn_vbo);
                bind_attribs();
                sys::glDrawArrays(GL_TRIANGLES, 0, dyn_count);
            }
            sys::glBindFramebuffer(GL_FRAMEBUFFER, 0);
        }

        // ---- 2) 하늘 + 메인 패스
        sys::glViewport(0, 0, width, height);
        sys::glDisable(GL_CULL_FACE);
        sys::glCullFace(GL_BACK);
        sys::glClearColor(sky_horizon[0], sky_horizon[1], sky_horizon[2], 1.0);
        sys::glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);

        if r.sky.id != 0 {
            sys::glDisable(GL_DEPTH_TEST);
            sys::glDepthMask(0);
            for a in 0..5 {
                sys::glDisableVertexAttribArray(a);
            }
            // 정점 버퍼 없이 gl_VertexID 로만 그린다 — Adreno 는 배열 버퍼를 묶어 두지
            // 않으면 그리기를 거부할 수 있어 0 을 명시적으로 묶는다.
            sys::glBindBuffer(GL_ARRAY_BUFFER, 0);
            sys::glUseProgram(r.sky.id);
            sys::glUniform3f(r.sky.loc(0), sky_top[0], sky_top[1], sky_top[2]);
            sys::glUniform3f(r.sky.loc(1), sky_horizon[0], sky_horizon[1], sky_horizon[2]);
            sys::glUniform3f(r.sky.loc(2), sky_bottom[0], sky_bottom[1], sky_bottom[2]);
            sys::glDrawArrays(GL_TRIANGLES, 0, 3);
            sys::glDepthMask(1);
            sys::glEnable(GL_DEPTH_TEST);
            sys::glBindBuffer(GL_ARRAY_BUFFER, 0);
        }

        sys::glUseProgram(r.main.id);
        sys::glUniformMatrix4fv(r.main.loc(U_MVP), 1, 0, mvp.as_ptr());
        sys::glUniformMatrix4fv(r.main.loc(U_LIGHTVP), 1, 0, light_vp.as_ptr());
        sys::glUniform3f(r.main.loc(U_EYE), eye[0], eye[1], eye[2]);
        sys::glUniform3f(
            r.main.loc(U_FOG),
            sky_horizon[0],
            sky_horizon[1],
            sky_horizon[2],
        );
        let sun = sun_dir();
        sys::glUniform3f(r.main.loc(U_SUN), sun[0], sun[1], sun[2]);
        let sun_col = [
            SUN_COLOR[0] * (0.70 + 0.30 * daylight),
            SUN_COLOR[1] * (0.70 + 0.30 * daylight),
            SUN_COLOR[2] * (0.70 + 0.30 * daylight),
        ];
        sys::glUniform3f(r.main.loc(U_SUNCOL), sun_col[0], sun_col[1], sun_col[2]);
        sys::glUniform3f(r.main.loc(U_SKYTOP), sky_top[0], sky_top[1], sky_top[2]);
        let amb = 0.86 + 0.14 * daylight;
        sys::glUniform3f(
            r.main.loc(U_SKYAMB),
            SKY_AMBIENT[0] * amb,
            SKY_AMBIENT[1] * amb,
            SKY_AMBIENT[2] * amb,
        );
        sys::glUniform3f(
            r.main.loc(U_GROUNDAMB),
            GROUND_AMBIENT[0] * amb,
            GROUND_AMBIENT[1] * amb,
            GROUND_AMBIENT[2] * amb,
        );
        sys::glUniform1f(r.main.loc(U_SHADOWON), if r.shadow_ok { 1.0 } else { 0.0 });
        sys::glUniform1f(
            r.main.loc(U_SHADOWTEXEL),
            1.0 / r.shadow_size.max(1) as f32,
        );
        sys::glUniform1f(
            r.main.loc(U_SHADOWWORLD),
            2.0 * shadow_half_extent(cam.dist) / r.shadow_size.max(1) as f32,
        );
        sys::glUniform1i(r.main.loc(U_SHADOW), 0);
        sys::glActiveTexture(GL_TEXTURE0);
        sys::glBindTexture(GL_TEXTURE_2D, r.shadow_tex);

        sys::glBindBuffer(GL_ARRAY_BUFFER, r.static_vbo);
        bind_attribs();
        if village {
            sys::glDrawArrays(GL_TRIANGLES, 0, r.static_count);
        }

        if slow_count > 0 {
            sys::glBindBuffer(GL_ARRAY_BUFFER, r.slow_vbo);
            bind_attribs();
            sys::glDrawArrays(GL_TRIANGLES, 0, slow_count);
        }

        sys::glBindBuffer(GL_ARRAY_BUFFER, r.dyn_vbo);
        bind_attribs();
        sys::glDrawArrays(GL_TRIANGLES, 0, dyn_count);
    }

    let snap = View {
        mvp,
        width: width as f32,
        height: height as f32,
    };
    if let Ok(mut o) = overlay_cache().lock() {
        *o = build_overlay(&snap, w, &inside);
    }
    if let Ok(mut v) = view().lock() {
        *v = Some(snap);
    }
}

// ---------------------------------------------------------------- 카메라 조작

/// 드래그 — 마을을 돌린다(라디안). 실내에서는 방을 돌려 본다(정면 기준 ±55°).
pub fn orbit(dx: f32, dy: f32) {
    let mut c = cam();
    if let Some(ic) = c.interior {
        let d = (c.yaw - ic.yaw0 - dx * 0.006).clamp(-0.96, 0.96);
        c.yaw = ic.yaw0 + d;
        c.pitch = (c.pitch + dy * 0.005).clamp(0.10, 1.00);
    } else if c.eye_pet.is_some() {
        c.eye_pitch = (c.eye_pitch - dy * 0.004).clamp(-0.9, 0.7);
    } else {
        c.yaw -= dx * 0.007;
        c.pitch = (c.pitch + dy * 0.006).clamp(0.18, 1.45);
    }
    if let Ok(mut g) = camera().lock() {
        *g = Some(c);
    }
}

/// 두 손가락 — 지도 위를 평행 이동(팬). 실내에서는 방 안에서만 조금 움직인다.
pub fn pan(dx: f32, dy: f32) {
    let mut c = cam();
    let (_, h) = size();
    if let Some(ic) = c.interior {
        let k = 2.0 * (scene::FOV_Y.to_radians() * 0.5).tan() * c.dist / h.max(1.0);
        let right = [c.yaw.cos(), 0.0, -c.yaw.sin()];
        let fwd = [-c.yaw.sin(), 0.0, -c.yaw.cos()];
        let kd = k / c.pitch.sin().max(0.30);
        c.target[0] = (c.target[0] - right[0] * dx * k + fwd[0] * dy * kd)
            .clamp(ic.center[0] - ic.half.0 * 0.55, ic.center[0] + ic.half.0 * 0.55);
        c.target[2] = (c.target[2] - right[2] * dx * k + fwd[2] * dy * kd)
            .clamp(ic.center[2] - ic.half.1 * 0.55, ic.center[2] + ic.half.1 * 0.55);
    } else {
        c.pan(dx, dy, h);
    }
    if let Ok(mut g) = camera().lock() {
        *g = Some(c);
    }
}

/// 핀치 — 줌(배율). 실내에서는 방 크기에 맞춘 한계를 쓴다.
pub fn zoom(scale: f32) {
    let mut c = cam();
    let (lo, hi) = match c.interior {
        Some(ic) => ic.zoom,
        None => (Camera::ZOOM_MIN, Camera::ZOOM_MAX),
    };
    c.dist = (c.dist / scale.max(0.2)).clamp(lo, hi);
    if let Ok(mut g) = camera().lock() {
        *g = Some(c);
    }
}

/// 마을 전체 시점으로 — 팬 오프셋도 처음 자리로.
pub fn home_view() {
    set_inside(&[]);
    if let Ok(mut g) = camera().lock() {
        *g = Some(scene::home_camera());
    }
}

/// 로봇 눈높이(1인칭)로 — None 이면 마을 시점으로 돌아온다.
pub fn set_eye(pet: Option<usize>) {
    let mut c = cam();
    c.eye_pet = pet;
    if pet.is_some() {
        c.eye_pitch = -0.05;
        c.interior = None;
        set_inside(&[]);
    }
    if let Ok(mut g) = camera().lock() {
        *g = Some(c);
    }
}

/// 지금 보고 있는 시점 — (로봇 id, 마을 시점 여부).
pub fn eye_pet() -> Option<usize> {
    cam().eye_pet
}

/// 화면 좌표에서 로봇 고르기 — 지금 카메라로 광선을 쏜다.
/// 실내에서는 방 안에 세워 둔 로봇을 화면 거리로 고른다.
pub fn pick(w: &World, sx: f32, sy: f32) -> i32 {
    let (w_px, h_px) = screen_size();
    let c = cam();
    if c.interior.is_some() {
        let ins = inside_now();
        let v = match view().lock().ok().and_then(|v| v.clone()) {
            Some(v) => v,
            None => return -1,
        };
        let limit = (h_px * 0.075).clamp(44.0, 120.0);
        let mut best: Option<(f32, usize)> = None;
        for it in ins.iter() {
            let head = [it.pos[0], it.pos[1] + 0.55, it.pos[2]];
            if let Some((px, py)) = project_with(&v.mvp, v.width, v.height, head) {
                let dd = ((px - sx) * (px - sx) + (py - sy) * (py - sy)).sqrt();
                if dd < limit && best.map(|(bd, _)| dd < bd).unwrap_or(true) {
                    best = Some((dd, it.pet));
                }
            }
        }
        return best.map(|(_, id)| id as i32).unwrap_or(-1);
    }
    c.pick(w, w_px, h_px, sx, sy).map(|i| i as i32).unwrap_or(-1)
}

/// 월드 좌표 → 화면 px(말풍선·이름표). 화면 밖이면 None. — 마지막 프레임 행렬을 쓴다.
pub fn project(x: f32, y: f32, z: f32) -> Option<(f32, f32)> {
    let v = view().lock().ok().and_then(|v| v.clone())?;
    project_with(&v.mvp, v.width, v.height, [x, y, z])
}

fn project_with(vp: &[f32; 16], width: f32, height: f32, p: [f32; 3]) -> Option<(f32, f32)> {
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

/// 프레임 끝에 만들어 두는 이름표 좌표 — UI 스레드가 월드 락 없이 바로 읽는다.
fn overlay_cache() -> &'static Mutex<String> {
    static O: Mutex<String> = Mutex::new(String::new());
    &O
}

fn build_overlay(v: &View, w: &World, inside: &[scene::Inside]) -> String {
    let mut out = String::with_capacity(w.pets.len() * 16);
    for (i, p) in w.pets.iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        // 실내에서는 방 안에 세워 둔 자리를 쓴다(마을 좌표는 화면과 다르다).
        let spot = if inside.is_empty() {
            Some([p.pos[0], p.pos[1] + 1.02, p.pos[2]])
        } else {
            inside
                .iter()
                .find(|s| s.pet == i)
                .map(|s| [s.pos[0], s.pos[1] + 1.02, s.pos[2]])
        };
        match spot.and_then(|q| project_with(&v.mvp, v.width, v.height, q)) {
            Some((x, y)) => out.push_str(&format!("{x:.0},{y:.0}")),
            None => out.push('x'),
        }
    }
    out
}

/// 로봇 머리 위 좌표들 — 이름표·말풍선이 매 프레임 부드럽게 따라간다.
/// 결과는 `"x,y x,y …"`(공백 구분), 화면 밖이면 `-`.
pub fn overlay() -> String {
    overlay_cache()
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default()
}

fn size() -> (f32, f32) {
    if let Ok(s) = screen().lock() {
        let (w, h) = *s;
        if w > 0 && h > 0 {
            return (w as f32, h as f32);
        }
    }
    (1080.0, 2160.0)
}

/// 화면 크기 — GL 스레드 밖에서도 바로 읽도록 따로 둔다(렌더러 락은 프레임 내내 잡혀 있다).
fn screen() -> &'static Mutex<(i32, i32)> {
    static S: Mutex<(i32, i32)> = Mutex::new((1080, 2160));
    &S
}

/// GL 스레드 밖에서 화면 크기를 알려 준다(터치 좌표 변환용). 렌더러 락은 잡지 않는다
/// (프레임 락과 순서가 엇갈리지 않게) — 프레임이 자기 크기를 매번 새로 적는다.
pub fn set_size(width: i32, height: i32) {
    if width > 0 && height > 0 {
        if let Ok(mut s) = screen().lock() {
            *s = (width, height);
        }
    }
}

/// 지금 화면에 보이는 폭·높이(px) — 고르기 계산용.
pub fn screen_size() -> (f32, f32) {
    size()
}

/// 마지막 프레임의 카메라 복사본.
pub fn camera_copy() -> Camera {
    cam()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Mesh;

    #[test]
    fn shader_sources_declare_gles3() {
        assert!(VS_MAIN.starts_with("#version 300 es"));
        let fs = fragment_source();
        assert!(fs.contains("out vec4 outColor"));
        assert!(fs.contains("uShadowTexel"));
        assert!(fs.contains("texture(uShadow"));
        assert!(VS_DEPTH.contains("gl_Position"));
        assert!(VS_SKY.contains("gl_VertexID"));
    }

    #[test]
    fn shader_braces_are_balanced() {
        for src in [VS_MAIN, VS_DEPTH, FS_DEPTH, VS_SKY, FS_SKY, &fragment_source()] {
            let open = src.matches('{').count();
            let close = src.matches('}').count();
            assert_eq!(open, close, "GLSL 중괄호 짝이 안 맞는다:\n{src}");
            assert!(!src.contains("{{"), "format! 이스케이프가 남았다:\n{src}");
        }
    }

    /// 셰이더 원본을 파일로 내려 검사기(glslang·naga)로 돌릴 수 있게 한다.
    /// 검사는 `tools/check-shaders.sh` 가 한다(테스트는 파일만 쓴다 — 네트워크·외부 도구 없음).
    #[test]
    fn shaders_can_be_dumped_for_an_external_compiler() {
        let dir = "/workspace/scratch/shaders";
        std::fs::create_dir_all(dir).ok();
        std::fs::write(format!("{dir}/main.vert"), VS_MAIN).ok();
        std::fs::write(format!("{dir}/main.frag"), fragment_source()).ok();
        std::fs::write(format!("{dir}/depth.vert"), VS_DEPTH).ok();
        std::fs::write(format!("{dir}/depth.frag"), FS_DEPTH).ok();
        std::fs::write(format!("{dir}/sky.vert"), VS_SKY).ok();
        std::fs::write(format!("{dir}/sky.frag"), FS_SKY).ok();
        for src in [VS_MAIN, VS_DEPTH, FS_DEPTH, VS_SKY, FS_SKY, &fragment_source()] {
            assert!(src.starts_with("#version 300 es"), "GLSL ES 3.00 이 아니다");
        }
    }

    #[test]
    fn the_fragment_shader_keeps_its_floats_floating() {
        // S25(Adreno) 검은 화면의 원인 — `format!` 가 240.0 을 `240` 으로 찍어
        // `float - int` 가 되면 GLSL ES 3.00 이 컴파일을 거부한다.
        // 셰이더 본문에 소수점 없는 단독 숫자 리터럴이 하나도 없어야 한다.
        let src = fragment_source();
        let body: String = src
            .lines()
            .filter(|l| !l.trim_start().starts_with("#version"))
            .collect::<Vec<_>>()
            .join("\n");
        let bare = bare_integer_literals(&body);
        assert!(
            bare.is_empty(),
            "GLSL ES 3.00 은 float-int 암묵 변환을 보장하지 않는다 — 소수점 없는 리터럴 {bare:?}\n{src}"
        );
        // 본문을 되짚어 확인 — `d - 240` 같은 형태가 실제로 잡힌다.
        assert_eq!(bare_integer_literals("float f = clamp((d - 240) * 0.0022, 0.0, 1.0);"), vec!["240".to_string()]);
        assert!(bare_integer_literals("float a = pow(0.5, 2.0) * 1e-4; vec2 b = vec2(-0.5, 0.5);").is_empty());
    }

    #[test]
    fn the_lighting_constants_reach_the_shader_with_a_decimal_point() {
        let src = fragment_source();
        // 셰이더가 쓰는 값은 이 상수들뿐 — 전부 `x.xxxxxx` 로 찍혀야 한다.
        for v in [AMBIENT, SUN_STRENGTH, SPECULAR, GAMMA_POW, FOG_START, FOG_K] {
            let _ = v;
            let want = format!("{v:.6}");
            assert!(want.contains('.'), "{want} 에 소수점이 없다");
            assert!(src.contains(&want), "{want} 가 셰이더에 그대로 없다:\n{src}");
        }
        // 안개 시작·계수도 소수로 찍혀야 한다 — 정수로 찍히면 Adreno 에서 컴파일이 깨진다.
        assert_eq!(format!("{FOG_START:.6}"), "160.000000");
        assert!(src.contains(&format!("(d - {FOG_START:.6}) * {FOG_K:.6}")));
        assert!(!src.contains("(d - 160)"), "정수 리터럴이 남았다:\n{src}");
    }

    /// 셰이더 본문의 소수점 없는 숫자 리터럴(주석·`#version` 은 뺀다).
    fn bare_integer_literals(src: &str) -> Vec<String> {
        let c: Vec<char> = src.chars().collect();
        let mut out = Vec::new();
        let mut i = 0;
        while i < c.len() {
            // 주석은 리터럴이 아니다 — 건너뛴다(2×2 같은 설명 속 숫자).
            if c[i] == '/' && i + 1 < c.len() && c[i + 1] == '/' {
                while i < c.len() && c[i] != '\n' {
                    i += 1;
                }
                continue;
            }
            if c[i] == '/' && i + 1 < c.len() && c[i + 1] == '*' {
                i += 2;
                while i + 1 < c.len() && !(c[i] == '*' && c[i + 1] == '/') {
                    i += 1;
                }
                i = (i + 2).min(c.len());
                continue;
            }
            if !c[i].is_ascii_digit() {
                i += 1;
                continue;
            }
            let start = i;
            while i < c.len() && (c[i].is_ascii_alphanumeric() || c[i] == '.') {
                i += 1;
            }
            // 지수 표기의 부호(1e-4)는 같은 수의 일부로 본다.
            if i < c.len() && (c[i] == '+' || c[i] == '-') && (c[i - 1] == 'e' || c[i - 1] == 'E') {
                i += 1;
                while i < c.len() && (c[i].is_ascii_alphanumeric() || c[i] == '.') {
                    i += 1;
                }
            }
            let tok: String = c[start..i].iter().collect();
            // 식별자(u2·gl_1 등)나 주석 속 숫자는 리터럴이 아니다.
            let prev = if start > 0 { c[start - 1] } else { ' ' };
            if prev.is_ascii_alphanumeric() || prev == '_' || prev == '.' {
                continue;
            }
            let is_float = tok.contains('.') || tok.contains('e') || tok.contains('E');
            if !is_float {
                out.push(tok);
            }
        }
        out
    }

    #[test]
    fn the_rt_shader_keeps_its_pieces_together() {
        let src = fragment_source();
        // 프레넬 반사 · 하늘 반사 · 태양 반짝임 · 지평선 산란 · 재질 — v2.3.2 의 RT 느낌 재료들.
        for want in [
            "reflect(-view, n)",
            "sky_color(",
            "float fres",
            "uSunCol",
            "uSkyTop",
            "vMat",
            "pow(ndh, expo)",
            "if (gloss > 0.01)",
        ] {
            assert!(src.contains(want), "셰이더에 {want} 가 없다");
        }
        // 재질 속성이 정점 배열의 마지막 한 칸(10번째)에 붙어 있어야 한다.
        assert_eq!(FLOATS_PER_VERTEX, 11);
        assert_eq!(STRIDE, 44);
        assert!(VS_MAIN.contains("layout(location = 4) in float aMat"));
        assert!(VS_MAIN.contains("vMat = aMat"));
    }

    #[test]
    fn uploading_a_mesh_does_not_panic_on_any_platform() {
        let mut buf = 0u32;
        let mut m = Mesh::new();
        m.block(0.0, 0.0, 0.0, 1.0, 1.0, 1.0, [1.0, 1.0, 1.0]);
        upload_static(&mut buf, &m);
    }

    #[test]
    fn the_camera_zooms_and_orbits_within_limits() {
        home_view();
        let before = cam().dist;
        zoom(2.0);
        assert!(cam().dist < before);
        for _ in 0..200 {
            zoom(0.5);
        }
        assert!(cam().dist >= Camera::ZOOM_MIN - 0.001);
        for _ in 0..200 {
            zoom(2.0);
        }
        assert!(cam().dist <= Camera::ZOOM_MAX + 0.001);
        orbit(100.0, 100.0);
        let p = cam().pitch;
        assert!((0.18..=1.45).contains(&p));
        home_view();
    }

    #[test]
    fn the_zoom_reaches_close_to_a_robot_and_the_whole_village() {
        home_view();
        for _ in 0..80 {
            zoom(1.6);
        }
        assert!(cam().dist <= Camera::ZOOM_MIN + 0.01, "로봇 바로 앞까지: {}", cam().dist);
        // 1m 남짓한 로봇 얼굴을 볼 수 있는 거리인가 — 카메라가 땅에 박지 않아야 한다.
        assert!(cam().dist <= 2.6, "{} — 로봇 코앞이 아니다", cam().dist);
        let w = World::new();
        let eye = cam().eye(&w);
        assert!(eye[1] > 0.3, "카메라가 땅에 박혔다: {eye:?}");
        for _ in 0..60 {
            zoom(0.6);
        }
        assert!(cam().dist >= 250.0, "마을 전체: {}", cam().dist);
        home_view();
    }

    #[test]
    fn two_fingers_drag_the_map_and_stay_on_the_ground() {
        home_view();
        let start = cam().target;
        pan(120.0, 0.0);
        let moved = cam().target;
        assert!((moved[0] - start[0]).abs() > 0.5 || (moved[2] - start[2]).abs() > 0.5, "지도가 움직여야 한다");
        // 한없이 밀어도 대지 밖으로 나가지 않는다.
        for _ in 0..200 {
            pan(-400.0, -400.0);
        }
        let t = cam().target;
        assert!(t[0] >= scene::PAN_X.0 - 0.01 && t[0] <= scene::PAN_X.1 + 0.01, "{:?}", t);
        assert!(t[2] >= scene::PAN_Z.0 - 0.01 && t[2] <= scene::PAN_Z.1 + 0.01, "{:?}", t);
        home_view();
        assert_eq!(cam().target, scene::home_camera().target, "집 보기에서 팬이 초기화된다");
    }

    #[test]
    fn sunlight_lights_the_ground_brightly_and_shadows_keep_it_visible() {
        // 잔디(위를 보는 면)는 밝고 화사해야 하고, 그늘도 완전히 죽지 않아야 한다.
        let grass = scene::GRASS_PASTEL;
        let up = [0.0, 1.0, 0.0];
        let lit = shade_color(grass, up, 1.0);
        let shade = shade_color(grass, up, 0.0);
        let lum = |c: [f32; 3]| 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
        assert!(lum(lit) > 0.66, "햇빛 받은 잔디가 밝아야 한다: {lit:?}");
        assert!(lum(lit) < 0.90, "너무 하얗게 타면 안 된다: {lit:?}");
        assert!(lum(shade) > 0.30, "그늘이 새까매지면 안 된다: {shade:?}");
        assert!(lum(shade) < lum(lit) * 0.80, "그늘이 햇빛보다 어두워야 그림자가 보인다");
    }

    #[test]
    fn the_pastel_ground_matches_the_bright_reference_look() {
        // 사용자가 첨부한 예전(Three.js 시절) 화면의 잔디색 — (152, 204, 138).
        let want = [152.0 / 255.0, 204.0 / 255.0, 138.0 / 255.0];
        let got = shade_color(scene::GRASS_PASTEL, [0.0, 1.0, 0.0], 1.0);
        for i in 0..3 {
            assert!(
                (got[i] - want[i]).abs() < 0.06,
                "잔디색이 기준과 다르다: {got:?} vs {want:?}"
            );
        }
        // 예전 셰이더는 땅 법선이 아래를 봐서 늘 어둡게(52%) 깔렸다 — 그보다 확실히 밝아야 한다.
        let old_ground = 0.52 * (0.299 * 0.56 + 0.587 * 0.78 + 0.114 * 0.44);
        let lum = 0.299 * got[0] + 0.587 * got[1] + 0.114 * got[2];
        assert!(lum > old_ground * 1.6, "밝기 {old_ground:.2} → {lum:.2}");
    }

    #[test]
    fn the_sun_throws_a_shadow_towards_the_opposite_side() {
        let lp = light_view_proj([0.0, 0.0, 0.0], 120.0);
        // 땅 위 한 점이 그림자 맵 안으로 들어온다.
        let p = [0.0f32, 0.0, 0.0];
        let x = lp[0] * p[0] + lp[4] * p[1] + lp[8] * p[2] + lp[12];
        let y = lp[1] * p[0] + lp[5] * p[1] + lp[9] * p[2] + lp[13];
        let w = lp[3] * p[0] + lp[7] * p[1] + lp[11] * p[2] + lp[15];
        assert!((x / w).abs() < 1.0 && (y / w).abs() < 1.0, "중심이 그림자 맵 안: {} {}", x / w, y / w);
        // 태양 쪽은 위쪽 하늘이다.
        let s = sun_dir();
        assert!(s[1] > 0.5 && (s[0] * s[0] + s[1] * s[1] + s[2] * s[2] - 1.0).abs() < 1e-4);
    }
}
