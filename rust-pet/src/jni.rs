//! 안드로이드 JNI 경계 — C 셰임 없이 러스트에서 직접 JNIEnv 함수 테이블을 호출한다.
//!
//! JNIEnv 는 "함수 포인터 테이블의 포인터"다. 아래 인덱스는 jni.h 의
//! `struct JNINativeInterface_` 필드 순서에서 가져온 표준 값이다.
//!   NewStringUTF=167, GetStringUTFLength=168, GetStringUTFChars=169, ReleaseStringUTFChars=170
//! `--features jni-host` 로 PC에서 빌드하면 같은 심볼을 실제 JDK JVM에 올려 시험할 수 있다
//! (tests/jni_host/ 참고). 인덱스가 틀리면 그 자리에서 죽으므로, 호스트 JVM 검증이 곧 회귀 테스트다.

use std::collections::HashSet;
use std::ffi::{c_char, c_void, CStr, CString};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use crate::brain::PetBrain;
use crate::json;
use crate::states::{state, STATE_COUNT};
use crate::world::{World, ACTOR_COUNT};

pub type JniEnv = *const *const usize;
type JObject = *mut c_void;
type JString = *mut c_void;

const IDX_NEW_STRING_UTF: usize = 167;
const IDX_GET_STRING_UTF_CHARS: usize = 169;
const IDX_RELEASE_STRING_UTF_CHARS: usize = 170;

#[inline]
unsafe fn fn_ptr(env: JniEnv, idx: usize) -> usize {
    let table = unsafe { *env };
    unsafe { *table.add(idx) }
}

pub unsafe fn get_string(env: JniEnv, s: JString) -> Option<String> {
    if s.is_null() || env.is_null() {
        return None;
    }
    let f: unsafe extern "system" fn(JniEnv, JString, *mut u8) -> *const c_char =
        unsafe { std::mem::transmute(fn_ptr(env, IDX_GET_STRING_UTF_CHARS)) };
    let p = unsafe { f(env, s, std::ptr::null_mut()) };
    if p.is_null() {
        return None;
    }
    let out = unsafe { CStr::from_ptr(p) }.to_string_lossy().to_string();
    let rel: unsafe extern "system" fn(JniEnv, JString, *const c_char) =
        unsafe { std::mem::transmute(fn_ptr(env, IDX_RELEASE_STRING_UTF_CHARS)) };
    unsafe { rel(env, s, p) };
    Some(out)
}

pub unsafe fn new_string(env: JniEnv, s: &str) -> JString {
    if env.is_null() {
        return std::ptr::null_mut();
    }
    let c = CString::new(s.replace('\0', " ")).unwrap_or_default();
    let f: unsafe extern "system" fn(JniEnv, *const c_char) -> JString =
        unsafe { std::mem::transmute(fn_ptr(env, IDX_NEW_STRING_UTF)) };
    unsafe { f(env, c.as_ptr()) }
}

/// 한 핸들 = 한 펫의 언어 두뇌 + 10마리 월드.
struct Session {
    brain: PetBrain,
    world: World,
}

struct Handle {
    session: Mutex<Session>,
}

/// 살아 있는 핸들 목록. 닫힌 핸들(또는 엉뚱한 값)로 들어온 호출이 해제된 메모리를
/// 건드리지 않도록, 포인터를 역참조하기 전에 여기서 확인한다.
fn live() -> &'static Mutex<HashSet<i64>> {
    static LIVE: OnceLock<Mutex<HashSet<i64>>> = OnceLock::new();
    LIVE.get_or_init(|| Mutex::new(HashSet::new()))
}

fn handle_ref<'a>(h: i64) -> Option<&'a Handle> {
    if h == 0 {
        return None;
    }
    let known = live().lock().ok().map(|set| set.contains(&h)).unwrap_or(false);
    if !known {
        return None;
    }
    unsafe { (h as *const Handle).as_ref() }
}

macro_rules! json_guard {
    ($env:expr, $body:expr) => {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| $body)) {
            Ok(s) => unsafe { new_string($env, &s) },
            Err(_) => unsafe { new_string($env, &json::error_json("jni panic")) },
        }
    };
}

