//! 안드로이드 OpenGL ES 3.0 렌더러 `v2.0.0` — **외부 크레이트 0개**로 `libGLESv2.so` 의 C 함수를
//! 직접 선언해 쓴다. 화면(`GLSurfaceView`)의 GL 스레드에서 매 프레임 [`frame`] 이 불린다.
//!
//! * 정적 매시(마을·트랙·놀이공원)는 처음 한 번 GPU 에 올리고,
//! * 동적 매시(로봇·자동차·집·놀이기구)는 매 프레임 새로 만들어 한 번에 그린다.
//! * 셰이더는 GLSL ES 3.00 — 태양광 + 하늘 반사광 + 거리 안개.
//!
//! PC 에서는 GL 호출이 빈 함수로 바뀌어 카메라·레이캐스트 수학만 시험할 수 있다.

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
        pub fn glGenBuffers(n: i32, out: *mut u32);
        pub fn glBindBuffer(target: u32, buf: u32);
        pub fn glBufferData(target: u32, size: isize, data: *const c_void, usage: u32);
        pub fn glEnableVertexAttribArray(i: u32);
        pub fn glVertexAttribPointer(i: u32, size: i32, ty: u32, normalized: u8, stride: i32, ptr: *const c_void);
        pub fn glDrawArrays(mode: u32, first: i32, count: i32);
    }
}

#[cfg(not(target_os = "android"))]
#[allow(dead_code, non_snake_case, clippy::missing_safety_doc)]
mod sys {
    // PC 시험용 빈 구현 — 수학·매시는 그대로 검사할 수 있다.
    use std::ffi::{c_char, c_void};
    pub unsafe fn glClearColor(_r: f32, _g: f32, _b: f32, _a: f32) {}
    pub unsafe fn glClear(_m: u32) {}
    pub unsafe fn glViewport(_x: i32, _y: i32, _w: i32, _h: i32) {}
    pub unsafe fn glEnable(_c: u32) {}
    pub unsafe fn glDisable(_c: u32) {}
    pub unsafe fn glDepthFunc(_f: u32) {}
    pub unsafe fn glCullFace(_m: u32) {}
    pub unsafe fn glCreateShader(_t: u32) -> u32 {
        0
    }
    pub unsafe fn glShaderSource(_s: u32, _c: i32, _src: *const *const c_char, _l: *const i32) {}
    pub unsafe fn glCompileShader(_s: u32) {}
    pub unsafe fn glGetShaderiv(_s: u32, _n: u32, out: *mut i32) {
        if !out.is_null() {
            unsafe { *out = 1 }
        }
    }
    pub unsafe fn glGetShaderInfoLog(_s: u32, _m: i32, _l: *mut i32, _log: *mut c_char) {}
    pub unsafe fn glCreateProgram() -> u32 {
        0
    }
    pub unsafe fn glAttachShader(_p: u32, _s: u32) {}
    pub unsafe fn glLinkProgram(_p: u32) {}
    pub unsafe fn glGetProgramiv(_p: u32, _n: u32, out: *mut i32) {
        if !out.is_null() {
            unsafe { *out = 1 }
        }
    }
    pub unsafe fn glUseProgram(_p: u32) {}
    pub unsafe fn glGetUniformLocation(_p: u32, _n: *const c_char) -> i32 {
        -1
    }
    pub unsafe fn glUniformMatrix4fv(_l: i32, _c: i32, _t: u8, _v: *const f32) {}
    pub unsafe fn glUniform3f(_l: i32, _x: f32, _y: f32, _z: f32) {}
    pub unsafe fn glUniform1f(_l: i32, _v: f32) {}
    pub unsafe fn glGenBuffers(_n: i32, out: *mut u32) {
        if !out.is_null() {
            unsafe { *out = 0 }
        }
    }
    pub unsafe fn glBindBuffer(_t: u32, _b: u32) {}
    pub unsafe fn glBufferData(_t: u32, _s: isize, _d: *const c_void, _u: u32) {}
    pub unsafe fn glEnableVertexAttribArray(_i: u32) {}
    pub unsafe fn glVertexAttribPointer(_i: u32, _s: i32, _t: u32, _n: u8, _st: i32, _p: *const c_void) {}
    pub unsafe fn glDrawArrays(_m: u32, _f: i32, _c: i32) {}
}