fn with_session(h: i64, f: impl FnOnce(&mut Session) -> String) -> String {
    match handle_ref(h) {
        Some(handle) => match handle.session.lock() {
            Ok(mut s) => f(&mut s),
            Err(_) => json::error_json("brain lock poisoned"),
        },
        None => json::error_json("pet not open"),
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeVersion(
    env: JniEnv,
    _class: JObject,
) -> JString {
    json_guard!(env, json::version_json())
}

/// 마을 배치 + 가슴 LED 120상태 프레임 — 화면이 처음 한 번 받아 둔다.
#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeScene(
    env: JniEnv,
    _class: JObject,
) -> JString {
    json_guard!(env, json::scene_json())
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeOpen(
    env: JniEnv,
    _class: JObject,
    dir: JString,
) -> i64 {
    let path = unsafe { get_string(env, dir) };
    let session = match path {
        Some(p) if !p.trim().is_empty() => {
            let d = PathBuf::from(p);
            Session {
                brain: PetBrain::open(&d),
                world: World::open(&d),
            }
        }
        _ => Session {
            brain: PetBrain::in_memory(),
            world: World::in_memory(),
        },
    };
    let handle = Box::new(Handle {
        session: Mutex::new(session),
    });
    let raw = Box::into_raw(handle) as i64;
    if let Ok(mut set) = live().lock() {
        set.insert(raw);
    }
    raw
}

/// 월드만 여는 핸들 — 서비스가 쓴다. 두뇌를 메모리로만 들고 있어서 닫아도
/// 앱이 가르친 `pet_brain.bin` 을 덮어쓰지 않는다.
#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeWorldOpen(
    env: JniEnv,
    _class: JObject,
    dir: JString,
) -> i64 {
    let path = unsafe { get_string(env, dir) };
    let world = match path {
        Some(p) if !p.trim().is_empty() => World::open(&PathBuf::from(p)),
        _ => World::in_memory(),
    };
    let handle = Box::new(Handle {
        session: Mutex::new(Session {
            brain: PetBrain::in_memory(),
            world,
        }),
    });
    let raw = Box::into_raw(handle) as i64;
    if let Ok(mut set) = live().lock() {
        set.insert(raw);
    }
    raw
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeReact(
    env: JniEnv,
    _class: JObject,
    handle: i64,
    text: JString,
) -> JString {
    let text = unsafe { get_string(env, text) }.unwrap_or_default();
    json_guard!(env, with_session(handle, |s| {
        let r = s.brain.react(&text);
        json::reaction_json(&r)
    }))
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeLearn(
    env: JniEnv,
    _class: JObject,
    handle: i64,
    text: JString,
    target: i32,
) -> JString {
    let text = unsafe { get_string(env, text) }.unwrap_or_default();
    let target = target.max(0) as usize % STATE_COUNT;
    json_guard!(env, with_session(handle, |s| {
        let r = s.brain.learn_reaction(&text, target);
        json::reaction_json(&r)
    }))
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativePraise(
    env: JniEnv,
    _class: JObject,
    handle: i64,
    text: JString,
) -> JString {
    let text = unsafe { get_string(env, text) }.unwrap_or_default();
    json_guard!(env, with_session(handle, |s| {
        let r = s.brain.praise(&text);
        json::reaction_json(&r)
    }))
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeReset(
    env: JniEnv,
    _class: JObject,
    handle: i64,
) -> JString {
    json_guard!(env, with_session(handle, |s| {
        s.brain.reset();
        let r = s.brain.initial();
        json::reaction_json(&r)
    }))
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeSave(
    _env: JniEnv,
    _class: JObject,
    handle: i64,
) -> u8 {
    match handle_ref(handle).and_then(|h| h.session.lock().ok()) {
        Some(s) => match s.brain.save() {
            Ok(saved) => saved as u8,
            Err(_) => 0,
        },
        None => 0,
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeState(
    env: JniEnv,
    _class: JObject,
    id: i32,
) -> JString {
    let id = id.max(0) as usize % STATE_COUNT;
    json_guard!(env, json::state_by_id_json(id))
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeStates(
    env: JniEnv,
    _class: JObject,
) -> JString {
    json_guard!(env, json::states_json())
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeNames(
    env: JniEnv,
    _class: JObject,
) -> JString {
    json_guard!(env, json::names_json())
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeStats(
    env: JniEnv,
    _class: JObject,
    handle: i64,
) -> JString {
    json_guard!(env, with_session(handle, |s| {
        let (steps, corrections, praise) = s.brain.counts();
        json::stats_json(steps, corrections, praise, s.brain.mood_state(), s.brain.learned)
    }))
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeInitial(
    env: JniEnv,
    _class: JObject,
    handle: i64,
) -> JString {
    json_guard!(env, with_session(handle, |s| {
        let r = s.brain.initial();
        json::reaction_json(&r)
    }))
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeStateName(
    env: JniEnv,
    _class: JObject,
    id: i32,
) -> JString {
    let id = id.max(0) as usize % STATE_COUNT;
    json_guard!(env, state(id).name.to_string())
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeClose(
    _env: JniEnv,
    _class: JObject,
    handle: i64,
) {
    if handle == 0 {
        return;
    }
    let known = live().lock().map(|mut set| set.remove(&handle)).unwrap_or(false);
    if known {
        unsafe {
            // 닫기 전에 지금까지의 생활을 저장한다.
            if let Some(h) = (handle as *const Handle).as_ref() {
                if let Ok(s) = h.session.lock() {
                    let _ = s.brain.save();
                    let _ = s.world.save();
                }
            }
            drop(Box::from_raw(handle as *mut Handle));
        }
    }
}

// ---------------------------------------------------------------- 3D 월드

/// 화면에서 고른 번호 → 세계의 선택 번호.
///
/// 로봇은 15마리(마을 12 + 은행원·정비사·공장장)라 `ACTOR_COUNT` 로 감싸야 한다.
/// 예전에는 `VILLAGER_COUNT(12)` 로 나눠서 **역할 로봇(12~14번)을 누르면 다른 로봇이 골라졌다** —
/// "로봇 선택 안됨" 의 두 번째 원인이다.
fn selected_index(pet_index: i32, current: usize) -> usize {
    if pet_index < 0 {
        current
    } else {
        pet_index as usize % ACTOR_COUNT
    }
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeWorld(
    env: JniEnv,
    _class: JObject,
    handle: i64,
) -> JString {
    json_guard!(env, with_session(handle, |s| json::world_json(&s.world)))
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeWorldTick(
    env: JniEnv,
    _class: JObject,
    handle: i64,
    seconds: f32,
) -> JString {
    json_guard!(env, with_session(handle, |s| {
        s.world.catch_up(seconds);
        if s.world.tick % 8 == 0 {
            let _ = s.world.save();
        }
        json::world_json(&s.world)
    }))
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeWorldSay(
    env: JniEnv,
    _class: JObject,
    handle: i64,
    text: JString,
) -> JString {
    let text = unsafe { get_string(env, text) }.unwrap_or_default();
    json_guard!(env, with_session(handle, |s| {
        s.world.hear(&s.brain, &text);
        let _ = s.world.save();
        json::world_json(&s.world)
    }))
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeWorldTeach(
    env: JniEnv,
    _class: JObject,
    handle: i64,
    text: JString,
    pet_index: i32,
    state_id: i32,
) -> JString {
    let text = unsafe { get_string(env, text) }.unwrap_or_default();
    // 고를 수 있는 로봇은 **15마리 전부**(마을 12 + 은행원·정비사·공장장) — `VILLAGER_COUNT(12)` 로
    // 나눗셈하면 역할 로봇(12~14번)을 고를 때 엉뚱한 로봇이 골라진다.
    let pet = if pet_index < 0 {
        None
    } else {
        Some(pet_index as usize % ACTOR_COUNT)
    };
    let state = state_id.max(0) as usize % STATE_COUNT;
    json_guard!(env, with_session(handle, |s| {
        s.world.teach(&mut s.brain, &text, pet, state);
        let _ = s.world.save();
        json::world_json(&s.world)
    }))
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeWorldVisit(
    env: JniEnv,
    _class: JObject,
    handle: i64,
    pet_index: i32,
) -> JString {
    // 집 안 보기 — 그 로봇을 고르고 집으로 부른다.
    json_guard!(env, with_session(handle, |s| {
        if pet_index >= 0 && (pet_index as usize) < ACTOR_COUNT {
            let i = pet_index as usize;
            s.world.selected = i;
            s.world.call_home(i);
        }
        json::world_json(&s.world)
    }))
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeWorldSelect(
    env: JniEnv,
    _class: JObject,
    handle: i64,
    pet_index: i32,
) -> JString {
    json_guard!(env, with_session(handle, |s| {
        s.world.selected = selected_index(pet_index, s.world.selected);
        json::world_json(&s.world)
    }))
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeWorldReset(
    env: JniEnv,
    _class: JObject,
    handle: i64,
) -> JString {
    json_guard!(env, with_session(handle, |s| {
        s.brain.reset();
        s.world.reset();
        json::world_json(&s.world)
    }))
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeWorldSave(
    _env: JniEnv,
    _class: JObject,
    handle: i64,
) -> u8 {
    match handle_ref(handle).and_then(|h| h.session.lock().ok()) {
        Some(s) => match s.world.save() {
            Ok(saved) => saved as u8,
            Err(_) => 0,
        },
        None => 0,
    }
}

// ---------------------------------------------------------------- 3D 렌더러(OpenGL ES 3.0)

/// 프레임 사이 실제 경과 시간 — GL 스레드가 매 프레임 부른다. 폰이 느려도 세계는 제 속도로 흐른다.
fn frame_dt() -> f32 {
    static LAST: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    let now = std::time::Instant::now();
    let mut g = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let dt = match *g {
        Some(t) => now.duration_since(t).as_secs_f32(),
        None => 1.0 / 60.0,
    };
    *g = Some(now);
    // 0.001 초 ~ 0.05 초 — 한 프레임에 세계가 튀지 않게.
    dt.clamp(0.001, 0.05)
}

/// GL 스레드에서 매 프레임 — 세계를 제 속도로 굴린 뒤 러스트 GLES 렌더러로 직접 그린다.
#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeGlesFrame(
    _env: JniEnv,
    _class: JObject,
    handle: i64,
    width: i32,
    height: i32,
) {
    let dt = frame_dt();
    if let Some(h) = handle_ref(handle) {
        // 프레임 하나에서 패닉이 나도 프로세스를 죽이지 않는다 — Rust 패닉이 JNI 경계를
        // 넘으면 앱이 통째로 종료되므로, 화면이 한 프레임 비는 쪽을 택한다.
        // (뮤텍스가 중독되어도 안쪽 값을 되찾아 다음 프레임부터 이어서 그린다.)
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut s = h.session.lock().unwrap_or_else(|e| e.into_inner());
            s.world.tick(dt);
            crate::gles::frame(&s.world, width, height);
            // 30초에 한 번만 디스크에 남긴다(사고로 꺼져도 생활이 남게).
            if s.world.tick % 1800 == 0 {
                let _ = s.world.save();
            }
        }));
    }
}

/// GL 컨텍스트가 새로 만들어졌다 — GPU 자원을 다시 잡는다.
#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeGlesReset(_env: JniEnv, _class: JObject) {
    crate::gles::reset();
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeGlesSize(
    _env: JniEnv,
    _class: JObject,
    width: i32,
    height: i32,
) {
    crate::gles::set_size(width, height);
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeGlesOrbit(
    _env: JniEnv,
    _class: JObject,
    dx: f32,
    dy: f32,
) {
    crate::gles::orbit(dx, dy);
}

/// 두 손가락으로 지도 밀기 — 중점이 움직인 픽셀만큼 카메라 target 이 따라간다.
#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeGlesPan(
    _env: JniEnv,
    _class: JObject,
    dx: f32,
    dy: f32,
) {
    crate::gles::pan(dx, dy);
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeGlesZoom(
    _env: JniEnv,
    _class: JObject,
    scale: f32,
) {
    crate::gles::zoom(scale);
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeGlesHome(_env: JniEnv, _class: JObject) {
    crate::gles::home_view();
}

/// 로봇 눈높이(1인칭) — -1 이면 마을 시점.
#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeGlesEye(
    _env: JniEnv,
    _class: JObject,
    pet_index: i32,
) {
    crate::gles::set_eye(if pet_index < 0 { None } else { Some(pet_index as usize) });
}

#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeGlesEyePet(_env: JniEnv, _class: JObject) -> i32 {
    crate::gles::eye_pet().map(|i| i as i32).unwrap_or(-1)
}

/// 화면 좌표에서 로봇 고르기 — 러스트가 광선을 쏴 판정한다.
#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeGlesPick(
    _env: JniEnv,
    _class: JObject,
    handle: i64,
    x: f32,
    y: f32,
) -> i32 {
    match handle_ref(handle).and_then(|h| h.session.lock().ok().map(|s| crate::gles::pick(&s.world, x, y))) {
        Some(i) => i,
        None => -1,
    }
}

/// 화면 좌표에 있는 건물(집·차고·수리소·공장·은행·상가·매표소) 고르기 — 없으면 -1.
#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeGlesPickBuilding(
    _env: JniEnv,
    _class: JObject,
    handle: i64,
    x: f32,
    y: f32,
) -> i32 {
    match handle_ref(handle).and_then(|h| h.session.lock().ok().map(|s| crate::gles::pick_building(&s.world, x, y))) {
        Some(i) => i,
        None => -1,
    }
}

/// 건물 실내로 들어간다(-1 이면 마을로 나온다) — 실제로 들어간 번호를 돌려준다.
#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeGlesInterior(
    _env: JniEnv,
    _class: JObject,
    handle: i64,
    index: i32,
) -> i32 {
    match handle_ref(handle).and_then(|h| h.session.lock().ok().map(|s| crate::gles::enter_interior(&s.world, index))) {
        Some(i) => i,
        None => -1,
    }
}

/// 지금 실내를 보고 있으면 그 건물 번호, 아니면 -1.
#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeGlesInteriorIndex(
    _env: JniEnv,
    _class: JObject,
) -> i32 {
    crate::gles::interior_index()
}

/// 건물 이름·주인·단계·시설 상태 — `key=value` 줄들(화면 위 막대가 그대로 읽는다).
#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeGlesBuildingInfo(
    env: JniEnv,
    _class: JObject,
    handle: i64,
    index: i32,
) -> JString {
    let out = match handle_ref(handle).and_then(|h| h.session.lock().ok().map(|s| {
        let bs = crate::scene::buildings(&s.world);
        bs.get(index.max(0) as usize).map(|b| b.info(&s.world)).unwrap_or_default()
    })) {
        Some(s) => s,
        None => String::new(),
    };
    unsafe { new_string(env, &out) }
}

/// 월드 좌표 → 화면 px — 말풍선·이름표를 띄울 자리. "x,y" 또는 빈 문자열.
/// 마지막으로 그린 프레임의 행렬을 쓰므로 월드 락을 잡지 않는다.
#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeGlesProject(
    env: JniEnv,
    _class: JObject,
    _handle: i64,
    x: f32,
    y: f32,
    z: f32,
) -> JString {
    let out = match crate::gles::project(x, y, z) {
        Some((px, py)) => format!("{px:.1},{py:.1}"),
        None => String::new(),
    };
    unsafe { new_string(env, &out) }
}

/// 로봇 15마리 머리 위 좌표를 한 번에 — "x,y x,y - …"(화면 밖은 `-`).
/// HUD 가 매 프레임 이름표·말풍선을 부드럽게 따라가게 한다.
#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeGlesOverlay(
    env: JniEnv,
    _class: JObject,
    handle: i64,
) -> JString {
    let _ = handle;
    let out = crate::gles::overlay();
    unsafe { new_string(env, &out) }
}

/// 디스크의 `world_state.bin` 을 다시 읽는다 — 백그라운드 진행을 덮어쓰지 않게.
#[no_mangle]
pub extern "system" fn Java_com_hsh88888_rustpet_NativePet_nativeWorldReload(
    env: JniEnv,
    _class: JObject,
    handle: i64,
) -> JString {
    json_guard!(env, with_session(handle, |s| {
        s.world.reload();
        json::world_json(&s.world)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_robot_on_screen_maps_to_itself_when_selected() {
        for i in 0..ACTOR_COUNT as i32 {
            assert_eq!(selected_index(i, 0), i as usize, "로봇 {i}번이 다른 번호로 골라졌다");
        }
        // 빈 곳(-1)은 그대로 둔다.
        assert_eq!(selected_index(-1, 7), 7);
        // 범위 밖은 15로 감싼다.
        assert_eq!(selected_index(ACTOR_COUNT as i32, 0), 0);
    }
}