// ---------------------------------------------------------------- 셰이더

const VS: &str = "\
#version 300 es
layout(location = 0) in vec3 aPos;
layout(location = 1) in vec3 aNormal;
layout(location = 2) in vec3 aColor;
uniform mat4 uMvp;
out vec3 vNormal;
out vec3 vColor;
out vec3 vWorld;
void main() {
    vNormal = aNormal;
    vColor = aColor;
    vWorld = aPos;
    gl_Position = uMvp * vec4(aPos, 1.0);
}
";

// GLSL 은 C 문자열이라 위 `disagreement` 같은 오타가 있으면 컴파일이 실패한다 —
// 그래서 셰이더는 아래 함수에서 한 번만 조립하고, 실패하면 조용히 비운다.
fn fragment_source() -> &'static str {
    "\
#version 300 es
precision mediump float;
in vec3 vNormal;
in vec3 vColor;
in vec3 vWorld;
uniform vec3 uLight;
uniform vec3 uSky;
uniform vec3 uFog;
uniform vec3 uEye;
uniform float uFogK;
out vec4 outColor;
void main() {
    vec3 n = normalize(vNormal);
    float lit = max(dot(n, normalize(uLight)), 0.0);
    float shade = 0.52 + 0.48 * lit;
    vec3 c = vColor * shade + uSky * 0.14;
    float d = length(vWorld - uEye);
    float f = clamp((d - 90.0) * uFogK, 0.0, 1.0);
    outColor = vec4(mix(c, uFog, f), 1.0);
}
"
}

// ---------------------------------------------------------------- 렌더러 상태

struct Renderer {
    program: u32,
    u_mvp: i32,
    u_light: i32,
    u_sky: i32,
    u_fog: i32,
    u_eye: i32,
    u_fogk: i32,
    static_vbo: u32,
    static_count: i32,
    dyn_vbo: u32,
    dyn_capacity: usize,
    width: i32,
    height: i32,
    failed: bool,
}

fn renderer() -> &'static Mutex<Option<Renderer>> {
    static R: Mutex<Option<Renderer>> = Mutex::new(None);
    &R
}

fn camera() -> &'static Mutex<Camera> {
    static C: Mutex<Camera> = Mutex::new(Camera {
        yaw: 0.0,
        pitch: 0.72,
        dist: 118.0,
        target: [-24.0, 0.0, 0.0],
        eye_pet: None,
        eye_pitch: -0.05,
    });
    &C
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

fn link() -> Option<u32> {
    let vs = compile(GL_VERTEX_SHADER, VS);
    let fs = compile(GL_FRAGMENT_SHADER, fragment_source());
    if vs == 0 || fs == 0 {
        return None;
    }
    unsafe {
        let p = sys::glCreateProgram();
        sys::glAttachShader(p, vs);
        sys::glAttachShader(p, fs);
        sys::glLinkProgram(p);
        let mut ok = 0;
        sys::glGetProgramiv(p, GL_LINK_STATUS, &mut ok);
        if ok == 0 {
            return None;
        }
        Some(p)
    }
}

fn upload(buf: &mut u32, mesh: &Mesh, dynamic: bool) {
    unsafe {
        if *buf == 0 {
            sys::glGenBuffers(1, buf);
        }
        sys::glBindBuffer(GL_ARRAY_BUFFER, *buf);
        sys::glBufferData(
            GL_ARRAY_BUFFER,
            (mesh.v.len() * 4) as isize,
            mesh.v.as_ptr() as *const std::ffi::c_void,
            if dynamic { GL_DYNAMIC_DRAW } else { GL_STATIC_DRAW },
        );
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
        // 첫 프레임 — 셰이더·정적 매시를 준비한다.
        let Some(program) = link() else {
            *guard = Some(Renderer {
                program: 0,
                u_mvp: -1,
                u_light: -1,
                u_sky: -1,
                u_fog: -1,
                u_eye: -1,
                u_fogk: -1,
                static_vbo: 0,
                static_count: 0,
                dyn_vbo: 0,
                dyn_capacity: 0,
                width,
                height,
                failed: true,
            });
            return;
        };
        let name = |s: &str| std::ffi::CString::new(s).unwrap_or_default();
        let u_mvp = unsafe { sys::glGetUniformLocation(program, name("uMvp").as_ptr()) };
        let u_light = unsafe { sys::glGetUniformLocation(program, name("uLight").as_ptr()) };
        let u_sky = unsafe { sys::glGetUniformLocation(program, name("uSky").as_ptr()) };
        let u_fog = unsafe { sys::glGetUniformLocation(program, name("uFog").as_ptr()) };
        let u_eye = unsafe { sys::glGetUniformLocation(program, name("uEye").as_ptr()) };
        let u_fogk = unsafe { sys::glGetUniformLocation(program, name("uFogK").as_ptr()) };
        let mut r = Renderer {
            program,
            u_mvp,
            u_light,
            u_sky,
            u_fog,
            u_eye,
            u_fogk,
            static_vbo: 0,
            static_count: 0,
            dyn_vbo: 0,
            dyn_capacity: 0,
            width,
            height,
            failed: false,
        };
        let mesh = scene::static_mesh();
        upload(&mut r.static_vbo, &mesh, false);
        r.static_count = mesh.len() as i32;
        *guard = Some(r);
    }
    let r = guard.as_mut().unwrap();
    if r.failed {
        return;
    }
    r.width = width;
    r.height = height;

    let cam = *camera().lock().unwrap_or_else(|e| e.into_inner());
    let eye = cam.eye(w);
    let mvp = cam.view_proj(w, width as f32, height as f32);

    // 하늘 — 낮에서 저녁으로 은은하게
    let hour = w.hour();
    let daylight = crate::world::daylight(hour);
    let sky = [0.55, 0.72, 0.92];
    let sky_dim = [sky[0] * daylight, sky[1] * daylight, sky[2] * daylight];

    unsafe {
        sys::glViewport(0, 0, width, height);
        sys::glEnable(GL_DEPTH_TEST);
        sys::glDepthFunc(GL_LEQUAL);
        sys::glCullFace(GL_BACK);
        sys::glDisable(GL_CULL_FACE);
        sys::glClearColor(sky_dim[0], sky_dim[1], sky_dim[2], 1.0);
        sys::glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);
        sys::glUseProgram(r.program);
        sys::glUniformMatrix4fv(r.u_mvp, 1, 0, mvp.as_ptr());
        sys::glUniform3f(r.u_light, 0.45, 0.82, 0.35);
        sys::glUniform3f(r.u_sky, 0.42 * daylight, 0.50 * daylight, 0.62 * daylight);
        sys::glUniform3f(r.u_fog, sky_dim[0], sky_dim[1], sky_dim[2]);
        sys::glUniform3f(r.u_eye, eye[0], eye[1], eye[2]);
        sys::glUniform1f(r.u_fogk, 0.0045);
        sys::glEnableVertexAttribArray(0);
        sys::glEnableVertexAttribArray(1);
        sys::glEnableVertexAttribArray(2);

        // 정적 매시 — 버퍼를 먼저 묶은 뒤 정점 속성을 가리켜야 GPU 가 읽는다.
        sys::glBindBuffer(GL_ARRAY_BUFFER, r.static_vbo);
        sys::glVertexAttribPointer(0, 3, GL_FLOAT, 0, STRIDE, std::ptr::null());
        sys::glVertexAttribPointer(1, 3, GL_FLOAT, 0, STRIDE, (3 * 4) as *const std::ffi::c_void);
        sys::glVertexAttribPointer(2, 3, GL_FLOAT, 0, STRIDE, (6 * 4) as *const std::ffi::c_void);
        sys::glDrawArrays(GL_TRIANGLES, 0, r.static_count);

        // 동적 매시 — 매 프레임 새로 올린다.
        let dyn_mesh = scene::dynamic_mesh(w);
        if dyn_mesh.len() * FLOATS_PER_VERTEX > r.dyn_capacity {
            r.dyn_capacity = dyn_mesh.v.len() * 2;
            upload(&mut r.dyn_vbo, &dyn_mesh, true);
        } else {
            sys::glBindBuffer(GL_ARRAY_BUFFER, r.dyn_vbo);
            sys::glBufferData(
                GL_ARRAY_BUFFER,
                (dyn_mesh.v.len() * 4) as isize,
                dyn_mesh.v.as_ptr() as *const std::ffi::c_void,
                GL_DYNAMIC_DRAW,
            );
        }
        sys::glBindBuffer(GL_ARRAY_BUFFER, r.dyn_vbo);
        sys::glVertexAttribPointer(0, 3, GL_FLOAT, 0, STRIDE, std::ptr::null());
        sys::glVertexAttribPointer(1, 3, GL_FLOAT, 0, STRIDE, (3 * 4) as *const std::ffi::c_void);
        sys::glVertexAttribPointer(2, 3, GL_FLOAT, 0, STRIDE, (6 * 4) as *const std::ffi::c_void);
        sys::glDrawArrays(GL_TRIANGLES, 0, dyn_mesh.len() as i32);
    }
}

// ---------------------------------------------------------------- 카메라 조작

/// 드래그 — 마을을 돌린다(라디안).
pub fn orbit(dx: f32, dy: f32) {
    if let Ok(mut c) = camera().lock() {
        if c.eye_pet.is_some() {
            c.eye_pitch = (c.eye_pitch - dy * 0.004).clamp(-0.9, 0.7);
            return;
        }
        c.yaw -= dx * 0.007;
        c.pitch = (c.pitch + dy * 0.006).clamp(0.18, 1.45);
    }
}

/// 핀치 — 줌(배율).
pub fn zoom(scale: f32) {
    if let Ok(mut c) = camera().lock() {
        c.dist = (c.dist / scale.max(0.2)).clamp(28.0, 230.0);
    }
}

/// 마을 전체 시점으로.
pub fn home_view() {
    if let Ok(mut c) = camera().lock() {
        *c = scene::home_camera();
    }
}

/// 로봇 눈높이(1인칭)로 — None 이면 마을 시점으로 돌아온다.
pub fn set_eye(pet: Option<usize>) {
    if let Ok(mut c) = camera().lock() {
        c.eye_pet = pet;
        if pet.is_some() {
            c.eye_pitch = -0.05;
        }
    }
}

/// 지금 보고 있는 시점 — (로봇 id, 마을 시점 여부).
pub fn eye_pet() -> Option<usize> {
    camera().lock().ok().and_then(|c| c.eye_pet)
}

/// 화면 좌표에서 로봇 고르기.
pub fn pick(w: &World, sx: f32, sy: f32) -> i32 {
    let (w_px, h_px) = size();
    let cam = *camera().lock().unwrap_or_else(|e| e.into_inner());
    cam.pick(w, w_px, h_px, sx, sy).map(|i| i as i32).unwrap_or(-1)
}

/// 월드 좌표 → 화면 px.
pub fn project(w: &World, x: f32, y: f32, z: f32) -> Option<(f32, f32)> {
    let (w_px, h_px) = size();
    let cam = *camera().lock().unwrap_or_else(|e| e.into_inner());
    cam.project(w, w_px, h_px, [x, y, z])
}

fn size() -> (f32, f32) {
    if let Ok(g) = renderer().lock() {
        if let Some(r) = g.as_ref() {
            return (r.width as f32, r.height as f32);
        }
    }
    (1080.0, 540.0)
}

/// GL 스레드 밖에서 화면 크기를 알려 준다(터치 좌표 변환용).
pub fn set_size(width: i32, height: i32) {
    if let Ok(mut g) = renderer().lock() {
        if let Some(r) = g.as_mut() {
            r.width = width;
            r.height = height;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Mesh;

    #[test]
    fn shader_sources_declare_gles3() {
        assert!(VS.starts_with("#version 300 es"));
        assert!(fragment_source().contains("out vec4 outColor"));
        assert!(fragment_source().contains("uFogK"));
    }

    #[test]
    fn uploading_a_mesh_does_not_panic_on_any_platform() {
        let mut buf = 0u32;
        let mut m = Mesh::new();
        m.block(0.0, 0.0, 0.0, 1.0, 1.0, 1.0, [1.0, 1.0, 1.0]);
        upload(&mut buf, &m, false);
    }

    #[test]
    fn the_camera_zooms_and_orbits_within_limits() {
        home_view();
        let before = camera().lock().unwrap().dist;
        zoom(2.0);
        assert!(camera().lock().unwrap().dist < before);
        for _ in 0..200 {
            zoom(0.5);
        }
        assert!(camera().lock().unwrap().dist <= 230.0);
        orbit(100.0, 100.0);
        let p = camera().lock().unwrap().pitch;
        assert!((0.18..=1.45).contains(&p));
        home_view();
    }
}
