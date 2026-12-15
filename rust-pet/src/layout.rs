//! 마을 배치 `v2.0.0` — 땅·마을·상가 거리·**맨몸 달리기 타원 트랙**·**자동차 S자 서킷**·
//! 차고·수리소·놀이공원·협동조합 공장·마을 은행·신규 주거 단지의 좌표를 **한 곳에서** 정한다.
//!
//! 3D 화면은 러스트 OpenGL ES 렌더러(`scene`)가 이 좌표로 직접 메시를 만든다. 그래서
//! 이동·충돌 판단과 화면의 구조물 위치가 어긋나지 않는다.
//!
//! 좌표 규약: 방위각 `a` 의 점은 `(x, z) = (sin a · r, cos a · r)` (집 방위각과 같은 규약).
//! -z 가 북쪽(화면 위), +z 가 남쪽(화면 아래)이다.
//!
//! ```text
//!   ┌────────────────────────────── 대지(둥근 사각형) ──────────────────────────────┐
//!   │ ╭─ 자동차 S자 서킷 ─╮  ┌차고·수리소┐  ╭타원 트랙╮  ( 둥근 마을 )  상가 6칸  ┌놀이공원┐│
//!   │ │ (서쪽 끝, 헤어핀) │  │(둘 사이) │  │ 맨몸 달리기│  집15·가운데 공원 │  ·은행  ││롤러코스터││
//!   │ ╰───────────────────╯  └──────────┘  ╰─────────╯   (24° 고리)     │과수원  ││관람차·회││
//!   └──────────────────────────────────────────────────────────────────────────────┘
//! ```
//!
//! v3.3 — 사용자가 표시한 사진대로 **상가 6칸과 은행을 동쪽(과수원 앞)으로 물리고**,
//! 그 자리까지 주거 원형을 키워 집 15채를 24° 고리 하나에 고르게 놓았다. 가운데 공원도
//! 그만큼 시원하게 다시 지었다. 좌표는 여전히 이 파일 한 곳에서만 정한다.
//!
//! v3.4 — 사용자가 두 번째 사진(빨간 큰 타원·파란 상가)대로 **마을 중심부를 다시 키웠다**.
//!  · 상가 6칸 + 은행은 대지 맨 오른쪽(동쪽 외곽 도로 안쪽, x 71)까지 밀었다.
//!  · 집 15채는 반지름 고리가 아니라 **가로로 긴 타원**(반축 40 × 23.5m) 둘레에 앉는다 —
//!    서쪽은 달리기 트랙 동쪽 도로, 동쪽은 상가 앞 보도, 북쪽은 놀이공원 아래 둘레길,
//!    남쪽은 서킷 위 둘레길이 한계다. 타원 안쪽은 전부 공원이고 한가운데 분수 광장이 있다.
//!  · 그래서 마을 좌표는 이제 `polar(방위, 반지름)` 이 아니라 `ring(방위, 배율)` 로 읽는다
//!    (`ring(a, 1.0)` 이 집 고리, `0.56` 이 산책로, `0.78` 이 공원 잔디).
//!
//! v3.5 — 사용자가 동그라미 친 **거미줄 같은 15갈래 방사형 도로**를 없앴다.
//!  · 공원을 바퀴살처럼 찢던 직선 15갈래 대신, 집 15채 현관을 한 줄로 잇는
//!    **집 앞 순환 오솔길**(`lane_point`) 하나와, 분수 광장에서 남·동·북·서로
//!    완만히 휘어 나가는 **4방향 오솔길**(`trail_point`)만 남겼다.
//!  · 그 자리에 연못(다리·수련)·정자·꽃밭·아치·조형물·숲(cluster)·벤치·가로등을 채워
//!    진짜 공원처럼 만들었다. 집과 집 사이 빈 틈도 나무·생울타리·화단으로 이어 붙였다.

use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

// ---------------------------------------------------------------- 축척

/// 마을 전체를 그리는 배율 — v3.3 에서 **1.0** 으로 되돌렸다.
///
/// v3.2 는 클로드판 축척을 따라 1.5 로 키웠지만 그러면 기본 집이 7×6m 로 커져
/// "기본 집이 너무 크다(나중에 집을 올리면 부담)"는 지적이 나왔다. 그래서 설계 단위가
/// 곷 화면 미터가 되게 1.0 으로 내리고, 집 몸체는 3.9×3.4m(지붕 처마 포함)로 새로 잡았다.
/// 엔진은 계속 **설계 단위**로 계산하고(`layout.rs` 의 모든 좌표·거리), WebView 는 마을 그룹
/// 하나(`MV.root`)에 이 배율을 걸어 그린다(`assets/core.js` 의 `MV.S`). 로봇은 모델 크기를
/// 그대로 두어야 해서 배율 없는 그룹(`MV.actors`)에 살고, 스냅샷 좌표를 이 값으로 곱해 옮긴다.
/// 두 값이 어긋나면 로봇이 건물 속을 걷게 되므로 테스트가 둘을 묶어 둔다.
pub const LAYOUT_SCALE: f32 = 1.0;

// ---------------------------------------------------------------- 대지

/// 대지(둥근 사각형) — 왼쪽 자동차 서킷부터 오른쪽 놀이공원, 아래 신규 주거 단지까지.
pub const GROUND_X0: f32 = -118.0;
pub const GROUND_X1: f32 = 92.0;
/// v4.2.0 — 놀이공원을 4배(가로 2배 · 세로 2배)로 키우며 대지를 북쪽으로 늘렸다(공원 북끝 −124).
pub const GROUND_Z: f32 = 128.0;
pub const GROUND_CORNER: f32 = 16.0;
/// 대지 가장자리에서 이만큼 안쪽까지만 걷는다.
pub const WALK_MARGIN: f32 = 0.8;
/// 예전 이름 호환 — 대지의 대략적인 크기(중심에서 가장 먼 가장자리).
pub const GROUND_RADIUS: f32 = 118.0;

// ---------------------------------------------------------------- 마을

/// 마을 판의 가운데 — v3.4 에서 타원의 중심을 대지 가운데(동쪽 상가 앞)까지 옮겼다.
pub const VILLAGE_CX: f32 = 22.0;
pub const VILLAGE_CZ: f32 = 1.5;
/// 집 15채가 앉는 **큰 타원**의 반축 — 가로 78.4m · 세로 44m.
///
/// 한계: 서쪽은 달리기 트랙 동쪽 도로와 심판 자리(x −19.5), 동쪽은 상가 앞 보도(x 64.6),
/// 북쪽은 놀이공원 아래 둘레길(z −22.5), 남쪽은 서킷 위 둘레길(z 27)이다.
/// 집 반깊이(1.65)까지 재서 그 안에서 최대로 잡았다.
pub const HOUSE_RX: f32 = 39.2;
pub const HOUSE_RZ: f32 = 22.0;
/// 마을 판(잔디·나무 둘레) 배율 — 집 고리 바깥 한 겹.
pub const VILLAGE_K: f32 = 1.06;
/// 가운데 공원 잔디 배율.
pub const PARK_K: f32 = 0.78;
/// 공원을 두르는 산책로 배율.
pub const WALKWAY_K: f32 = 0.56;
/// 집 앞마당(현관 앞)에서 쉬는 자리의 배율.
pub const HOUSE_STAND_K: f32 = 0.90;
/// 집 앞 **순환 오솔길** 배율 — 현관 앞(0.895)과 집 사이(0.845)를 잇는 물결.
///
/// v3.5 — 공원을 바퀴살처럼 찢던 15갈래 직선 길을 없애고, 집 15채 현관을 한 줄로
/// 잇는 완만한 오솔길 하나로 바꿨다. 집 앞에서는 0.895 로 다가가고 집 사이에서는
/// 0.845 로 안쪽으로 물러나므로 위에서 보면 부드러운 물결(스캘럽)이 된다.
pub const LANE_K_DOOR: f32 = 0.895;
pub const LANE_K_GAP: f32 = 0.845;

/// 집 앞 순환 오솔길의 배율 — 방위 `angle` 에서.
pub fn lane_k(angle: f32) -> f32 {
    let u = angle.rem_euclid(HOUSE_STEP) / HOUSE_STEP;
    let bump = 0.5 * (1.0 + (u * TAU).cos());
    LANE_K_GAP + (LANE_K_DOOR - LANE_K_GAP) * bump
}

/// 집 앞 순환 오솔길 위의 점.
pub fn lane_point(angle: f32) -> (f32, f32) {
    ring(angle, lane_k(angle))
}

/// 공원 안 **4방향 오솔길** — (방위, 첫 번째 휨(m), 두 번째 휨(m)).
///
/// 분수 광장 테두리에서 남(12°)·동(84°)·북(204°)·서(276°)로 나가 집 앞 순환
/// 오솔길에 닿는다. 세 방향은 길목(동·서·북)과 같은 방위라 길이 자연스럽게 이어진다.
pub const TRAILS: [(f32, f32, f32); 4] = [
    (12.0 * PI / 180.0, 2.0, 1.2),
    (84.0 * PI / 180.0, -1.8, 1.1),
    (204.0 * PI / 180.0, 1.6, 1.0),
    (276.0 * PI / 180.0, -1.6, 1.1),
];

/// 오솔길 i 의 진행도 `t` (0 = 광장 테두리 → 1 = 순환 오솔길) → 좌표.
pub fn trail_point(i: usize, t: f32) -> (f32, f32) {
    let (a0, b1, b2) = TRAILS[i.min(TRAILS.len() - 1)];
    let start = polar(a0, PLAZA_RADIUS + 0.25);
    let end = lane_point(a0);
    let (dx, dz) = (end.0 - start.0, end.1 - start.1);
    let len = (dx * dx + dz * dz).sqrt().max(1e-4);
    let bow = b1 * (PI * t).sin() + b2 * (2.0 * PI * t).sin();
    (
        start.0 + dx * t - dz / len * bow,
        start.1 + dz * t + dx / len * bow,
    )
}

/// 오솔길 i 를 n 등분한 점들 — 화면과 경유점이 같은 점을 쓴다.
pub fn trail_samples(i: usize, n: usize) -> Vec<(f32, f32)> {
    (0..=n).map(|k| trail_point(i, k as f32 / n as f32)).collect()
}

// ---------------------------------------------------------------- 중앙 공원 소품

/// 공원 연못 — 남서쪽. 물 위에 작은 나무다리와 수련이 있다.
pub const POND_ANGLE: f32 = 316.0 * PI / 180.0;
pub const POND_K: f32 = 0.48;
pub const POND_RX: f32 = 4.3;
pub const POND_RZ: f32 = 3.0;
/// 정자 — 북동쪽. 앉아서 쉬는 자리.
pub const PAVILION_ANGLE: f32 = 134.0 * PI / 180.0;
pub const PAVILION_K: f32 = 0.42;
/// 꽃밭 — 남동쪽. 덩굴 아치로 들어간다.
pub const MEADOW_ANGLE: f32 = 46.0 * PI / 180.0;
pub const MEADOW_K: f32 = 0.46;
pub const MEADOW_R: f32 = 3.4;
/// 덩굴 아치(꽃밭 입구)와 조형물(광장 북쪽).
pub const ARBOR: (f32, f32) = (31.3, 6.5);
pub const SCULPTURE: (f32, f32) = (24.0, -7.0);

/// 공원 연못 가운데.
pub fn pond_center() -> (f32, f32) {
    ring(POND_ANGLE, POND_K)
}

/// 공원 정자 가운데.
pub fn pavilion_center() -> (f32, f32) {
    ring(PAVILION_ANGLE, PAVILION_K)
}

/// 공원 꽃밭 가운데.
pub fn meadow_center() -> (f32, f32) {
    ring(MEADOW_ANGLE, MEADOW_K)
}
/// 분수 광장(타일) 반지름과 분수대 반지름.
pub const PLAZA_RADIUS: f32 = 5.0;
pub const FOUNTAIN_RADIUS: f32 = 2.2;
/// 예전 이름 호환 — 타원의 긴 반축.
pub const VILLAGE_RADIUS: f32 = HOUSE_RX;
/// 집 기단의 반폭(옆 방향)·반깊이(안쪽 방향) — 충돌 상자.
/// v3.3 — 집 몸체 3.6×3.0m · 지붕 처마까지 3.9×3.3m(화면 = 설계 단위).
pub const HOUSE_HALF_W: f32 = 1.96;
pub const HOUSE_HALF_D: f32 = 1.65;
/// 집 수 — 마을 로봇 10 + 심판·상인·은행장·새 이웃 5.
pub const HOUSE_COUNT: usize = 15;
/// 이웃한 집 사이 방위 간격(24°).
pub const HOUSE_STEP: f32 = TAU / HOUSE_COUNT as f32;
/// 마을에서 트랙(서)·상가(동)·놀이공원(북)으로 나가는 길목 방위.
///
/// 집 15채를 24° 격자(0°, 24°, …)에 고르게 놓으므로 길목은 언제나 집과 집
/// **사이 칸의 가운데**(12°+24°k)로 낸다.
pub const EAST_GATE: f32 = 84.0 * PI / 180.0;
pub const WEST_GATE: f32 = 276.0 * PI / 180.0;
/// 놀이공원 정문(x 2) 쪽으로 비스듬히 나가는 북쪽 길목 — 204°(슬롯 8·9 사이).
pub const NORTH_GATE: f32 = 204.0 * PI / 180.0;
/// 마을 광장(음악당)으로 나가는 북동 길목 — 156°(슬롯 6·7 사이).
pub const SQUARE_GATE: f32 = 156.0 * PI / 180.0;

// ---------------------------------------------------------------- 상가 거리(동쪽)

pub const SHOP_COUNT: usize = 6;
/// 상점 건물 중심의 x — v3.4 에서 대지 맨 오른쪽(동쪽 외곽 도로 안쪽)까지 밀었다.
/// 상점 5칸 + 충전소가 z 방향으로 한 줄로 붙어 있고, 정면(서쪽)이 마을을 본다.
pub const SHOP_X: f32 = 71.0;
/// 이웃한 상점 사이 간격(= 상점 폭).
pub const SHOP_STEP: f32 = 4.9;
/// 상점 건물 반폭·반깊이.
pub const SHOP_HALF_W: f32 = 2.45;
pub const SHOP_HALF_D: f32 = 1.75;
/// 상점 정면이 바라보는 쪽(마을 쪽 = 서쪽). Rect 규약의 방위.
pub const SHOP_FACING: f32 = PI / 2.0;
/// 손님이 서는 카운터 앞 x.
pub const SHOP_COUNTER_X: f32 = 68.9;
/// 상가 앞 광장(둥근 사각형) 범위 — 마을 타원 동쪽 끝(61.5)과 상점 앞벽(69.25) 사이.
pub const STREET_X0: f32 = 64.6;
pub const STREET_X1: f32 = 75.6;
pub const STREET_Z: f32 = 16.2;
/// 예전 이름 호환.
pub const SHOP_STREET_ANGLE: f32 = EAST_GATE;

// ---------------------------------------------------------------- 협동조합 공장(북서쪽)

/// 공장 건물 중심 — 태양광 단지 바로 위(북서쪽) 넓은 마당.
pub const FACTORY_CX: f32 = -76.0;
pub const FACTORY_CZ: f32 = -48.0;
/// 공장 몸체 반폭(x)·반깊이(z) — 안쪽은 열린 작업장이다.
pub const FACTORY_HALF_W: f32 = 6.4;
pub const FACTORY_HALF_D: f32 = 5.2;
/// 공장 벽 두께과 문 폭(남쪽 정면 가운데).
pub const WALL_T: f32 = 0.28;
pub const FACTORY_DOOR: f32 = 3.6;
/// 공장 정면이 바라보는 방위 — 남쪽(+z).
pub const FACTORY_FACING: f32 = PI;

/// 공장 안 작업 자리 — 컨베이어·기계·창고 앞(공장 중심 기준 상대 좌표).
pub const FACTORY_SPOTS_LOCAL: [(f32, f32, &str); 5] = [
    (-3.2, 1.6, "conveyor"),
    (-0.4, 1.6, "conveyor"),
    (3.0, 0.6, "machine"),
    (4.4, -2.6, "warehouse"),
    (0.0, -3.0, "packing"),
];

/// 공장 안 작업 자리(월드 좌표).
pub fn factory_spot(k: usize) -> (f32, f32, &'static str) {
    let (dx, dz, kind) = FACTORY_SPOTS_LOCAL[k.min(FACTORY_SPOTS_LOCAL.len() - 1)];
    (FACTORY_CX + dx, FACTORY_CZ + dz, kind)
}

/// 공장 안 좌표인가(문 안쪽 작업장).
pub fn factory_inside(x: f32, z: f32) -> bool {
    (x - FACTORY_CX).abs() < FACTORY_HALF_W - 0.2 && (z - FACTORY_CZ).abs() < FACTORY_HALF_D - 0.2
}

/// 공장 문(남쪽 벽 가운데) 좌표와 안쪽으로 들어가는 방향.
pub fn factory_door() -> (f32, f32) {
    (FACTORY_CX, FACTORY_CZ + FACTORY_HALF_D)
}

// ---------------------------------------------------------------- 태양광 발전 단지(서쪽)

/// 태양광 패널 단지 범위 — 서쪽 끝, 마을과 타원 트랙의 서쪽.
pub const SOLAR_X0: f32 = -110.0;
pub const SOLAR_X1: f32 = -88.0;
pub const SOLAR_Z0: f32 = -32.0;
pub const SOLAR_Z1: f32 = 32.0;
/// 패널 열 수(시안과 같은 11열).
pub const SOLAR_ROWS: usize = 11;
/// 배전실(협동조합 배전) 중심.
pub const SOLAR_SUB: (f32, f32) = (-96.0, -30.2);
/// 공장 수전실(전력을 받는 곳).
pub fn coop_intake() -> (f32, f32) {
    (FACTORY_CX + FACTORY_HALF_W - 0.6, FACTORY_CZ + FACTORY_HALF_D + 0.8)
}
/// 전봇대 2기 — 배전실 → 수전실 짧은 전력선.
pub fn power_poles() -> [(f32, f32); 2] {
    let a = SOLAR_SUB;
    let b = coop_intake();
    let t = [0.35f32, 0.65];
    t.map(|k| (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k))
}

/// 패널 열 k 의 z 좌표(시안 solar.js 와 같은 간격).
pub fn solar_row_z(k: usize) -> f32 {
    const ROWS: [f32; SOLAR_ROWS] = [-23.5, -18.9, -14.3, -9.7, -5.1, 3.0, 7.6, 12.2, 16.8, 21.4, 26.0];
    ROWS[k.min(SOLAR_ROWS - 1)]
}

/// 태양광 단지에서 일하는 로봇의 자리 k — 패널 사이 길.
pub fn solar_work_spot(k: usize) -> (f32, f32) {
    let row = k % SOLAR_ROWS;
    let x = SOLAR_X1 - 2.2 - (k / SOLAR_ROWS) as f32 * 4.5;
    (x, solar_row_z(row))
}

/// 태양광 단지 안인가.
pub fn solar_inside(x: f32, z: f32) -> bool {
    x > SOLAR_X0 - 1.0 && x < SOLAR_X1 + 1.0 && z > SOLAR_Z0 - 1.0 && z < SOLAR_Z1 + 1.0
}

// ---------------------------------------------------------------- 마을 광장 · 과수원 · 주차장

/// 마을 광장 — v3.4 에서 타원이 커진 만큼 동쪽(놀이공원 동남쪽·상가 북쪽)으로 옮겼다.
pub const PLAZA_X0: f32 = 47.0;
pub const PLAZA_X1: f32 = 61.0;
pub const PLAZA_Z0: f32 = -32.0;
pub const PLAZA_Z1: f32 = -20.0;
pub const MUSIC_HALL: (f32, f32) = (54.0, -26.0);

/// 과수원 — v3.4 에서 상가 자리와 겹치지 않게 **상가 북쪽(놀이공원 주차장 아래)**
/// 좁은 밭으로 줄이고, 남동쪽 자투리에 작은 밭 하나를 더 두었다.
pub const ORCHARD_X0: f32 = 62.0;
pub const ORCHARD_X1: f32 = 78.0;
pub const ORCHARD_Z0: f32 = -30.0;
pub const ORCHARD_Z1: f32 = -17.5;
/// 과수나무 그루 수(두 밭 합계 — 북밭 9 + 남밭 3).
pub const ORCHARD_TREES: usize = 12;

/// 놀이공원 주차장 — 공원 동쪽.
pub const PARKING_X0: f32 = 62.0;
pub const PARKING_X1: f32 = 84.0;
pub const PARKING_Z0: f32 = -46.0;
pub const PARKING_Z1: f32 = -32.0;

// ---------------------------------------------------------------- 마을 은행(상가 아래)

pub const BANK_CX: f32 = 71.0;
pub const BANK_CZ: f32 = 21.2;
pub const BANK_HALF_W: f32 = 4.2;
pub const BANK_HALF_D: f32 = 3.2;
pub const BANK_DOOR: f32 = 2.4;
/// 은행 정면은 북쪽(-z) — 상가 거리 쪽을 본다.
pub const BANK_FACING: f32 = 0.0;

pub fn bank_inside(x: f32, z: f32) -> bool {
    (x - BANK_CX).abs() < BANK_HALF_W - 0.2 && (z - BANK_CZ).abs() < BANK_HALF_D - 0.2
}

pub fn bank_door() -> (f32, f32) {
    (BANK_CX, BANK_CZ - BANK_HALF_D)
}

/// 은행 창구 앞 줄서는 자리.
pub fn bank_queue(k: usize) -> (f32, f32) {
    // 은행 문 **앞**에 줄을 선다 — 예전엔 건물 안(창구)이라, 벽을 통과하지 못한 로봇이
    //  문 앞에서 맴돌았다(v3.2). 창구 앞에 서면 은행장이 바로 응대한다.
    (BANK_CX - 1.4 + 1.4 * (k.min(3)) as f32, BANK_CZ - BANK_HALF_D - 1.1)
}

/// 은행장이 서는 자리 — 창구 옆 데스크(손님이 들어오면 바로 보인다).
pub fn bank_post() -> (f32, f32) {
    (BANK_CX + 3.1, BANK_CZ + 0.3)
}

// ---------------------------------------------------------------- 신규 주거 단지(남쪽)

/// 단지 집 수 — 심판·상인·은행장 + 새 이웃 둘, 그리고 예비 자리.
pub const DISTRICT_COUNT: usize = 5;
/// 앞으로 더 늘어날 로봇까지 받을 수 있는 자리 수.
pub const DISTRICT_CAPACITY: usize = 8;
pub const DISTRICT_HALF_W: f32 = 1.96;
pub const DISTRICT_HALF_D: f32 = 1.65;

/// 집 15칸의 방위 슬롯(24°×슬롯) — 마을 로봇 10채와 단지(심판·상인·은행장·새 이웃) 5채를
/// 한 고리에 **번갈아** 앉힌다. 그래야 역할 로봇 집이 한쪽에 몰리지 않는다.
const HOUSE_SLOTS: [usize; HOUSE_COUNT] = [0, 1, 2, 4, 5, 7, 8, 10, 11, 13, 3, 6, 9, 12, 14];

/// 슬롯의 방위 — 0° 가 남쪽, 90° 가 동쪽, 180° 가 북쪽.
pub fn slot_angle(slot: usize) -> f32 {
    (slot.min(HOUSE_COUNT - 1)) as f32 * HOUSE_STEP
}

/// 슬롯 s 의 집 중심·현관 앞 자리·집이 바라보는 방위.
pub fn slot_center(slot: usize) -> (f32, f32) {
    ring(slot_angle(slot), 1.0)
}

pub fn slot_stand(slot: usize) -> (f32, f32) {
    let a = slot_angle(slot);
    let (sa, ca) = a.sin_cos();
    (
        VILLAGE_CX + sa * HOUSE_RX * HOUSE_STAND_K + ca * 0.62,
        VILLAGE_CZ + ca * HOUSE_RZ * HOUSE_STAND_K - sa * 0.62,
    )
}

/// 집 안 두 주민이 현관 앞에 나란히 서는 자리 — `k` = 0 왼쪽, 1 오쫘쪽.
///
/// v4.1.0 — 한 집에 둘이 살기 때문에 같은 자리에 포개지지 않게 집 앞을 따라
/// 0.55m씩 벌려 놓는다(현관은 가운데 비켜 둔다).
pub fn pair_stand(slot: usize, k: usize) -> (f32, f32) {
    let a = slot_angle(slot);
    let (sa, ca) = a.sin_cos();
    let side = if k == 0 { 0.55 } else { -0.55 };
    (
        VILLAGE_CX + sa * HOUSE_RX * HOUSE_STAND_K + ca * (0.62 + side),
        VILLAGE_CZ + ca * HOUSE_RZ * HOUSE_STAND_K - sa * (0.62 + side),
    )
}

/// 한 집에 사는 둘의 짝 — 2h 와 2h+1 이 h번 집.
pub fn pet_house(i: usize) -> usize {
    (i / 2).min(HOUSE_COUNT - 1)
}

/// 주민 i 가 사는 집의 방위·중심·현관 앞 자리.
pub fn pet_home_angle(i: usize) -> f32 {
    slot_angle(HOUSE_SLOTS[pet_house(i)])
}

pub fn pet_home_center(i: usize) -> (f32, f32) {
    slot_center(HOUSE_SLOTS[pet_house(i)])
}

pub fn pet_stand(i: usize) -> (f32, f32) {
    pair_stand(HOUSE_SLOTS[pet_house(i)], i % 2)
}

/// 단지 집 i 의 중심 — 마을 로봇 집 사이 슬롯에 한 고리로 앉는다(v3.3).
pub fn district_center(i: usize) -> (f32, f32) {
    slot_center(HOUSE_SLOTS[(PET_SLOT_BASE + i.min(DISTRICT_COUNT - 1)).min(HOUSE_COUNT - 1)])
}

/// 단지 집 i 의 현관 앞.
pub fn district_stand(i: usize) -> (f32, f32) {
    slot_stand(HOUSE_SLOTS[(PET_SLOT_BASE + i.min(DISTRICT_COUNT - 1)).min(HOUSE_COUNT - 1)])
}

/// `HOUSE_SLOTS` 에서 단지(역할 로봇) 다섯 칸이 시작하는 자리 — 앞의 열 칸이 마을 로봇 집.
const PET_SLOT_BASE: usize = 10;

// ---------------------------------------------------------------- 놀이터

/// 놀이터 — 마을 안 남서쪽(집과 집 사이 빈 칸).
/// 놀이터 — 공원 안 남서쪽(집과 집 사이 빈 칸, 산책로 바깥).
pub const PLAYGROUND_ANGLE: f32 = 228.0 * PI / 180.0;
/// 놀이터 자리(타원 배율).
pub const PLAYGROUND_K: f32 = 0.70;
/// 놀이터 기구 배치를 키우는 배율.
pub const PLAYGROUND_SCALE: f32 = 0.7;
/// 모래판 반지름.
pub const SANDBOX_RADIUS: f32 = 2.06 * PLAYGROUND_SCALE;

// ---------------------------------------------------------------- 타원 트랙(맨몸 달리기)

/// 타원 트랙 중심 — 마을 서쪽.
pub const TRACK_CX: f32 = -33.0;
pub const TRACK_CZ: f32 = 0.0;
/// 달리는 선(두 차선의 가운데)의 반축 — x 는 짧고 z 는 길다.
pub const TRACK_AX: f32 = 11.0;
pub const TRACK_AZ: f32 = 19.0;
/// 트랙 노면 반폭.
pub const TRACK_HALF_WIDTH: f32 = 1.35;
/// 두 주자의 차선 간격(가운데에서 ±).
pub const LANE_OFFSET: f32 = 0.45;
/// 한 바퀴 길이(m) — 타원 둘레(라마누잔 근사).
pub const LAP_LENGTH: f32 = 95.94;
/// 예전 이름 호환 — 트랙의 대표 반지름.
pub const TRACK_RADIUS: f32 = TRACK_AZ;

/// 타원 매개변수 φ 의 점(차선 반영).
fn ellipse(phi: f32, lane: f32) -> (f32, f32) {
    let (s, c) = phi.sin_cos();
    (
        TRACK_CX + c * (TRACK_AX + LANE_OFFSET * lane),
        TRACK_CZ + s * (TRACK_AZ + LANE_OFFSET * lane),
    )
}

/// 진행도(호 길이 비율) → 타원 매개변수. 그래야 긴 변·짧은 변에서 같은 빠르기로 달린다.
fn phi_of(progress: f32) -> f32 {
    const N: usize = 512;
    static TABLE: OnceLock<Vec<f32>> = OnceLock::new();
    let t = TABLE.get_or_init(|| {
        let mut acc = vec![0.0f32; N + 1];
        let mut prev = ellipse(0.0, 0.0);
        for k in 1..=N {
            let p = ellipse(k as f32 / N as f32 * TAU, 0.0);
            acc[k] = acc[k - 1] + ((p.0 - prev.0).powi(2) + (p.1 - prev.1).powi(2)).sqrt();
            prev = p;
        }
        let total = acc[N];
        acc.iter().map(|v| v / total).collect()
    });
    let p = progress.rem_euclid(1.0);
    let (mut lo, mut hi) = (0usize, N);
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if t[mid] <= p {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let span = (t[hi] - t[lo]).max(1e-6);
    let f = (p - t[lo]) / span;
    (lo as f32 + f) / N as f32 * TAU
}

/// 맨몸 달리기 트랙 위 진행도(0..1) → 좌표. 0 이 마을 쪽(동쪽) 결승선이고 한 바퀴 돈다.
/// `lane` 은 -1(안쪽)·+1(바깥쪽).
pub fn track_point(progress: f32, lane: f32) -> (f32, f32) {
    ellipse(phi_of(progress), lane)
}

/// 트랙 위 진행도 → 달리는 방향 yaw.
pub fn track_yaw(progress: f32) -> f32 {
    let phi = phi_of(progress);
    let (s, c) = phi.sin_cos();
    let dx = -s * TRACK_AX;
    let dz = c * TRACK_AZ;
    dz.atan2(dx) + PI / 2.0
}

/// 두 주자의 출발 자리(결승선 바로 앞, 차선별) — 맨몸 달리기.
pub fn start_point(slot: usize) -> (f32, f32) {
    let lane = if slot == 0 { 1.0 } else { -1.0 };
    track_point(-0.006, lane)
}

/// 맨몸 달리기 결승선 점(트랙 가운데 선).
pub fn finish_point() -> (f32, f32) {
    track_point(0.0, 0.0)
}

/// 심판 자리 — 결승선 바로 바깥(마을 쪽).
pub fn referee_post() -> (f32, f32) {
    let (x, z) = finish_point();
    (x + TRACK_HALF_WIDTH + 1.2, z - 2.4)
}

/// 트랙 바깥 관중석(응원 자리) — 결승선 옆 마을 쪽.
pub fn stand_point(k: usize) -> (f32, f32) {
    let (x, z) = finish_point();
    let side = if k % 2 == 0 { 1.0 } else { -1.0 };
    let row = (k / 2) as f32;
    (x + TRACK_HALF_WIDTH + 1.4 + 0.7 * ((k / 2) % 2) as f32, z + side * (3.6 + 1.1 * row))
}

/// 트랙 안쪽 잔디(가로질러 가지 않게 밀어내는 영역) 안인가.
fn in_infield(x: f32, z: f32) -> Option<(f32, f32)> {
    let ax = TRACK_AX - TRACK_HALF_WIDTH - 0.3;
    let az = TRACK_AZ - TRACK_HALF_WIDTH - 0.3;
    let dx = (x - TRACK_CX) / ax;
    let dz = (z - TRACK_CZ) / az;
    let d = (dx * dx + dz * dz).sqrt();
    if d < 1.0 {
        let k = if d < 1e-4 { 1.0 } else { 1.0 / d };
        let dx = if d < 1e-4 { 1.0 } else { dx };
        Some((TRACK_CX + dx * k * ax, TRACK_CZ + dz * k * az))
    } else {
        None
    }
}

// ---------------------------------------------------------------- 자동차 S자 서킷(서쪽 끝)

/// 자동차 서킷 중심.
pub const CIRCUIT_CX: f32 = -10.0;
pub const CIRCUIT_CZ: f32 = 60.0;
/// 서킷 노면 반폭 — 자동차 두 대가 나란히 달린다(시안 3.4).
///
/// 화면(`assets/works.js` 의 `CIRCUIT_HW = 3.4`)과 **같은 값**이다 — 흰 테두리선은
/// 중심선에서 `CAR_HALF_WIDTH - 0.28` 에 그려지므로, 차는 그보다 안쪽으로만 달려야 한다.
pub const CAR_HALF_WIDTH: f32 = 3.4;
/// (옛 값) 두 차의 차선 간격 — 이제 경주차는 `car_lane()` 미터 차선을 쓴다.
pub const CAR_LANE: f32 = 1.25;

/// 경주 카트 한 대의 차체 길이·폭(m) — 화면(`works.js` 의 `MV.makeKart`)의 1.9 × 1.26 m 에
/// 범퍼·스포일러 여유를 더한 값. 차 두 대가 이 상자 안에서 겹치면 3D 화면에서도 겹친다.
pub const CAR_BODY_LEN: f32 = 2.2;
pub const CAR_BODY_W: f32 = 1.4;
/// 트랙 흰 선까지 남기는 여유 — 차체 반폭 0.7 m + 0.35 m.
pub const CAR_EDGE_MARGIN: f32 = 1.05;
/// 중심선에서 차가 갈 수 있는 가장 먼 거리(m). 반폭 3.4 − 여유 1.05 = **2.35 m**.
/// 이 밖으로 나가면 차체가 흰 선을 밟는다 — `keep_apart` 가 매 틱 되돌린다.
pub const CAR_LANE_LIMIT: f32 = CAR_HALF_WIDTH - CAR_EDGE_MARGIN;
/// 나란히 달리는 차선 간격 — 차체 폭 1.4 + 여유 0.5 = **1.9 m**.
pub const CAR_LANE_STEP: f32 = 1.9;
/// 서킷에 나란히 있는 차선 수(중심 −1.9 · 0 · +1.9).
pub const CAR_LANE_COUNT: usize = 3;
/// 출발 그리드 줄 간격 — 앞차 바로 뒤에 붙지 않게 차체 길이 + 0.6 m.
pub const CAR_GRID_GAP: f32 = CAR_BODY_LEN + 0.6;
/// 차선을 바꾸는 속도(m/s) — 1.9 m 를 1.6초에 옆으로 비켜 간다(0.5초 스냅숏에서도 부드럽다).
pub const CAR_LANE_RATE: f32 = 1.2; 
/// `k`번째 차선의 중심선 기준 위치(m) — −1.9 · 0 · +1.9.
pub fn car_lane(k: usize) -> f32 {
    (k as f32 - (CAR_LANE_COUNT as f32 - 1.0) * 0.5) * CAR_LANE_STEP
}
/// 진행도·차선(미터) 위의 한 점 — `lane` 이 **미터**라는 것만 `car_track_point` 와 다르다.
pub fn car_track_at(progress: f32, offset_m: f32) -> (f32, f32) {
    let (x, z) = circuit_point(progress);
    let (dx, dz) = circuit_dir(progress);
    (x + dz * offset_m, z - dx * offset_m)
}
/// 좌표가 중심선에서 차선 방향으로 얼마나 떨어졌는가(m) — `car_track_at` 의 역.
pub fn car_track_offset(x: f32, z: f32, progress: f32) -> f32 {
    let (cx, cz) = circuit_point(progress);
    let (dx, dz) = circuit_dir(progress);
    (x - cx) * dz - (z - cz) * dx
}
/// 자동차 한 바퀴 길이(m) — 중심선 실제 길이(`car_lap_length()` 로 검산).
pub const CAR_LAP_LENGTH: f32 = 402.0;
/// 피트 레인 — 결승선 북쪽 스트레이트 앞.
pub const PIT_LANE: ((f32, f32), (f32, f32)) = ((-76.0, 45.2), (-21.0, 45.2));
pub const PIT_Z: f32 = 42.7;
/// 자동차 1:1 레이싱은 **15바퀴(12~18바퀴 중)** — 402m 서킷을 초속 6~10m 로 달려
/// 약 **10~15분**에 끝난다(v4.1.4).
///
/// v4.1.2~4.1.3 은 45바퀴(18km)를 5배속으로 3~6분에 끝냈는데, 차가 초속 40~125m 로
/// 휙휙 지나가 레이스처럼 보이지 않았다(사용자: "걸어가는 속력보다 한 서너 배 빨라야지").
/// 이제 실제 속도(1배속)로 12~18바퀴를 돈다 — 한 바퀴 402m ÷ 초속 7m ≈ 57초.
pub const CAR_LAPS: u8 = 15;
/// 그랑프리(자동차)가 도는 바퀴 수 범위 — **12~18바퀴**(약 10~15분).
pub const CAR_LAPS_MIN: u8 = 12;
pub const CAR_LAPS_MAX: u8 = 18;

// ---------------------------------------------------------------- 시상대(포디움)

/// 자동차 서킷 결승선 안쪽(인필드) 잔디 — 결승선 `(-56, 74)` 에서 12m 북쪽.
///
/// 결승선을 지난 로봇이 그 자리에서 시상대로 옮겨 타도록 트랙에서 가까운 잔디다.
/// 시상대는 **남쪽(+z, 결승선 쪽)을 바라본다** — `podium_yaw()`.
/// 3위 밖 참가자(뒷줄)는 포디움 북쪽에 서고, 남은 잔디는 트랙 노면(z 70.6)까지 8m 다.
pub const PODIUM_X: f32 = -56.0;
pub const PODIUM_Z: f32 = 62.0;
/// 1·2·3단의 좌우 위치(로컬 x) — 1단이 가운데, 2단이 왼쪽, 3단이 오른쪽.
pub const PODIUM_STEP_X: [f32; 3] = [0.0, -2.2, 2.2];
/// 1·2·3단의 윗면 높이(m) — 1등이 가장 높다.
pub const PODIUM_STEP_Y: [f32; 3] = [1.05, 0.70, 0.40];
/// 시상대 폭(단 하나의 가로·세로).
pub const PODIUM_STEP_W: f32 = 2.0;

/// 시상대가 바라보는 방향 — 남쪽(+z) 결승선 쪽.
pub fn podium_yaw() -> f32 {
    PI
}

/// `place`(0 = 우승, 1 = 준우승, 2 = 3위)가 올라설 자리 — (x, y, z, yaw).
///
/// 3위 밖은 시상대 뒤줄(`podium_row`)에 선다.
pub fn podium_step(place: usize) -> (f32, f32, f32, f32) {
    let k = place.min(2);
    (PODIUM_X + PODIUM_STEP_X[k], PODIUM_STEP_Y[k], PODIUM_Z, podium_yaw())
}

/// 시상대 **뒷줄** `k`번 자리 — 3위 밖 참가자가 우승자 뒤에서 박수 친다.
///
/// 앞(남쪽)에 세우면 카메라가 보는 포디움을 가리므로, 뒤(북쪽)에 좌우로 늘어세운다.
/// 자리는 (x, z, yaw) — 시상대와 같은 쪽(+z)을 바라본다.
pub fn podium_row(k: usize) -> (f32, f32, f32) {
    let side = k as f32 - 1.5;
    let row = (k / 4) as f32;
    (
        PODIUM_X + side * 1.35,
        PODIUM_Z - 2.6 - row * 1.15,
        podium_yaw(),
    )
}

/// 서킷 중심선 제어점 — 구불구불한 S자 헤어핀(닫힌 고리). 0번이 결승선 직선이다.
const CIRCUIT_CTRL: [(f32, f32); 23] = [
    (-56.0, 74.0),  // 0  남쪽 스트레이트
    (-26.0, 74.0),  // 1
    (4.0, 74.0),    // 2
    (34.0, 74.0),   // 3
    (56.0, 72.5),   // 4  남동 스위퍼
    (74.0, 66.0),   // 5
    (81.0, 56.0),   // 6  동쪽 스위퍼
    (72.0, 48.0),   // 7
    (56.0, 49.5),   // 8  북쪽 시케인 1
    (42.0, 55.5),   // 9
    (28.0, 47.5),   // 10 시케인 2
    (14.0, 55.0),   // 11
    (0.0, 47.5),    // 12 시케인 3
    (-14.0, 55.0),  // 13
    (-28.0, 48.0),  // 14
    (-40.0, 46.5),  // 15 결승선
    (-56.0, 46.5),  // 16
    (-70.0, 48.0),  // 17
    (-86.0, 51.0),  // 18
    (-100.0, 57.0), // 19
    (-102.0, 67.0), // 20 서쪽 헤어핀
    (-92.0, 73.5),  // 21
    (-74.0, 74.0),  // 22
];

/// 서킷 표본 수(폐곡선 1바퀴).
const CIRCUIT_SAMPLES: usize = 1080;

struct Circuit {
    pts: Vec<(f32, f32)>,
    /// 누적 호 길이(정규화 0..1)
    s: Vec<f32>,
    len: f32,
    /// 표본별 곡률(1/m)
    curv: Vec<f32>,
}

fn catmull(p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), p3: (f32, f32), t: f32) -> (f32, f32) {
    let t2 = t * t;
    let t3 = t2 * t;
    let f = |a: f32, b: f32, c: f32, d: f32| {
        0.5 * ((2.0 * b) + (-a + c) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2
            + (-a + 3.0 * b - 3.0 * c + d) * t3)
    };
    (f(p0.0, p1.0, p2.0, p3.0), f(p0.1, p1.1, p2.1, p3.1))
}

fn circuit() -> &'static Circuit {
    static C: OnceLock<Circuit> = OnceLock::new();
    C.get_or_init(|| {
        let n = CIRCUIT_CTRL.len();
        let seg = CIRCUIT_SAMPLES / n;
        let mut pts = Vec::with_capacity(CIRCUIT_SAMPLES + 2);
        for i in 0..n {
            let p0 = CIRCUIT_CTRL[(i + n - 1) % n];
            let p1 = CIRCUIT_CTRL[i];
            let p2 = CIRCUIT_CTRL[(i + 1) % n];
            let p3 = CIRCUIT_CTRL[(i + 2) % n];
            for k in 0..seg {
                pts.push(catmull(p0, p1, p2, p3, k as f32 / seg as f32));
            }
        }
        // 폐곡선 — 마지막 점을 첫 점과 잇는다.
        let mut acc = vec![0.0f32; pts.len()];
        let mut total = 0.0f32;
        for i in 1..pts.len() {
            total += ((pts[i].0 - pts[i - 1].0).powi(2) + (pts[i].1 - pts[i - 1].1).powi(2)).sqrt();
            acc[i] = total;
        }
        total += ((pts[0].0 - pts[pts.len() - 1].0).powi(2) + (pts[0].1 - pts[pts.len() - 1].1).powi(2)).sqrt();
        let s: Vec<f32> = acc.iter().map(|v| v / total).collect();
        // 곡률 — 이웃 점들의 방향 변화 / 호 길이.
        let mut curv = vec![0.0f32; pts.len()];
        for i in 0..pts.len() {
            let a = pts[(i + pts.len() - 5) % pts.len()];
            let b = pts[i];
            let c = pts[(i + 5) % pts.len()];
            let ax = b.0 - a.0;
            let az = b.1 - a.1;
            let bx = c.0 - b.0;
            let bz = c.1 - b.1;
            let la = (ax * ax + az * az).sqrt().max(1e-4);
            let lb = (bx * bx + bz * bz).sqrt().max(1e-4);
            let cross = (ax * bz - az * bx).abs() / (la * lb);
            let angle = cross.clamp(0.0, 1.0).asin();
            curv[i] = angle / ((la + lb) * 0.5).max(1e-3);
        }
        // 곡률을 살짝 부드럽게 — 표본 사이 톱니를 없앤다.
        let raw = curv.clone();
        for i in 0..curv.len() {
            let mut sum = 0.0;
            for d in -4i32..=4 {
                sum += raw[(i as i32 + d).rem_euclid(curv.len() as i32) as usize];
            }
            curv[i] = sum / 9.0;
        }
        Circuit { pts, s, len: total, curv }
    })
}

/// 자동차 서킷 한 바퀴 길이(m).
pub fn car_lap_length() -> f32 {
    circuit().len
}

/// 진행도(0..1) → 서킷 중심선 좌표.
pub fn circuit_point(p: f32) -> (f32, f32) {
    let c = circuit();
    let p = p.rem_euclid(1.0);
    // 마지막 표본 → 첫 점으로 닫는 구간은 s[] 에 없어서, 예전에는 여기서 f 가 폭발해
    // 차가 트랙 밖 200m 로 튀었다(v3.2 에서 잡음). 닫는 호 길이로 따로 잇는다.
    let last = c.s.len() - 1;
    if p >= c.s[last] {
        let tail = (1.0 - c.s[last]).max(1e-6);
        let f = ((p - c.s[last]) / tail).clamp(0.0, 1.0);
        let a = c.pts[last];
        let b = c.pts[0];
        return (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f);
    }
    let (mut lo, mut hi) = (0usize, c.s.len());
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if c.s[mid] <= p {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let span = (c.s[hi.min(c.s.len() - 1)] - c.s[lo]).max(1e-6);
    let f = ((p - c.s[lo]) / span).clamp(0.0, 1.0);
    let a = c.pts[lo];
    let b = c.pts[hi % c.pts.len()];
    (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f)
}

/// 진행도에서의 곡률(1/m) — 코너가 급할수록 크다.
pub fn circuit_curvature(p: f32) -> f32 {
    let c = circuit();
    let i = ((p.rem_euclid(1.0) * c.pts.len() as f32) as usize).min(c.pts.len() - 1);
    c.curv[i]
}

/// 진행도에서 차가 달리는 방향(단위 벡터).
pub fn circuit_dir(p: f32) -> (f32, f32) {
    let a = circuit_point(p - 0.002);
    let b = circuit_point(p + 0.002);
    let dx = b.0 - a.0;
    let dz = b.1 - a.1;
    let d = (dx * dx + dz * dz).sqrt().max(1e-5);
    (dx / d, dz / d)
}

/// 자동차 서킷 진행도 → 좌표(차선 반영). `lane` 은 -1(안쪽)·+1(바깥쪽).
pub fn car_track_point(progress: f32, lane: f32) -> (f32, f32) {
    let (x, z) = circuit_point(progress);
    let (dx, dz) = circuit_dir(progress);
    (x + dz * CAR_LANE * lane, z - dx * CAR_LANE * lane)
}

/// 자동차 서킷 진행도 → 달리는 방향 yaw.
pub fn car_yaw(progress: f32) -> f32 {
    let (dx, dz) = circuit_dir(progress);
    dz.atan2(dx) + PI / 2.0
}

/// 결승선 앞 출발 자리(차선별) — 차체가 겹치지 않게 좌우로 반 차선씩 비켜 선다.
pub fn car_start_point(slot: usize) -> (f32, f32) {
    let lane = if slot == 0 {
        CAR_LANE_STEP * 0.5
    } else {
        -CAR_LANE_STEP * 0.5
    };
    car_track_at(0.996, lane)
}

/// 자동차 서킷 결승선.
pub fn car_finish_point() -> (f32, f32) {
    circuit_point(0.0)
}

/// 자동차 서킷 심판 자리 — 결승선 바깥(동쪽, 마을 쪽).
pub fn car_referee_post() -> (f32, f32) {
    let (x, z) = car_finish_point();
    let (dx, dz) = circuit_dir(0.0);
    (x - dz * (CAR_HALF_WIDTH + 1.8), z + dx * (CAR_HALF_WIDTH + 1.8))
}

/// 자동차 서킷 관중석.
pub fn car_stand_point(k: usize) -> (f32, f32) {
    let (x, z) = car_finish_point();
    let (dx, dz) = circuit_dir(0.0);
    let row = (k / 2) as f32;
    (x - dz * (CAR_HALF_WIDTH + 2.4 + 0.9 * row) + dx * (k as f32 % 2.0 - 0.5) * 2.4,
     z + dx * (CAR_HALF_WIDTH + 2.4 + 0.9 * row) + dz * (k as f32 % 2.0 - 0.5) * 2.4)
}

// ---------------------------------------------------------------- 차고 · 수리소(두 트랙 사이)

/// 차고(개러지 · 자동차 판매) 중심 — 타원 트랙과 자동차 서킷 사이, 마을 쪽 입구.
pub const GARAGE_CX: f32 = -47.6;
pub const GARAGE_CZ: f32 = 9.8;
pub const GARAGE_HALF_W: f32 = 3.4;
pub const GARAGE_HALF_D: f32 = 2.6;
/// 차고 정면(출입구)은 서쪽 — 자동차 서킷을 본다.
pub const GARAGE_FACING: f32 = PI / 2.0;
/// 차고 앞 주차 자리 수.
pub const GARAGE_BAYS: usize = 6;

/// 차고 앞 주차 자리 k 의 좌표와 차가 바라보는 yaw(서쪽).
pub fn garage_bay(k: usize) -> (f32, f32, f32) {
    let z = GARAGE_CZ - 2.6 + (k.min(GARAGE_BAYS - 1)) as f32 * 1.05;
    (GARAGE_CX - GARAGE_HALF_D - 1.4, z, -PI / 2.0)
}

/// 차고 안(주차 공간) 좌표인가.
pub fn garage_inside(x: f32, z: f32) -> bool {
    (x - GARAGE_CX).abs() < GARAGE_HALF_W && (z - GARAGE_CZ).abs() < GARAGE_HALF_D
}

/// 차고 문 앞(서쪽).
pub fn garage_door() -> (f32, f32) {
    (GARAGE_CX - GARAGE_HALF_D - 0.4, GARAGE_CZ)
}

/// 손님(로봇)이 서는 자리 — 차고 문 앞.
pub fn garage_stand() -> (f32, f32) {
    (GARAGE_CX - GARAGE_HALF_D - 1.3, GARAGE_CZ + 2.4)
}

/// 차고 앞 줄서는 자리 수 — v4.1.0 에 30마리가 몰려도 한 자리에 겹치지 않게.
pub const GARAGE_QUEUE: usize = 3;

/// 차고 앞 줄 k번 자리(문 앞에서 남쪽으로 한 걸음씩).
pub fn garage_stand_k(k: usize) -> (f32, f32) {
    let (x, z) = garage_stand();
    (x, z + k.min(GARAGE_QUEUE - 1) as f32 * 0.9)
}

/// 수리소(로봇 수리 · 부품 · 차량 튜닝) 중심 — 차고 남쪽.
pub const SHOP_CX: f32 = -47.6;
pub const SHOP_CZ: f32 = -9.4;
pub const SHOP_W: f32 = 3.6;
pub const SHOP_D: f32 = 3.0;
pub const TUNE_FACING: f32 = PI / 2.0;

/// 수리소 문 앞(서쪽).
pub fn shop_door() -> (f32, f32) {
    (SHOP_CX - SHOP_D - 0.4, SHOP_CZ)
}

/// 손님(로봇)이 서는 자리 — 수리소 문 앞.
pub fn shop_stand() -> (f32, f32) {
    (SHOP_CX - SHOP_D - 1.3, SHOP_CZ + 2.2)
}

/// 수리소 앞 줄서는 자리 수.
pub const TUNE_QUEUE: usize = 3;

/// 수리소 앞 줄 k번 자리 — 문 앞에서 남쪽으로 한 걸음씩.
pub fn shop_stand_k(k: usize) -> (f32, f32) {
    let (x, z) = shop_stand();
    (x, z + k.min(TUNE_QUEUE - 1) as f32 * 0.9)
}

/// 수리소 안(리프트 위) 좌표인가.
pub fn shop_inside(x: f32, z: f32) -> bool {
    (x - SHOP_CX).abs() < SHOP_W && (z - SHOP_CZ).abs() < SHOP_D
}

// ---------------------------------------------------------------- 놀이공원(북쪽, 3배)

/// 놀이공원 입구(아치) — 마을 북쪽 길 끝. 타원 남쪽 120° 지점.
pub const AMUSE_GATE_X: f32 = 2.0;
pub const AMUSE_GATE_Z: f32 = -34.5;
/// 놀이공원 땅의 중심과 반축 — **v4.2.0 에서 4배(가로 2배 · 세로 2배)** 로 넓혔다.
/// 남쪽 끝은 마을 북쪽 둘레길 바로 위(−34)에 그대로 두고, 늘어난 만큼 북·동·서로 넓혔다.
/// (예전 40 × 22.5 → 지금 80 × 45 = 면적 정확히 4배.)
pub const AMUSE_CX: f32 = 8.0;
pub const AMUSE_CZ: f32 = -79.0;
pub const AMUSE_A: f32 = 80.0;
pub const AMUSE_B: f32 = 45.0;
/// 호환 — 가장 큰 반축.
pub const AMUSE_R: f32 = AMUSE_A;
/// 매표소 위치(정문 안쪽).
pub const AMUSE_TICKET: (f32, f32) = (12.0, -40.0);
/// 중앙 분수 광장.
pub const AMUSE_PLAZA: (f32, f32) = (8.0, -58.0);
pub const AMUSE_PLAZA_R: f32 = 11.0;
/// 관람차 중심·바퀴 반지름·축 높이.
pub const FERRIS_CX: f32 = 58.0;
pub const FERRIS_CZ: f32 = -92.0;
pub const FERRIS_R: f32 = 8.0;
pub const FERRIS_HUB: f32 = 9.6;
pub const FERRIS_CABINS: usize = 12;
/// 회전목마 중심·반지름.
pub const CAROUSEL_CX: f32 = 46.0;
pub const CAROUSEL_CZ: f32 = -50.0;
pub const CAROUSEL_R: f32 = 5.6;
/// 롤러코스터 역(출발점) — 공원 서남쪽, 범퍼카 경기장 바로 서쪽.
pub const COASTER_STATION: (f32, f32) = (-40.0, -60.0);
/// 바이킹 · 자이로드롭 · 범퍼카 · 장미정원 · 유아 물놀이.
pub const VIKING: (f32, f32) = (22.0, -108.0);
pub const VIKING_AXLE: f32 = 11.8;
pub const DROP_TOWER: (f32, f32) = (44.0, -108.0);
pub const DROP_HEIGHT: f32 = 24.0;
/// 범퍼카 경기장 — 넓은 사각형(가로 23 × 세로 17). 입구는 동쪽(광장 쪽).
pub const BUMPER: (f32, f32) = (-16.0, -56.0);
pub const BUMPER_HALF_W: f32 = 11.5;
pub const BUMPER_HALF_D: f32 = 8.5;
pub const ROSE_GARDEN: (f32, f32) = (62.0, -58.0);
pub const ROSE_R: f32 = 6.4;
pub const SPLASH_PAD: (f32, f32) = (26.0, -42.0);
pub const SPLASH_R: f32 = 4.5;

// ---------------------------------------------------------------- 강 · 항구 · 유람선(서쪽)
//
// v4.2.0 — 사용자가 사진에 표시한 **왼쪽 강변과 공원 사이 공터**에 항구를, 강물 위에 유람선을
// 두었다. 강은 예전에 원경(`core.js` 의 distantForest)에서 마을 북쪽 100m 를 동서로 흘렀는데
// 공원이 4배로 넓혀지며 그 자리를 차지해, **마을 대지 서쪽 가장자리를 따라 남북으로** 흐르게 옮겼다.

/// 강 반폭 — 중심선에서 물가까지 17m(폭 34m).
pub const RIVER_HALF_W: f32 = 17.0;
/// 강 중심선(북 → 남). 화면(`core.js` · `harbor.js`)이 같은 점을 쓴다.
pub const RIVER_PTS: [(f32, f32); 12] = [
    (-118.0, -260.0),
    (-126.0, -212.0),
    (-132.0, -170.0),
    (-135.0, -128.0),
    (-135.0, -92.0),
    (-134.0, -56.0),
    (-136.0, -18.0),
    (-142.0, 20.0),
    (-154.0, 60.0),
    (-172.0, 106.0),
    (-198.0, 156.0),
    (-238.0, 220.0),
];
/// 항구 대합실·매표소 — 대지 서쪽 기슬, 공원 서쪽 펜스 바깥 공터.
pub const HARBOR: (f32, f32) = (-105.0, -76.0);
pub const HARBOR_HALF_W: f32 = 3.4;
pub const HARBOR_HALF_D: f32 = 2.6;
/// 나무 부두 데크 — (x0, x1, z0, z1). 강 기슬을 따라 남북으로 길게 놓는다.
pub const HARBOR_QUAY: (f32, f32, f32, f32) = (-118.0, -113.0, -82.0, -56.0);
/// 로봇이 서서 배를 기다리는 자리(부두 어귀 · 땅 위).
pub const HARBOR_STAND: (f32, f32) = (-107.4, -69.0);
/// 유람선이 대는 자리(부두 서쪽 물가)와 배 크기.
pub const SHIP_DOCK: (f32, f32) = (-123.0, -69.0);
pub const SHIP_LEN: f32 = 16.0;
pub const SHIP_HALF_W: f32 = 2.6;
/// 유람선 운항표 — 정박 10초 · 북상 18초 · 먼 나루 정박 8초 · 남하 18초 · 돌아와 정박 6초.
pub const CRUISE_DOCK_S: f32 = 10.0;
pub const CRUISE_RUN_S: f32 = 18.0;
pub const CRUISE_FAR_S: f32 = 8.0;
pub const CRUISE_BACK_S: f32 = 18.0;
pub const CRUISE_END_S: f32 = 6.0;
pub const CRUISE_CYCLE: f32 = CRUISE_DOCK_S + CRUISE_RUN_S + CRUISE_FAR_S + CRUISE_BACK_S + CRUISE_END_S;


/// 롤러코스터 레일 제어점 — (x, z, 높이). 닫힌 고리(시안 12점).
///
/// v4.2.0 — 사용자 요청대로 **트랙 길이를 약 2배**(124m → 247m)로 늘렸다. 서쪽·북쪽을 크게
/// 돌며 오르내림 세 번(최고 21m), 내려막이 세 번으로 채웠다. 공원 안 다른 놀이기구·광장·
/// 범퍼카 경기장과는 모두 떨어져 있다(테스트가 막아 둔다).
pub const COASTER_CTRL: [(f32, f32, f32); 12] = [
    (-40.0, -60.0, 3.0),
    (-58.0, -64.0, 6.5),
    (-66.0, -84.0, 17.0),
    (-58.0, -102.0, 7.0),
    (-38.0, -112.0, 21.0),
    (-14.0, -116.0, 8.0),
    (6.0, -110.0, 18.0),
    (2.0, -94.0, 6.0),
    (-14.0, -88.0, 13.0),
    (-32.0, -84.0, 5.5),
    (-38.0, -70.0, 9.0),
    (-30.0, -60.0, 4.0),
];

/// 놀이공원 손님이 서는 자리 — 매표소 앞.
pub fn amuse_stand() -> (f32, f32) {
    (AMUSE_TICKET.0 - 1.6, AMUSE_TICKET.1 + 0.4)
}

/// 관람차 타는 자리.
pub fn ferris_stand() -> (f32, f32) {
    (FERRIS_CX - FERRIS_R - 1.2, FERRIS_CZ + 6.0)
}

/// 회전목마 타는 자리.
pub fn carousel_stand() -> (f32, f32) {
    (CAROUSEL_CX, CAROUSEL_CZ + CAROUSEL_R + 1.4)
}

/// 롤러코스터 타는 자리(역 앞).
pub fn coaster_stand() -> (f32, f32) {
    (COASTER_STATION.0, COASTER_STATION.1 + 5.0)
}

/// 롤러코스터 **내려오는 길** — 하차 플랫폼에서 경사로를 내려와 공원 보행로와 만나는 자리.
pub fn coaster_exit() -> (f32, f32) {
    (COASTER_STATION.0 + 6.0, COASTER_STATION.1 + 5.0)
}

/// 바이킹 타는 자리.
pub fn viking_stand() -> (f32, f32) {
    (VIKING.0 - 5.2, VIKING.1 + 3.4)
}

/// 자이로드롭 타는 자리.
pub fn drop_stand() -> (f32, f32) {
    (DROP_TOWER.0 - 3.0, DROP_TOWER.1 + 2.6)
}

/// 범퍼카 타는 자리 — 경기장 동쪽 출입구 앞.
pub fn bumper_stand() -> (f32, f32) {
    (BUMPER.0 + BUMPER_HALF_W + 3.0, BUMPER.1)
}

/// 항구에서 배를 기다리는 자리.
pub fn harbor_stand() -> (f32, f32) {
    HARBOR_STAND
}

/// 놀이공원 안인가(타원).
pub fn amuse_inside(x: f32, z: f32) -> bool {
    let dx = (x - AMUSE_CX) / AMUSE_A;
    let dz = (z - AMUSE_CZ) / AMUSE_B;
    dx * dx + dz * dz < 1.0
}

// ---------------------------------------------------------------- 놀이기구 좌표
//
// 기구의 움직임은 **여기 한 곳**에만 둔다 — 화면(`scene`)이 기구를 그리고, 생활 틱
// (`world`)이 로봇을 같은 자리에 태운다. 두 곳이 같은 식을 쓰므로 로봇이 칸 밖으로
// 떨어지지 않는다.

/// 롤러코스터 레일 위 좌표(진행도 0..1) — 닫힌 Catmull-Rom.
pub fn coaster_point(p: f32) -> [f32; 3] {
    let n = COASTER_CTRL.len();
    let p = p.rem_euclid(1.0);
    let f = p * n as f32;
    let i = f.floor() as usize % n;
    let t = f - f.floor();
    let g = |k: usize| {
        let (x, z, h) = COASTER_CTRL[k % n];
        [x, h, z]
    };
    let (p0, p1, p2, p3) = (g(i + n - 1), g(i), g(i + 1), g(i + 2));
    let t2 = t * t;
    let t3 = t2 * t;
    let at = |a: f32, b: f32, c: f32, d: f32| {
        0.5 * ((2.0 * b) + (-a + c) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2 + (-a + 3.0 * b - 3.0 * c + d) * t3)
    };
    [
        at(p0[0], p1[0], p2[0], p3[0]),
        at(p0[1], p1[1], p2[1], p3[1]),
        at(p0[2], p1[2], p2[2], p3[2]),
    ]
}

/// 롤러코스터 열차 칸 위치(초당 0.055바퀴 — 천천히 한 바퀴).
pub fn coaster_train_pos(clock: f32, car: usize) -> (f32, f32, f32) {
    let p = (clock * 0.055 - car as f32 * 0.012).rem_euclid(1.0);
    let a = coaster_point(p);
    (a[0], a[1], a[2])
}

/// 열차 칸이 향하는 yaw — 레일이 흐르는 쪽.
pub fn coaster_train_yaw(clock: f32, car: usize) -> f32 {
    let (x, _y, z) = coaster_train_pos(clock, car);
    let (nx, _ny, nz) = coaster_train_pos(clock - 0.01, car);
    (nz - z).atan2(nx - x) + PI / 2.0
}

/// 관람차 캐빈 위치와 바깥을 보는 yaw.
pub fn ferris_cabin(clock: f32, k: usize) -> ([f32; 3], f32) {
    let a = clock * 0.16 + k as f32 / FERRIS_CABINS as f32 * TAU;
    let x = FERRIS_CX;
    let y = FERRIS_HUB + a.sin() * FERRIS_R;
    let z = FERRIS_CZ + a.cos() * FERRIS_R;
    // 캐빈에서 바깥(바퀴 중심 반대쪽)을 본다.
    let yaw = (x - FERRIS_CX).atan2(-(z - FERRIS_CZ));
    ([x, y, z], yaw)
}

/// 회전목마 목마 위치와 도는 방향 yaw.
pub fn carousel_horse(clock: f32, k: usize) -> ([f32; 3], f32) {
    let a = clock * 0.5 + k as f32 / 6.0 * TAU;
    let x = CAROUSEL_CX + a.cos() * 3.4;
    let z = CAROUSEL_CZ + a.sin() * 3.4;
    let y = 0.9 + (clock * 2.4 + k as f32).sin().abs() * 0.35;
    // 원을 따라 도는 방향(−sin a, cos a).
    let yaw = (-a.sin()).atan2(-a.cos());
    ([x, y, z], yaw)
}

/// 범퍼카 8대 — 경기장 안을 벽에 부딪혀 튕기며 달린다.
///
/// 화면(`pet3d.js`)이 **차끼리 탄성 충돌·스파크**까지 실제로 굴리는 진짜 물리를 그리는 동안,
/// 엔진은 기구 위치를 청구할 수 있어야 해서(로봇 좌표·카메라) 같은 자리의 **접힌 직선 운동**
/// (네 벽에서 정확히 반사되는 삼각파)을 쓴다. 결과가 같지는 않지만 두 곳 모두 "넓은 사각형
/// 경기장을 가로질러 튕겨 다니는" 모습이라 로봇이 벽 밖으로 나가는 일은 없다.
pub const BUMPER_CARS: usize = 8;

/// 0..h 로 접은 삼각파 — s 가 늘면 h 와 −h 사이를 왕복한다.
fn fold_line(s: f32, h: f32) -> f32 {
    let u = (s + h).rem_euclid(4.0 * h);
    if u <= 2.0 * h {
        u - h
    } else {
        3.0 * h - u
    }
}

/// 범퍼카 k번의 위치와 진행 방향.
pub fn bumper_car_pose(clock: f32, k: usize) -> ([f32; 3], f32) {
    let hw = BUMPER_HALF_W - 1.5;
    let hd = BUMPER_HALF_D - 1.5;
    // 차마다 다른 속도·위상 — 몇 초 만에 무리에서 흩어진다.
    let v = [
        (2.0f32, 1.15f32), (2.4, -1.45), (1.6, 1.8), (2.7, 1.05),
        (1.8, -1.7), (2.2, 1.5), (1.35, -1.95), (2.5, 1.3),
    ];
    let (vx, vz) = v[k % BUMPER_CARS];
    let ph = k as f32 * 3.1;
    let at = |t: f32| {
        (
            BUMPER.0 + fold_line(ph + vx * t, hw),
            BUMPER.1 + fold_line(ph * 0.7 + vz * t, hd),
        )
    };
    let (x, z) = at(clock);
    let (x2, z2) = at(clock + 0.06);
    ([x, 0.0, z], (x2 - x).atan2(z2 - z).rem_euclid(TAU))
}

// ---------------------------------------------------------------- 유람선

/// 유람선 항로 — 정박지에서 북쪽 나루까지(강 중심선 안쪽).
pub fn cruise_route() -> [(f32, f32); 4] {
    [SHIP_DOCK, (-129.0, -98.0), (-133.0, -128.0), (-133.5, -150.0)]
}

/// 항로 위 진행도 `u`(0 정박지 → 1 먼 나루) 의 좌표. 구간마다 길이에 비례해 나눈다.
fn cruise_point_at(u: f32) -> (f32, f32) {
    let r = cruise_route();
    let mut seg = [0.0f32; 3];
    let mut total = 0.0f32;
    for i in 0..3 {
        let d = ((r[i + 1].0 - r[i].0).powi(2) + (r[i + 1].1 - r[i].1).powi(2)).sqrt();
        seg[i] = d;
        total += d;
    }
    let mut want = u.clamp(0.0, 1.0) * total;
    for i in 0..3 {
        if want <= seg[i] || i == 2 {
            let t = if seg[i] > 1e-3 { (want / seg[i]).clamp(0.0, 1.0) } else { 0.0 };
            return (
                r[i].0 + (r[i + 1].0 - r[i].0) * t,
                r[i].1 + (r[i + 1].1 - r[i].1) * t,
            );
        }
        want -= seg[i];
    }
    r[3]
}

/// 유람선 위치·방향(뱃머리는 배의 +z) — 정박 → 북상 → 먼 나루 정박 → 남하 → 정박.
pub fn cruise_pose(clock: f32) -> ([f32; 3], f32) {
    let t = clock.rem_euclid(CRUISE_CYCLE);
    let (u, north) = if t < CRUISE_DOCK_S {
        (0.0, true)
    } else if t < CRUISE_DOCK_S + CRUISE_RUN_S {
        (((t - CRUISE_DOCK_S) / CRUISE_RUN_S), true)
    } else if t < CRUISE_DOCK_S + CRUISE_RUN_S + CRUISE_FAR_S {
        (1.0, true)
    } else if t < CRUISE_DOCK_S + CRUISE_RUN_S + CRUISE_FAR_S + CRUISE_BACK_S {
        let k = (t - CRUISE_DOCK_S - CRUISE_RUN_S - CRUISE_FAR_S) / CRUISE_BACK_S;
        (1.0 - k, false)
    } else {
        (0.0, false)
    };
    // 출발·도착이 부드럽게 — 양 끝에서 속도가 0 인 곡선.
    let s = u * u * (3.0 - 2.0 * u);
    let (x, z) = cruise_point_at(s);
    let (nx, nz) = cruise_point_at((s + 0.02).min(1.0));
    let (px, pz) = cruise_point_at((s - 0.02).max(0.0));
    let mut dx = nx - px;
    let mut dz = nz - pz;
    if !north {
        dx = -dx;
        dz = -dz;
    }
    let yaw = if dx.abs() + dz.abs() < 1e-4 { PI } else { dx.atan2(dz) };
    ([x, 0.0, z], yaw)
}

/// 유람선 갑판 좌석 k — 배가 움직이면 로봇도 같이 간다.
pub fn cruise_seat(clock: f32, k: usize) -> ([f32; 3], f32) {
    let (p, yaw) = cruise_pose(clock);
    let (s, c) = yaw.sin_cos();
    let (lx, ly, lz) = match k % 4 {
        0 => (-1.35, 1.55, -0.6),
        1 => (1.35, 1.55, -0.6),
        2 => (-1.35, 1.55, -4.0),
        _ => (1.35, 1.55, -4.0),
    };
    ([p[0] + lx * c + lz * s, ly, p[2] - lx * s + lz * c], yaw)
}

/// 항로가 강물 안에 있는가 — (x, z) 에서 가장 가까운 강 중심선까지의 거리.
pub fn river_distance(x: f32, z: f32) -> f32 {
    let mut best = f32::MAX;
    for i in 0..RIVER_PTS.len() - 1 {
        let (ax, az) = RIVER_PTS[i];
        let (bx, bz) = RIVER_PTS[i + 1];
        let (dx, dz) = (bx - ax, bz - az);
        let l2 = dx * dx + dz * dz;
        let t = if l2 > 1e-6 {
            (((x - ax) * dx + (z - az) * dz) / l2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let (px, pz) = (ax + dx * t, az + dz * t);
        best = best.min(((x - px).powi(2) + (z - pz).powi(2)).sqrt());
    }
    best
}

// ---------------------------------------------------------------- 좌표 도우미

/// 방위각·반지름 → 좌표(마을 가운데 기준 — 원). 분수 광장 안쪽처럼 등방인 자리에 쓴다.
pub fn polar(angle: f32, radius: f32) -> (f32, f32) {
    let (s, c) = angle.sin_cos();
    (VILLAGE_CX + s * radius, VILLAGE_CZ + c * radius)
}

/// 방위각·배율 → 좌표(마을 **타원**). `k` 1.0 이 집 고리, 0.56 산책로, 0.78 공원 잔디다.
pub fn ring(angle: f32, k: f32) -> (f32, f32) {
    let (s, c) = angle.sin_cos();
    (VILLAGE_CX + s * HOUSE_RX * k, VILLAGE_CZ + c * HOUSE_RZ * k)
}

/// 방위각에서 타원까지의 거리(m) — 속도·간격을 잴 때.
pub fn ring_dist(angle: f32) -> f32 {
    let (s, c) = angle.sin_cos();
    ((HOUSE_RX * s).powi(2) + (HOUSE_RZ * c).powi(2)).sqrt()
}

/// 좌표 (x, z) 에서 마을 가운데를 바라보는 yaw (걷는 방향 규약: atan2(dz,dx) + 90°).
pub fn yaw_to_center(x: f32, z: f32) -> f32 {
    (VILLAGE_CZ - z).atan2(VILLAGE_CX - x) + PI / 2.0
}

/// (x, z) 에서 (tx, tz) 를 바라보는 yaw.
pub fn yaw_to(x: f32, z: f32, tx: f32, tz: f32) -> f32 {
    (tz - z).atan2(tx - x) + PI / 2.0
}

// ---------------------------------------------------------------- 집

/// 집 i 의 방위각 — 마을 로봇 집은 `HOUSE_SLOTS` 앞 열 칸에 앉는다.
/// 집 `h`(0..HOUSE_COUNT-1)의 방위.
pub fn home_angle(h: usize) -> f32 {
    slot_angle(HOUSE_SLOTS[h.min(HOUSE_COUNT - 1)])
}

/// 집 `h` 의 중심.
pub fn house_center(h: usize) -> (f32, f32) {
    slot_center(HOUSE_SLOTS[h.min(HOUSE_COUNT - 1)])
}

/// 집 `h` 의 앞마당 자리 — 현관 한쪽으로 살짝 비켜 서서 문을 가리지 않는다.
pub fn house_stand(h: usize) -> (f32, f32) {
    slot_stand(HOUSE_SLOTS[h.min(HOUSE_COUNT - 1)])
}

/// 집 i 가 서 있는 방위(0..1)의 슬롯 번호.
pub fn home_slot(i: usize) -> usize {
    HOUSE_SLOTS[i.min(PET_SLOT_BASE - 1)]
}

/// 집 사이 빈 길목(집 고리를 건널 때 지나는 곳) — 이제 고리를 가로지르는 길은 없고
/// 집 앞 산책로(`HOUSE_STAND_RADIUS`)를 따라 돈다. 호환을 위해 슬롯 사이 중간 방위를 돌려준다.
pub fn house_gaps() -> [(f32, f32); 15] {
    let mut g = [(0.0, 0.0); 15];
    for (i, slot) in g.iter_mut().enumerate() {
        *slot = ring(slot_angle(i) + HOUSE_STEP * 0.5, 1.0);
    }
    g
}

// ---------------------------------------------------------------- 상가

/// 상점의 종류 — 무엇을 파는가.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShopKind {
    /// 트랙 장비(운동화·터보칩·부스터)
    Gear,
    /// 집 단계 올리기(2층집·정원집·저택)
    Build,
    /// 집 안 가구
    Furniture,
    /// 먹을거리 — 기운을 채운다
    Food,
    /// 카페 — 기분이 좋아진다
    Cafe,
    /// 배터리 충전소 — 서 있는 동안 기운이 빠르게 찬다
    Charge,
}

impl ShopKind {
    pub fn key(self) -> &'static str {
        match self {
            ShopKind::Gear => "gear",
            ShopKind::Build => "build",
            ShopKind::Furniture => "furniture",
            ShopKind::Food => "food",
            ShopKind::Cafe => "cafe",
            ShopKind::Charge => "charge",
        }
    }
}

/// 상가 거리의 한 칸.
#[derive(Clone, Copy, Debug)]
pub struct ShopSpot {
    pub id: usize,
    pub kind: ShopKind,
    pub name: &'static str,
    /// 간판 한 글자
    pub glyph: &'static str,
    pub color: [u8; 3],
    /// 건물 중심의 z (x 는 SHOP_X)
    pub z: f32,
}

/// 상가 거리 — 북(-z)에서 남(+z)으로 한 줄로 붙어 있다. 마지막 칸은 충전소.
pub const SHOPS: [ShopSpot; SHOP_COUNT] = [
    ShopSpot { id: 0, kind: ShopKind::Gear, name: "씽씽 장비", glyph: "장", color: [236, 146, 92], z: -2.5 * SHOP_STEP },
    ShopSpot { id: 1, kind: ShopKind::Build, name: "뚝딱 건축", glyph: "집", color: [184, 112, 96], z: -1.5 * SHOP_STEP },
    ShopSpot { id: 2, kind: ShopKind::Furniture, name: "포근 가구", glyph: "가", color: [176, 138, 98], z: -0.5 * SHOP_STEP },
    ShopSpot { id: 3, kind: ShopKind::Food, name: "냠냠 마트", glyph: "마", color: [120, 186, 120], z: 0.5 * SHOP_STEP },
    ShopSpot { id: 4, kind: ShopKind::Cafe, name: "달콤 카페", glyph: "카", color: [236, 150, 178], z: 1.5 * SHOP_STEP },
    ShopSpot { id: 5, kind: ShopKind::Charge, name: "번쩍 충전소", glyph: "⚡", color: [110, 170, 236], z: 2.5 * SHOP_STEP },
];

/// 이 종류를 파는 상점.
pub fn shop_of(kind: ShopKind) -> &'static ShopSpot {
    SHOPS.iter().find(|s| s.kind == kind).unwrap_or(&SHOPS[0])
}

pub fn shop_center(id: usize) -> (f32, f32) {
    (SHOP_X, SHOPS[id.min(SHOP_COUNT - 1)].z)
}

/// 손님이 서서 물건을 받는 자리(가게 정면 앞).
pub fn shop_counter(id: usize) -> (f32, f32) {
    (SHOP_COUNTER_X, SHOPS[id.min(SHOP_COUNT - 1)].z)
}

/// 상인 로봇 자리 — 상가 거리 한가운데 앞(가게 2·3 사이).
pub fn merchant_post() -> (f32, f32) {
    (SHOP_COUNTER_X - 1.3, 0.0)
}

/// 상가 뒤편 창고 — 배달 알바 자리.
pub fn shop_backyard() -> (f32, f32) {
    (SHOP_X + SHOP_HALF_D + 1.5, -1.0 * SHOP_STEP)
}

// ---------------------------------------------------------------- 놀이터

pub fn playground_center() -> (f32, f32) {
    ring(PLAYGROUND_ANGLE, PLAYGROUND_K)
}

/// 놀이터 로컬 좌표(기구 배치 기준) → 월드 좌표. 로컬 +z 가 마을 가운데 쪽.
pub fn playground_world(lx: f32, lz: f32) -> (f32, f32) {
    let (cx, cz) = playground_center();
    let a = PLAYGROUND_ANGLE + PI;
    let (s, c) = a.sin_cos();
    let (lx, lz) = (lx * PLAYGROUND_SCALE, lz * PLAYGROUND_SCALE);
    (cx + lx * c + lz * s, cz - lx * s + lz * c)
}

/// 놀이터 기구 — (로컬 x, 로컬 z, 충돌 반지름, 종류)
pub const PLAY_GEAR: [(f32, f32, f32, &str); 4] = [
    (-1.06, -0.5, 0.95, "slide"),
    (0.18, -1.42, 0.85, "seesaw"),
    (1.12, 0.62, 0.85, "merry"),
    (2.05, -1.85, 0.34, "jump"),
];

/// 놀이터에서 노는 자리(기구를 피한 로컬 좌표).
pub const PLAY_SPOTS: [(f32, f32); 5] = [(0.0, 1.55), (-1.45, 0.75), (1.4, -0.5), (0.05, -0.35), (1.2, 1.35)];

// ---------------------------------------------------------------- 구조물

/// 회전한 상자 — 집·상점 충돌용. `angle` 은 그 건물이 서 있는 방위(정면은 반대쪽, 즉 -방위 방향).
#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub cx: f32,
    pub cz: f32,
    pub angle: f32,
    /// 옆 방향 반폭
    pub half_w: f32,
    /// 정면 방향 반깊이
    pub half_d: f32,
}

/// 건물 외벽(문이 난 앞벽은 두 토막)을 만든다 — 화면과 충돌이 같은 목록을 쓴다.
/// `angle` 은 Rect 규약(정면은 `(-sin a, -cos a)`). 안쪽은 비워 두어 로봇이 문으로 들어간다.
fn shell_walls(cx: f32, cz: f32, half_w: f32, half_d: f32, door: f32, angle: f32, out: &mut Vec<Rect>) {
    let t = WALL_T;
    let (sa, ca) = angle.sin_cos();
    let (fx, fz) = (-sa, -ca); // 정면
    let (vx, vz) = (ca, -sa); // 정면의 오른쪽
    for s in [-1.0f32, 1.0] {
        out.push(Rect {
            cx: cx + s * (half_w + t * 0.5) * vx,
            cz: cz + s * (half_w + t * 0.5) * vz,
            angle,
            half_w: t * 0.5,
            half_d,
        });
    }
    out.push(Rect {
        cx: cx - fx * (half_d + t * 0.5),
        cz: cz - fz * (half_d + t * 0.5),
        angle,
        half_w: half_w + t,
        half_d: t * 0.5,
    });
    let seg = (half_w - door * 0.5).max(0.4);
    for s in [-1.0f32, 1.0] {
        out.push(Rect {
            cx: cx + fx * (half_d + t * 0.5) + s * (door * 0.5 + seg * 0.5) * vx,
            cz: cz + fz * (half_d + t * 0.5) + s * (door * 0.5 + seg * 0.5) * vz,
            angle,
            half_w: seg * 0.5,
            half_d: t * 0.5,
        });
    }
}

/// 마을 구조물 목록 — 화면과 충돌 판단이 같은 목록을 쓴다.
pub struct Scenery {
    /// (x, z, 크기) 나무
    pub trees: Vec<(f32, f32, f32)>,
    /// (x, z) 가로등
    pub lamps: Vec<(f32, f32)>,
    /// (x, z, yaw) 벤치
    pub benches: Vec<(f32, f32, f32)>,
    /// 원 충돌체 (x, z, r)
    pub circles: Vec<(f32, f32, f32)>,
    /// 상자 충돌체(집 10 + 상점 6 + 공장·은행·단지·차고·수리소)
    pub rects: Vec<Rect>,
}

/// 공원 나무 — 숲(cluster)·연못가·정자 곁. (x, z, 크기, 종류는 화면만 안다)
const PARK_TREES: [(f32, f32, f32); 26] = [
    (-0.8, 9.9, 0.63),
    (13.9, 15.4, 0.6),
    (9.7, 13.5, 0.67),
    (17.1, 12.4, 0.74),
    (39.8, -5.3, 0.56),
    (39.5, -9.1, 0.63),
    (44.7, -4.7, 0.7),
    (32.4, -10.1, 0.6),
    (36.2, -12.4, 0.67),
    (40.4, 11.9, 0.63),
    (33.2, 13.9, 0.7),
    (30.0, 13.1, 0.6),
    (31.0, 16.8, 0.67),
    (28.2, -10.5, 0.6),
    (23.6, -11.3, 0.67),
    (30.3, -14.1, 0.74),
    (0.4, -1.4, 0.56),
    (-1.2, -5.0, 0.63),
    (5.3, -2.0, 0.7),
    (9.3, -9.6, 0.6),
    (12.6, -6.5, 0.74),
    (39.9, -3.0, 0.6),
    (29.0, -5.9, 0.6),
    (31.8, 11.0, 0.6),
    (37.5, 5.7, 0.6),
    (22.0, -6.0, 0.6),
];

/// 집 뒤·집 사이 나무 — 지붕 너머로 초록이 보이게(집 벽에서 2.9m 밖).
const BACK_TREES: [(f32, f32, f32); 22] = [
    (28.5, 24.9, 0.68),
    (32.8, 24.4, 0.68),
    (44.9, 21.4, 0.68),
    (48.4, 19.9, 0.68),
    (57.3, 14.4, 0.68),
    (59.5, 12.3, 0.68),
    (62.7, -4.6, 0.68),
    (61.4, -6.9, 0.68),
    (54.8, -13.3, 0.68),
    (51.9, -15.2, 0.68),
    (24.3, -22.1, 0.68),
    (19.9, -22.1, 0.68),
    (-7.7, -15.3, 0.68),
    (-10.7, -13.4, 0.68),
    (-17.3, -7.0, 0.68),
    (-18.7, -4.7, 0.68),
    (-15.6, 12.2, 0.68),
    (-13.4, 14.3, 0.68),
    (-4.6, 19.8, 0.68),
    (-1.0, 21.3, 0.68),
    (11.0, 24.3, 0.68),
    (15.3, 24.9, 0.68),
];

/// 마을 바깥 큰 나무 띠.
const BELT_TREES: [(f32, f32, f32); 23] = [
    (31.5, 26.7, 0.7),
    (40.7, 25.0, 0.8),
    (49.0, 22.3, 0.7),
    (56.1, 18.7, 0.8),
    (61.7, 14.4, 0.7),
    (65.6, 9.5, 0.8),
    (67.6, -1.2, 0.8),
    (65.6, -6.5, 0.7),
    (61.7, -11.4, 0.8),
    (56.1, -15.7, 0.7),
    (49.0, -19.3, 0.8),
    (22.0, -24.2, 0.7),
    (-5.0, -19.3, 0.8),
    (-12.1, -15.7, 0.7),
    (-17.7, -11.4, 0.8),
    (-21.6, -6.5, 0.7),
    (-23.6, -1.2, 0.8),
    (-21.6, 9.5, 0.8),
    (-17.7, 14.4, 0.7),
    (-12.1, 18.7, 0.8),
    (-5.0, 22.3, 0.7),
    (3.3, 25.0, 0.8),
    (12.5, 26.7, 0.7),
];

/// 집 사이 정원 나무(집 사이 빈 틈의 가운데 한 그루).
const GAP_TREES: [(f32, f32, f32); 11] = [
    (30.5, 24.0, 0.62),
    (46.1, 20.1, 0.62),
    (57.5, 13.0, 0.62),
    (61.0, -5.6, 0.62),
    (52.4, -13.9, 0.62),
    (22.0, -21.5, 0.62),
    (-8.4, -13.9, 0.62),
    (-17.0, -5.6, 0.62),
    (-13.5, 13.0, 0.62),
    (-2.1, 20.1, 0.62),
    (13.5, 24.0, 0.62),
];

/// 공원 가로등 — 집 앞 순환 오솔길 바깥과 4방향 오솔길 중간.
const PARK_LAMPS: [(f32, f32); 13] = [
    (29.3, 20.7),
    (42.5, 17.3),
    (52.2, 11.3),
    (55.2, -4.6),
    (47.9, -11.6),
    (22.0, -18.1),
    (-3.9, -11.6),
    (-11.2, -4.6),
    (-8.2, 11.3),
    (1.5, 17.3),
    (14.7, 20.7),
    (41.3, -0.4),
    (3.1, 5.7),
];

/// 공원 벤치 — 집 앞 정원과 연못·정자·꽃밭 앞. (x, z, 바라보는 방위)
const PARK_BENCHES: [(f32, f32, f32); 11] = [
    (48.8, 10.2, 4.189),
    (51.5, -3.9, 5.027),
    (45.0, -10.1, 5.445),
    (-1.6, -7.4, 7.121),
    (-7.5, -3.9, 7.540),
    (-4.8, 10.2, 8.378),
    (15.5, 9.0, -2.200),
    (35.6, -2.9, 0.600),
    (31.0, -7.3, 2.600),
    (31.2, 8.6, 1.400),
    (36.9, 6.3, -1.900),
];

/// 마을 구조물(한 번만 계산).
pub fn scenery() -> &'static Scenery {
    static S: OnceLock<Scenery> = OnceLock::new();
    S.get_or_init(|| {
        let mut trees: Vec<(f32, f32, f32)> = Vec::new();
        // v3.5 — 공원 안 나무는 **숲(cluster)** 으로 모아 심는다. 바퀴살 길이 사라져
        //  잔디가 넓게 트였으니, 나무는 연못가·정자 곁·꽃밭 곁에 덩어리로 두고 가운데는 비운다.
        for &(x, z, s) in PARK_TREES.iter() {
            trees.push((x, z, s));
        }
        // 집 뒤·집 사이 나무 — 지붕 너머로 초록이 보이게.
        for &(x, z, s) in BACK_TREES.iter() {
            trees.push((x, z, s));
        }
        // 집 사이 빈 틈의 작은 정원 나무.
        for &(x, z, s) in GAP_TREES.iter() {
            trees.push((x, z, s));
        }
        // 마을 바깥 큰 나무 띠 — 원경이 성기지 않게.
        for &(x, z, s) in BELT_TREES.iter() {
            trees.push((x, z, s));
        }
        // 타원 트랙 안쪽 잔디 숲
        for (dx, dz, s) in [(-3.0, -9.0, 0.8), (3.2, -4.0, 0.72), (-2.6, 2.5, 0.78), (2.4, 9.5, 0.74), (-1.0, 12.5, 0.7), (1.0, -13.0, 0.7)] {
            trees.push((TRACK_CX + dx, TRACK_CZ + dz, s));
        }
        // 자동차 서킷 안쪽 잔디 숲
        for (x, z, s) in [(-78.0, 0.0, 0.9), (-74.0, 12.0, 0.8), (-73.0, -12.0, 0.82), (-82.0, 0.5, 0.8)] {
            trees.push((x, z, s));
        }
        // 대지 가장자리 숲 — 위·아래 줄
        let mut x = GROUND_X0 + 5.0;
        let mut j = 0;
        while x < GROUND_X1 - 4.0 {
            for zsign in [-1.0f32, 1.0] {
                let z = zsign * (GROUND_Z - 2.2 - 0.6 * ((j * 7 % 3) as f32));
                let near_oval = (x - TRACK_CX).abs() < TRACK_AX + 2.5 && z.abs() < TRACK_AZ + TRACK_HALF_WIDTH + 1.2;
                let near_circuit = z > 30.0;
                let near_amuse = ((x - AMUSE_CX) / (AMUSE_A + 4.0)).powi(2) + ((z - AMUSE_CZ) / (AMUSE_B + 4.0)).powi(2) < 1.0;
                let near_solar = x > SOLAR_X0 - 3.0 && x < SOLAR_X1 + 3.0 && z > SOLAR_Z0 - 3.0 && z < SOLAR_Z1 + 3.0;
                if !near_oval && !near_circuit && !near_amuse && !near_solar {
                    trees.push((x, z, 0.72 + 0.1 * ((j % 3) as f32)));
                }
            }
            x += 4.3;
            j += 1;
        }
        for (x, z) in [(-19.4, -14.0), (-19.6, 15.4), (63.4, -13.2), (63.4, 13.6), (62.6, 6.0), (10.0, -22.6)] {
            trees.push((x, z, 0.64));
        }
        trees.push((66.6, 24.8, 0.58));
        // 놀이공원 둘레 나무 — 타원을 따라(정문 앞·놀이기구 자리는 비운다)
        let ride_clear: [(f32, f32, f32); 6] = [
            (FERRIS_CX, FERRIS_CZ, FERRIS_R + 4.0),
            (CAROUSEL_CX, CAROUSEL_CZ, CAROUSEL_R + 3.4),
            (VIKING.0, VIKING.1, 12.0),
            (DROP_TOWER.0, DROP_TOWER.1, 5.4),
            (AMUSE_PLAZA.0, AMUSE_PLAZA.1, AMUSE_PLAZA_R + 2.4),
            (ROSE_GARDEN.0, ROSE_GARDEN.1, ROSE_R + 2.0),
        ];
        for d in 0..44 {
            let a = d as f32 / 44.0 * TAU;
            let (px, pz) = (AMUSE_CX + a.cos() * (AMUSE_A + 2.6), AMUSE_CZ + a.sin() * (AMUSE_B + 2.6));
            if (px - AMUSE_GATE_X).abs() < 6.0 && pz > AMUSE_CZ {
                continue;
            }
            // 범프카 경기장·놀이기구 자리에는 나무를 심지 않는다.
            if (px - BUMPER.0).abs() < BUMPER_HALF_W + 2.0
                && (pz - BUMPER.1).abs() < BUMPER_HALF_D + 2.0
            {
                continue;
            }
            if ride_clear.iter().any(|c| ((px - c.0).powi(2) + (pz - c.1).powi(2)).sqrt() < c.2) {
                continue;
            }
            if !on_ground([px, 0.0, pz]) {
                continue;
            }
            trees.push((px, pz, 0.7));
        }
        // 마을 과수원 — 두 밭 15그루 (화면 `works.js` 와 같은 자리)
        //  · 북밭: 상가·광장 북쪽(놀이공원 주차장 아래)
        for r in 0..3 {
            for c in 0..3 {
                let x = 64.0 + c as f32 * 4.2 + if r % 2 == 0 { -0.3 } else { 0.3 };
                let z = -28.4 + r as f32 * 4.6;
                trees.push((x, z, 0.64));
            }
        }
        //  · 남밭: 은행 서쪽 자투리
        for c in 0..3 {
            let x = 55.4 + c as f32 * 4.4;
            let z = 22.6 + if c % 2 == 0 { -0.4 } else { 0.4 };
            trees.push((x, z, 0.62));
        }

        // 가로등 — 공원 길 + 타원 트랙 10 + 서킷 12 + 상가 4 + 기타
        let mut lamps = Vec::new();
        // v3.5 — 집 앞 순환 오솔길 바깥과 4방향 오솔길 중간(화면 town.js 와 같은 자리).
        for &(x, z) in PARK_LAMPS.iter() {
            lamps.push((x, z));
        }
        for j in 0..10 {
            let phi = j as f32 / 10.0 * TAU + 0.3;
            let (s, c) = phi.sin_cos();
            lamps.push((
                TRACK_CX + c * (TRACK_AX + TRACK_HALF_WIDTH + 0.7),
                TRACK_CZ + s * (TRACK_AZ + TRACK_HALF_WIDTH + 0.7),
            ));
        }
        for j in 0..12 {
            let p = j as f32 / 12.0;
            let (x, z) = circuit_point(p);
            let (dx, dz) = circuit_dir(p);
            lamps.push((x - dz * (CAR_HALF_WIDTH + 0.9), z + dx * (CAR_HALF_WIDTH + 0.9)));
        }
        for z in [-13.4f32, -6.4, 6.4, 13.4] {
            lamps.push((STREET_X0 + 1.1, z));
        }
        lamps.push((PLAZA_X0 + 2.0, PLAZA_Z1 - 1.2));
        lamps.push((PLAZA_X1 - 2.0, PLAZA_Z0 + 1.4));
        for d in 0..8 {
            let a = d as f32 / 8.0 * TAU + 0.2;
            let (lx, lz) = (AMUSE_CX + a.cos() * (AMUSE_A * 0.93), AMUSE_CZ + a.sin() * (AMUSE_B * 0.93));
            // 범프카 경기장·놀이기구 자리에는 가로등을 세우지 않는다.
            if (lx - BUMPER.0).abs() < BUMPER_HALF_W + 1.0 && (lz - BUMPER.1).abs() < BUMPER_HALF_D + 1.0 {
                continue;
            }
            if ride_clear.iter().any(|c| ((lx - c.0).powi(2) + (lz - c.1).powi(2)).sqrt() < c.2 * 0.6) {
                continue;
            }
            lamps.push((lx, lz));
        }
        lamps.push((AMUSE_GATE_X + 1.0, AMUSE_GATE_Z + 2.2));
        lamps.push((GARAGE_CX - 4.6, GARAGE_CZ + 3.4));
        lamps.push((SHOP_CX - 4.6, SHOP_CZ + 3.4));

        // 벤치 — 집 앞 정원 · 연못 · 정자 · 꽃밭 앞(화면 town.js 와 같은 자리)
        let mut benches = Vec::new();
        for &(x, z, yaw) in PARK_BENCHES.iter() {
            benches.push((x, z, yaw));
        }

        // 원 충돌체
        let mut circles = vec![(VILLAGE_CX, VILLAGE_CZ, FOUNTAIN_RADIUS)];
        for &(x, z, s) in &trees {
            circles.push((x, z, s.min(0.7)));
        }
        for &(x, z) in &lamps {
            circles.push((x, z, 0.18));
        }
        for &(x, z, _) in &benches {
            circles.push((x, z, 0.62));
        }
        for &(lx, lz, r, _) in &PLAY_GEAR {
            let (x, z) = playground_world(lx, lz);
            circles.push((x, z, r * if r > 0.5 { PLAYGROUND_SCALE * 0.9 } else { 1.0 }));
        }
        circles.push((FERRIS_CX, FERRIS_CZ, 1.1));
        circles.push((CAROUSEL_CX, CAROUSEL_CZ, CAROUSEL_R * 0.45));
        circles.push((AMUSE_TICKET.0, AMUSE_TICKET.1, 0.9));
        circles.push((VIKING.0, VIKING.1, 3.2));
        circles.push((DROP_TOWER.0, DROP_TOWER.1, 2.4));
        circles.push((ROSE_GARDEN.0, ROSE_GARDEN.1, ROSE_R * 0.7));
        circles.push((SPLASH_PAD.0, SPLASH_PAD.1, SPLASH_R));
        circles.push((AMUSE_PLAZA.0, AMUSE_PLAZA.1, 2.2));
        circles.push((SOLAR_SUB.0, SOLAR_SUB.1, 3.0));
        circles.push((MUSIC_HALL.0, MUSIC_HALL.1, 3.6));
        // 공원 소품 — 연못(긴 축으로 세 덩이) · 정자 · 덩굴 아치 · 조형물
        let (px, pz) = pond_center();
        let (psa, pca) = POND_ANGLE.sin_cos();
        let pond_bow = (POND_RX - POND_RZ).max(0.0);
        for t in [-0.72f32, 0.0, 0.72] {
            circles.push((px + psa * pond_bow * t, pz + pca * pond_bow * t, POND_RZ - 0.2));
        }
        let (vx, vz) = pavilion_center();
        circles.push((vx, vz, 1.5));
        circles.push((ARBOR.0, ARBOR.1, 0.5));
        circles.push((SCULPTURE.0, SCULPTURE.1, 0.7));

        // 상자 충돌체 — 집 15(마을 10 + 단지 5, 한 고리) + 상점 6 + 공장 외벽 + 은행 외벽 + 차고 + 수리소
        let mut rects = Vec::new();
        for slot in 0..HOUSE_COUNT {
            let (cx, cz) = slot_center(slot);
            rects.push(Rect { cx, cz, angle: slot_angle(slot), half_w: HOUSE_HALF_W, half_d: HOUSE_HALF_D });
        }
        for s in &SHOPS {
            rects.push(Rect { cx: SHOP_X, cz: s.z, angle: SHOP_FACING, half_w: SHOP_HALF_W, half_d: SHOP_HALF_D });
        }
        shell_walls(FACTORY_CX, FACTORY_CZ, FACTORY_HALF_W, FACTORY_HALF_D, FACTORY_DOOR, FACTORY_FACING, &mut rects);
        shell_walls(BANK_CX, BANK_CZ, BANK_HALF_W, BANK_HALF_D, BANK_DOOR, BANK_FACING, &mut rects);
        // 차고 — 옆벽과 뒤벽만. 앞(서쪽)은 활짝 열어 차가 드나든다.
        for s in [-1.0f32, 1.0] {
            rects.push(Rect {
                cx: GARAGE_CX,
                cz: GARAGE_CZ + s * (GARAGE_HALF_W + WALL_T * 0.5),
                angle: GARAGE_FACING,
                half_w: WALL_T * 0.5,
                half_d: GARAGE_HALF_D,
            });
        }
        rects.push(Rect {
            cx: GARAGE_CX + GARAGE_HALF_D + WALL_T * 0.5,
            cz: GARAGE_CZ,
            angle: GARAGE_FACING,
            half_w: GARAGE_HALF_W + WALL_T,
            half_d: WALL_T * 0.5,
        });
        // 수리소 — 문이 난 앞벽은 두 토막
        shell_walls(SHOP_CX, SHOP_CZ, SHOP_W, SHOP_D, 2.4, TUNE_FACING, &mut rects);
        // 범퍼카 경기장 — 네 벽. 동쪽 벽은 가운데를 비워 출입구로 만든다.
        for (dx, dz, hw, hd) in [
            (0.0, -BUMPER_HALF_D, BUMPER_HALF_W, WALL_T * 0.5),
            (0.0, BUMPER_HALF_D, BUMPER_HALF_W, WALL_T * 0.5),
            (-BUMPER_HALF_W, 0.0, WALL_T * 0.5, BUMPER_HALF_D),
            (BUMPER_HALF_W, -BUMPER_HALF_D * 0.62, WALL_T * 0.5, BUMPER_HALF_D * 0.38),
            (BUMPER_HALF_W, BUMPER_HALF_D * 0.62, WALL_T * 0.5, BUMPER_HALF_D * 0.38),
        ] {
            rects.push(Rect { cx: BUMPER.0 + dx, cz: BUMPER.1 + dz, angle: 0.0, half_w: hw, half_d: hd });
        }
        // 항구 대합실 — 문이 난 남쪽 벽은 두 트막
        // 항구 대합실 — 문이 난 앞벽(남쪽)은 두 토막
        shell_walls(HARBOR.0, HARBOR.1, HARBOR_HALF_W, HARBOR_HALF_D, 2.2, PI, &mut rects);
        // 태양광 패널 11열 — 줄마다 하나의 긴 상자(로봇은 줄 사이 길로 다닌다)
        for k in 0..SOLAR_ROWS {
            rects.push(Rect {
                cx: (SOLAR_X0 + SOLAR_X1) * 0.5,
                cz: solar_row_z(k),
                angle: 0.0,
                half_w: (SOLAR_X1 - SOLAR_X0) * 0.5 - 2.0,
                half_d: 1.1,
            });
        }

        Scenery { trees, lamps, benches, circles, rects }
    })
}

/// 로봇 몸 반지름.
pub const BODY_RADIUS: f32 = 0.36;

/// 점이 구조물과 겹치면 밖으로 밀어낸다(타원 트랙 안쪽 잔디도 가로지르지 않는다).
pub fn push_out(p: &mut [f32; 3]) {
    let s = scenery();
    for &(cx, cz, r) in &s.circles {
        let dx = p[0] - cx;
        let dz = p[2] - cz;
        let d = (dx * dx + dz * dz).sqrt();
        let min = r + BODY_RADIUS;
        if d < min {
            if d < 1e-4 {
                p[0] = cx + min;
            } else {
                p[0] = cx + dx / d * min;
                p[2] = cz + dz / d * min;
            }
        }
    }
    // 상점들이 줄지어 붙어 있어 한 번만 밀면 이웃 건물 안으로 들어갈 수 있다 — 몇 번 돌린다.
    for _ in 0..3 {
        for r in &s.rects {
            push_out_rect(p, r);
        }
    }
    // 트랙 인필드(가운데 잔디)는 막지 않는다 — 예전엔 경계로 되밀어 넣어
    //  그 앞에서 굳는 로봇이 있었다(v3.2). 경기 중 좌표는 경기 로직이 따로 잡는다.
    clamp_ground(p);
}

/// 회전한 상자 밖으로 — 덜 파고든 축으로 풀어낸다.
pub fn push_out_rect(p: &mut [f32; 3], r: &Rect) {
    let (sa, ca) = r.angle.sin_cos();
    let (ux, uz) = (-sa, -ca); // 건물 정면 방향
    let (vx, vz) = (ca, -sa); // 정면의 오른쪽
    let dx = p[0] - r.cx;
    let dz = p[2] - r.cz;
    let d = dx * ux + dz * uz;
    let l = dx * vx + dz * vz;
    let (hd, hl) = (r.half_d + 0.01, r.half_w + 0.01);
    if d.abs() < hd && l.abs() < hl {
        if hl - l.abs() < hd - d.abs() {
            let nl = if l >= 0.0 { hl } else { -hl };
            p[0] = r.cx + ux * d + vx * nl;
            p[2] = r.cz + uz * d + vz * nl;
        } else {
            let nd = if d >= 0.0 { hd } else { -hd };
            p[0] = r.cx + ux * nd + vx * l;
            p[2] = r.cz + uz * nd + vz * l;
        }
    }
}

/// 상자 안인가(밀어내기 여유 없이).
pub fn inside_rect(x: f32, z: f32, r: &Rect) -> bool {
    let (sa, ca) = r.angle.sin_cos();
    let dx = x - r.cx;
    let dz = z - r.cz;
    let d = dx * -sa + dz * -ca;
    let l = dx * ca + dz * -sa;
    d.abs() < r.half_d && l.abs() < r.half_w
}

/// 둥근 사각형 안 가장 가까운 점과 거리(안이면 0).
fn ground_nearest(x: f32, z: f32) -> ((f32, f32), f32) {
    let m = WALK_MARGIN;
    let (x0, x1) = (GROUND_X0 + m, GROUND_X1 - m);
    let hz = GROUND_Z - m;
    let rad = (GROUND_CORNER - m).max(0.5);
    let cx = (x0 + x1) / 2.0;
    let hx = (x1 - x0) / 2.0;
    let rx = x - cx;
    let ix = rx.clamp(-(hx - rad), hx - rad);
    let iz = z.clamp(-(hz - rad), hz - rad);
    let vx = rx - ix;
    let vz = z - iz;
    let vd = (vx * vx + vz * vz).sqrt();
    if vd <= rad {
        ((x, z), 0.0)
    } else {
        ((cx + ix + vx / vd * rad, iz + vz / vd * rad), vd - rad)
    }
}

pub fn on_ground(p: [f32; 3]) -> bool {
    ground_nearest(p[0], p[2]).1 < 1e-3
}

pub fn clamp_ground(p: &mut [f32; 3]) {
    let (q, d) = ground_nearest(p[0], p[2]);
    if d > 0.0 {
        p[0] = q.0;
        p[2] = q.1;
    }
}

// ---------------------------------------------------------------- 길 (경유점 그래프 + 시야)
//
// v3.3 — 건물이 커지고 배치가 바뀌면서 "벽에 막히면 옆으로 2.5m 순간이동"하던 우회가
// 화면에서 50mm 넘는 튐으로 보였다. 이제 로봇은 **도로를 따라 놓인 경유점 그래프**에서
// A* 로 길을 찾고, 그 길을 한 걸음씩 걸어서 돈다(순간이동 없음).

/// 걷기 판정 격자 간격(m) — 0.5m 면 좁은 길목(3m)도 놓치지 않는다.
const NAV_CELL: f32 = 0.5;
/// 격자에서 장애물을 부풀리는 여유 — 몸 반지름(0.36) + 반 칸.
const NAV_MARGIN: f32 = 0.55;

struct NavGrid {
    x0: f32,
    z0: f32,
    w: usize,
    h: usize,
    blocked: Vec<bool>,
}

fn nav_grid() -> &'static NavGrid {
    static G: OnceLock<NavGrid> = OnceLock::new();
    G.get_or_init(|| {
        let s = scenery();
        let x0 = GROUND_X0;
        let z0 = -GROUND_Z;
        let w = ((GROUND_X1 - GROUND_X0) / NAV_CELL).ceil() as usize + 1;
        let h = ((GROUND_Z * 2.0) / NAV_CELL).ceil() as usize + 1;
        let mut blocked = vec![false; w * h];
        let mut mark_rect = |r: &Rect| {
            let pad = NAV_MARGIN + NAV_CELL;
            let rad = r.half_w.max(r.half_d) + pad;
            let (ix0, ix1) = (
                (((r.cx - rad) - x0) / NAV_CELL).floor().max(0.0) as usize,
                (((r.cx + rad) - x0) / NAV_CELL).ceil().min((w - 1) as f32) as usize,
            );
            let (iz0, iz1) = (
                (((r.cz - rad) - z0) / NAV_CELL).floor().max(0.0) as usize,
                (((r.cz + rad) - z0) / NAV_CELL).ceil().min((h - 1) as f32) as usize,
            );
            for iz in iz0..=iz1 {
                for ix in ix0..=ix1 {
                    let x = x0 + (ix as f32 + 0.5) * NAV_CELL;
                    let z = z0 + (iz as f32 + 0.5) * NAV_CELL;
                    let (sa, ca) = r.angle.sin_cos();
                    let dx = x - r.cx;
                    let dz = z - r.cz;
                    let d = dx * -sa + dz * -ca;
                    let l = dx * ca + dz * -sa;
                    if d.abs() < r.half_d + NAV_MARGIN && l.abs() < r.half_w + NAV_MARGIN {
                        blocked[iz * w + ix] = true;
                    }
                }
            }
        };
        for r in s.rects.iter() {
            mark_rect(r);
        }
        for &(cx, cz, cr) in s.circles.iter() {
            let rad = cr + NAV_MARGIN + NAV_CELL;
            let (ix0, ix1) = (
                (((cx - rad) - x0) / NAV_CELL).floor().max(0.0) as usize,
                (((cx + rad) - x0) / NAV_CELL).ceil().min((w - 1) as f32) as usize,
            );
            let (iz0, iz1) = (
                (((cz - rad) - z0) / NAV_CELL).floor().max(0.0) as usize,
                (((cz + rad) - z0) / NAV_CELL).ceil().min((h - 1) as f32) as usize,
            );
            for iz in iz0..=iz1 {
                for ix in ix0..=ix1 {
                    let x = x0 + (ix as f32 + 0.5) * NAV_CELL;
                    let z = z0 + (iz as f32 + 0.5) * NAV_CELL;
                    let d = ((x - cx).powi(2) + (z - cz).powi(2)).sqrt();
                    if d < cr + NAV_MARGIN {
                        blocked[iz * w + ix] = true;
                    }
                }
            }
        }
        NavGrid { x0, z0, w, h, blocked }
    })
}

/// 이 자리를 로봇이 설 수 있는가(건물·나무·가로등을 피해서).
pub fn walkable_at(x: f32, z: f32) -> bool {
    let g = nav_grid();
    if !on_ground([x, 0.0, z]) {
        return false;
    }
    let ix = ((x - g.x0) / NAV_CELL).floor();
    let iz = ((z - g.z0) / NAV_CELL).floor();
    if ix < 0.0 || iz < 0.0 || ix as usize >= g.w || iz as usize >= g.h {
        return false;
    }
    !g.blocked[iz as usize * g.w + ix as usize]
}

/// a → b 사이가 트여 있는가(걸어서 곧장 갈 수 있는가). 양 끝은 빼고 본다 —
/// 서 있는 자리가 벽에 살짝 붙어 있어도 길이 열렸으면 가면 된다.
pub fn clear_line(a: (f32, f32), b: (f32, f32)) -> bool {
    let d = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
    let n = (d / 0.3).ceil() as usize;
    if n <= 2 {
        return true;
    }
    for k in 1..n {
        let t = k as f32 / n as f32;
        if !walkable_at(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t) {
            return false;
        }
    }
    true
}

/// 걷는 길 경유점 그래프 — 도로를 따라 놓은 점과 그 사이 잇는 선.
pub struct Nav {
    pub nodes: Vec<(f32, f32)>,
    pub edges: Vec<Vec<(usize, f32)>>,
}

fn nav_node(nodes: &mut Vec<(f32, f32)>, p: (f32, f32)) -> usize {
    for (i, q) in nodes.iter().enumerate() {
        if (q.0 - p.0).abs() < 0.6 && (q.1 - p.1).abs() < 0.6 {
            return i;
        }
    }
    nodes.push(p);
    nodes.len() - 1
}

fn nav_link(edges: &mut [Vec<(usize, f32)>], nodes: &[(f32, f32)], a: usize, b: usize) {
    if a == b {
        return;
    }
    let w = ((nodes[a].0 - nodes[b].0).powi(2) + (nodes[a].1 - nodes[b].1).powi(2)).sqrt();
    if !edges[a].iter().any(|e| e.0 == b) {
        edges[a].push((b, w));
        edges[b].push((a, w));
    }
}

/// 도로 — 점들을 차례로 이으면 걸어서 다닐 수 있는 길이 된다.
/// 도로 경유점 — 화면이 그리는 길과 **같은** 선. 검사(layout_dump)도 이걸 쓴다.
pub fn road_lines() -> Vec<Vec<(f32, f32)>> {
    let mut lines: Vec<Vec<(f32, f32)>> = Vec::new();
    // 1) **집 앞 순환 오솔길** — 집 15채 현관을 한 줄로 잇는 물결(2° 마다).
    //    v3.5 — 공원을 바퀴살로 찢던 15갈래 직선 길은 여기서 사라졌다.
    let mut lane: Vec<(f32, f32)> = (0..180)
        .map(|k| lane_point(k as f32 * 2.0f32.to_radians()))
        .collect();
    let first = lane[0];
    lane.push(first);
    lines.push(lane);
    // 2) 공원 **4방향 오솔길** — 분수 광장 ↔ 순환 오솔길(남·동·북·서).
    for i in 0..TRAILS.len() {
        lines.push(trail_samples(i, 12));
    }
    // 3) 동쪽 길목 → 상가 거리 보도 → 가게 앞
    lines.push(vec![
        lane_point(EAST_GATE),
        ring(EAST_GATE, 1.0),
        (63.4, 3.9),
        (65.4, 3.2),
        (66.3, 0.4),
        (66.3, -4.0),
        (66.3, -8.0),
        (66.3, -12.0),
        (66.3, -15.2),
    ]);
    lines.push(vec![(66.3, 0.4), (66.3, 4.6), (66.3, 9.0), (66.3, 13.0), (66.3, 15.2)]);
    // 5) 은행 — 거리 남쪽에서 은행 창구 앞으로
    lines.push(vec![(66.3, 15.2), (68.2, 16.6), (69.6, 16.9)]);
    // 6) 북쪽 길목 → 놀이공원 정문
    lines.push(vec![
        lane_point(NORTH_GATE),
        ring(NORTH_GATE, 1.0),
        (3.0, -20.4),
        (2.6, -24.2),
        (2.0, -30.2),
        (2.0, -34.5),
    ]);
    // 7) 놀이공원 안 — 정문 → 매표소 → 광장, 기구 앞 (v4.2.0 — 4배로 넓힌 부지의 새 배치)
    lines.push(vec![(2.0, -34.5), (7.2, -38.0), (12.0, -42.0), (8.0, -47.0)]);
    lines.push(vec![(2.0, -34.5), bumper_stand()]);
    lines.push(vec![(8.0, -47.0), bumper_stand()]);
    // 범퍼카 경기장 남쪽을 돌아 코스터 승강장으로(경기장을 가로지르지 않게)
    lines.push(vec![(8.0, -47.0), (-2.0, -42.0), (-16.0, -40.0), (-28.0, -44.0), (-34.0, -52.0), coaster_stand()]);
    lines.push(vec![coaster_stand(), coaster_exit()]);
    lines.push(vec![(8.0, -47.0), (22.0, -50.0), (36.0, -46.0), carousel_stand()]);
    lines.push(vec![(8.0, -69.0), (20.0, -76.0), (34.0, -82.0), ferris_stand()]);
    lines.push(vec![(8.0, -69.0), (12.0, -86.0), viking_stand()]);
    lines.push(vec![(8.0, -69.0), (24.0, -88.0), (38.0, -96.0), drop_stand()]);
    lines.push(vec![(8.0, -47.0), (12.0, -40.0), (26.0, -37.0), (46.0, -30.0)]);
    // 8) 서쪽 길목 → 타원 트랙 결승선 → 차고·수리소
    lines.push(vec![
        lane_point(WEST_GATE),
        ring(WEST_GATE, 1.0),
        (-20.0, -0.6),
        finish_point(),
    ]);
    lines.push(vec![finish_point(), referee_post()]);
    lines.push(vec![finish_point(), (-26.0, 5.0), (-32.0, 7.0), (-40.0, 9.5), garage_stand()]);
    lines.push(vec![(-40.0, 9.5), (-44.0, 1.0), shop_stand(), garage_stand()]);
    // 9) 차고 → 공장 문 → 태양광 단지
    lines.push(vec![garage_stand(), (-56.0, -14.0), (-66.0, -28.0), factory_door()]);
    lines.push(vec![(-66.0, -28.0), (-74.0, -20.0), (-82.0, -8.0), (-84.0, 4.0), (-80.0, 16.0), (-70.0, 20.0), (-62.0, 18.0)]);
    lines.push(vec![factory_door(), (-84.0, -34.0), (SOLAR_SUB.0 + 2.5, SOLAR_SUB.1 + 1.5)]);
    lines.push(vec![
        (SOLAR_SUB.0 + 2.5, SOLAR_SUB.1 + 1.5),
        (SOLAR_X1 - 4.4, -18.0),
        (SOLAR_X1 - 4.4, -2.0),
        (SOLAR_X1 - 4.4, 12.0),
        (SOLAR_X1 - 4.4, 26.0),
    ]);
    // 10) 남쪽 그랑프리 서킷 — 차고에서 남쪽으로
    lines.push(vec![garage_stand(), (-54.0, 22.0), (-56.0, 32.0), (-50.0, 40.0), car_finish_point()]);
    lines.push(vec![(-32.0, 7.0), (-30.0, 22.0), (-36.0, 34.0), (-42.0, 42.0), car_finish_point()]);
    // 11) 놀이터 — 순환 오솔길에서 모래판 가장자리로(짧은 가지길)
    lines.push(vec![
        lane_point(PLAYGROUND_ANGLE),
        ring(PLAYGROUND_ANGLE, PLAYGROUND_K + 0.05),
        ring(PLAYGROUND_ANGLE, PLAYGROUND_K - 0.06),
    ]);
    // 12) 마을 광장(음악당) — 북동 길목에서 광장·무대 앞으로, 광장에서 상가 북쪽으로
    lines.push(vec![
        lane_point(SQUARE_GATE),
        ring(SQUARE_GATE, 1.0),
        (43.0, -22.0),
        (48.0, -23.4),
        (52.0, -23.2),
        (54.0, -22.4),
    ]);
    lines.push(vec![(54.0, -22.4), (58.0, -20.4), (62.0, -18.2), (65.4, -16.4), (66.3, -15.2)]);
    // 13) 과수원 길 — 보도 북끝에서 밭 사이로
    lines.push(vec![(66.3, -15.2), (66.6, -19.0), (66.6, -24.0), (66.6, -28.0)]);
    // 14) 놀이공원 주차장 → 정문 광장 — 광장을 피해 공원 남쪽 허리를 지난다
    lines.push(vec![(61.6, -33.6), (50.0, -33.0), (34.0, -32.0), (14.0, -31.0), (3.4, -30.4)]);
    // 15) 항구 — 태양광 단지 길에서 강 기슬 부두까지 (v4.2.0)
    lines.push(vec![
        (SOLAR_X1 - 4.4, -18.0),
        (-98.0, -34.0),
        (-103.0, -50.0),
        (-107.0, -60.0),
        harbor_stand(),
    ]);
    lines.push(vec![harbor_stand(), (HARBOR_QUAY.1 + 0.6, -69.0)]);
    lines.push(vec![harbor_stand(), (HARBOR.0, HARBOR.1 + HARBOR_HALF_D + 0.6)]);
    lines
}

fn nav() -> &'static Nav {
    static N: OnceLock<Nav> = OnceLock::new();
    N.get_or_init(|| {
        let mut nodes: Vec<(f32, f32)> = Vec::new();
        let mut edges: Vec<Vec<(usize, f32)>> = Vec::new();
        for line in road_lines() {
            let mut prev: Option<usize> = None;
            for p in line {
                let i = nav_node(&mut nodes, p);
                while edges.len() < nodes.len() {
                    edges.push(Vec::new());
                }
                if let Some(q) = prev {
                    nav_link(&mut edges, &nodes, q, i);
                }
                prev = Some(i);
            }
        }
        // 가게 앞·은행 창구는 보도(보행선)에서 바로 들어간다 — 보도 위 가장 가까운 점에 잇는다.
        for k in 0..SHOP_COUNT {
            let c = shop_counter(k);
            let i = nav_node(&mut nodes, c);
            while edges.len() < nodes.len() {
                edges.push(Vec::new());
            }
            let mut best = (f32::MAX, usize::MAX);
            for (j, p) in nodes.iter().enumerate() {
                if j == i || (p.0 - c.0).abs() > 6.0 {
                    continue;
                }
                let d = (p.0 - c.0).powi(2) + (p.1 - c.1).powi(2);
                if d < best.0 {
                    best = (d, j);
                }
            }
            if best.1 != usize::MAX {
                nav_link(&mut edges, &nodes, i, best.1);
            }
        }
        // 보도 보행선에 가게 앞 높이마다 점을 둔다(창구와 이어지게).
        const SIDEWALK_X: f32 = 66.3;
        for k in 0..SHOP_COUNT {
            let z = SHOPS[k].z;
            let i = nav_node(&mut nodes, (SIDEWALK_X, z));
            while edges.len() < nodes.len() {
                edges.push(Vec::new());
            }
            // z 순으로 이웃한 보도 점끼리 잇는다.
            let mut near: Vec<(f32, usize)> = Vec::new();
            for (j, p) in nodes.iter().enumerate() {
                if j != i && (p.0 - SIDEWALK_X).abs() < 0.6 {
                    near.push((p.1 - z, j));
                }
            }
            near.sort_by(|a, b| a.0.abs().partial_cmp(&b.0.abs()).unwrap_or(std::cmp::Ordering::Equal));
            for &(_, j) in near.iter().take(2) {
                nav_link(&mut edges, &nodes, i, j);
            }
            let ci = nav_node(&mut nodes, shop_counter(k));
            while edges.len() < nodes.len() {
                edges.push(Vec::new());
            }
            nav_link(&mut edges, &nodes, ci, i);
        }
        Nav { nodes, edges }
    })
}

/// 지금 자리에서 곧장 보이는 가장 가까운 경유점.
fn nearest_visible(nav: &Nav, from: (f32, f32), to_node: bool) -> Option<usize> {
    let mut order: Vec<(f32, usize)> = nav
        .nodes
        .iter()
        .enumerate()
        .map(|(i, p)| (((p.0 - from.0).powi(2) + (p.1 - from.1).powi(2)), i))
        .collect();
    order.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    for &(_, i) in order.iter().take(14) {
        let n = nav.nodes[i];
        if to_node {
            if clear_line(n, from) {
                return Some(i);
            }
        } else if clear_line(from, n) {
            return Some(i);
        }
    }
    None
}

/// 지금 칸이 막혔을 때(벽에 바짝 붙었을 때) 가장 가까운 걸을 수 있는 칸의 가운데.
///
/// v3.5 — 집 앞 순환 오솔길이 현관 바로 앞까지 다가오면서, 로봇이 벽과 물러섬 사이에
/// 끼어 길 점이 하나도 안 보이는 자리가 생겼다. 그때는 먼저 **한 칸 밖으로** 나와서 길을 잡는다.
fn nearest_walkable(from: (f32, f32)) -> Option<(f32, f32)> {
    let g = nav_grid();
    let cx = ((from.0 - g.x0) / NAV_CELL).floor() as i32;
    let cz = ((from.1 - g.z0) / NAV_CELL).floor() as i32;
    let mut best: Option<(f32, (f32, f32))> = None;
    for rz in -16i32..=16 {
        for rx in -16i32..=16 {
            let (ix, iz) = (cx + rx, cz + rz);
            if ix < 0 || iz < 0 || ix as usize >= g.w || iz as usize >= g.h {
                continue;
            }
            if g.blocked[iz as usize * g.w + ix as usize] {
                continue;
            }
            let x = g.x0 + (ix as f32 + 0.5) * NAV_CELL;
            let z = g.z0 + (iz as f32 + 0.5) * NAV_CELL;
            let d = (x - from.0).powi(2) + (z - from.1).powi(2);
            if best.map_or(true, |b| d < b.0) {
                best = Some((d, (x, z)));
            }
        }
    }
    best.map(|b| b.1)
}

/// from → to 로 걸어갈 때 들를 경유점들(마지막 점은 to).
pub fn route(from: (f32, f32), to: (f32, f32)) -> Vec<(f32, f32)> {
    if clear_line(from, to) {
        return vec![to];
    }
    // 벽에 바짝 붙어 있으면 먼저 한 칸 밖으로 나온다.
    let mut pre: Vec<(f32, f32)> = Vec::new();
    let mut from = from;
    if !walkable_at(from.0, from.1) {
        if let Some(p) = nearest_walkable(from) {
            pre.push(p);
            from = p;
            if clear_line(from, to) {
                pre.push(to);
                return pre;
            }
        }
    }
    let nav = nav();
    let nearest_any = |p: (f32, f32)| -> usize {
        let mut best = (f32::MAX, 0usize);
        for (i, q) in nav.nodes.iter().enumerate() {
            let d = (q.0 - p.0).powi(2) + (q.1 - p.1).powi(2);
            if d < best.0 {
                best = (d, i);
            }
        }
        best.1
    };
    // 벽 모서리에 몸이 끼어 안 보이는 점이 없으면, 가장 가까운 길 점으로 먼저 나간다
    //  (길로 돌아가면 다시 제대로 잡는다 — 순간이동하지 않는다).
    let start = nearest_visible(nav, from, false).unwrap_or_else(|| nearest_any(from));
    let goal = nearest_visible(nav, to, true).unwrap_or_else(|| nearest_any(to));
    // A* — 경유점이 백여 개라 단순한 우선순위 큐로 충분하다.
    let n = nav.nodes.len();
    let mut dist = vec![f32::MAX; n];
    let mut prev = vec![usize::MAX; n];
    let mut done = vec![false; n];
    dist[start] = 0.0;
    loop {
        let mut best = usize::MAX;
        let mut bd = f32::MAX;
        for i in 0..n {
            if !done[i] && dist[i] < bd {
                bd = dist[i];
                best = i;
            }
        }
        if best == usize::MAX || best == goal {
            break;
        }
        done[best] = true;
        for &(j, w) in &nav.edges[best] {
            if dist[best] + w < dist[j] {
                dist[j] = dist[best] + w;
                prev[j] = best;
            }
        }
    }
    if dist[goal] == f32::MAX {
        return vec![to];
    }    let mut chain = Vec::new();
    let mut k = goal;
    while k != usize::MAX {
        chain.push(nav.nodes[k]);
        if k == start {
            break;
        }
        k = prev[k];
    }
    chain.reverse();
    chain.push(to);
    // 곧장 보이는 먼 점만 남겨 부드럽게
    let mut out: Vec<(f32, f32)> = Vec::new();
    let mut cur = from;
    let mut k = 0usize;
    while k < chain.len() {
        let mut best = k;
        let mut j = chain.len();
        while j > k {
            j -= 1;
            if clear_line(cur, chain[j]) {
                best = j;
                break;
            }
        }
        out.push(chain[best]);
        cur = chain[best];
        k = best + 1;
    }
    if !pre.is_empty() {
        pre.extend(out);
        return pre;
    }
    out
}


// ---------------------------------------------------------------- 화면용 JSON

fn n(v: f32) -> String {
    let r = (v * 1000.0).round() / 1000.0;
    if r == r.trunc() {
        format!("{}", r as i64)
    } else {
        format!("{r}")
    }
}

fn xz(p: (f32, f32)) -> String {
    format!("[{},{}]", n(p.0), n(p.1))
}

/// 화면이 마을을 짓는 데 필요한 모든 좌표(한 번만 보낸다).
pub fn layout_json() -> String {
    let s = scenery();
    let mut o = String::with_capacity(30_000);
    o.push_str("{\"ok\":true,\"version\":7");
    o.push_str(&format!(
        ",\"ground\":{{\"x0\":{},\"x1\":{},\"z\":{},\"corner\":{}}}",
        n(GROUND_X0),
        n(GROUND_X1),
        n(GROUND_Z),
        n(GROUND_CORNER)
    ));
    o.push_str(&format!(
        ",\"village\":{{\"cx\":{},\"cz\":{},\"rx\":{},\"rz\":{},\"walkK\":{},\"parkK\":{},\"villK\":{},\"eastGate\":{},\"westGate\":{},\"northGate\":{},\"squareGate\":{},\"houseStep\":{},\"houseCount\":{}}}",
        n(VILLAGE_CX),
        n(VILLAGE_CZ),
        n(HOUSE_RX),
        n(HOUSE_RZ),
        n(WALKWAY_K),
        n(PARK_K),
        n(VILLAGE_K),
        n(EAST_GATE),
        n(WEST_GATE),
        n(NORTH_GATE),
        n(SQUARE_GATE),
        n(HOUSE_STEP),
        HOUSE_COUNT
    ));
    o.push_str(&format!(
        ",\"park\":{{\"k\":{},\"fountain\":{},\"walkK\":{}}}",
        n(PARK_K),
        n(FOUNTAIN_RADIUS),
        n(WALKWAY_K)
    ));
    o.push_str(",\"houses\":[");
    for i in 0..10 {
        if i > 0 {
            o.push(',');
        }
        o.push_str(&format!(
            "{{\"owner\":{},\"angle\":{},\"pos\":{},\"stand\":{},\"halfW\":{},\"halfD\":{}}}",
            i,
            n(home_angle(i)),
            xz(house_center(i)),
            xz(house_stand(i)),
            n(HOUSE_HALF_W),
            n(HOUSE_HALF_D)
        ));
    }
    o.push(']');
    o.push_str(",\"shops\":[");
    for (k, sp) in SHOPS.iter().enumerate() {
        if k > 0 {
            o.push(',');
        }
        o.push_str(&format!(
            "{{\"id\":{},\"kind\":\"{}\",\"name\":\"{}\",\"glyph\":\"{}\",\"color\":[{},{},{}],\"facing\":{},\"pos\":{},\"counter\":{},\"halfW\":{},\"halfD\":{}}}",
            sp.id,
            sp.kind.key(),
            sp.name,
            sp.glyph,
            sp.color[0],
            sp.color[1],
            sp.color[2],
            n(SHOP_FACING),
            xz(shop_center(sp.id)),
            xz(shop_counter(sp.id)),
            n(SHOP_HALF_W),
            n(SHOP_HALF_D)
        ));
    }
    o.push(']');
    o.push_str(&format!(
        ",\"street\":{{\"x0\":{},\"x1\":{},\"z\":{},\"merchant\":{},\"backyard\":{}}}",
        n(STREET_X0),
        n(STREET_X1),
        n(STREET_Z),
        xz(merchant_post()),
        xz(shop_backyard())
    ));
    o.push_str(&format!(
        ",\"factory\":{{\"cx\":{},\"cz\":{},\"halfW\":{},\"halfD\":{},\"facing\":{},\"door\":{},\"inside\":[{},{},{},{}],\"spots\":[",
        n(FACTORY_CX),
        n(FACTORY_CZ),
        n(FACTORY_HALF_W),
        n(FACTORY_HALF_D),
        n(FACTORY_FACING),
        xz(factory_door()),
        n(FACTORY_CX - FACTORY_HALF_W),
        n(FACTORY_CX + FACTORY_HALF_W),
        n(FACTORY_CZ - FACTORY_HALF_D),
        n(FACTORY_CZ + FACTORY_HALF_D)
    ));
    for k in 0..FACTORY_SPOTS_LOCAL.len() {
        if k > 0 {
            o.push(',');
        }
        let (x, z, kind) = factory_spot(k);
        o.push_str(&format!("{{\"pos\":[{},{}],\"kind\":\"{}\"}}", n(x), n(z), kind));
    }
    o.push_str("],\"walls\":[");
    let mut walls: Vec<Rect> = Vec::new();
    shell_walls(FACTORY_CX, FACTORY_CZ, FACTORY_HALF_W, FACTORY_HALF_D, FACTORY_DOOR, FACTORY_FACING, &mut walls);
    for (k, r) in walls.iter().enumerate() {
        if k > 0 {
            o.push(',');
        }
        o.push_str(&format!("[{},{},{},{},{}]", n(r.cx), n(r.cz), n(r.angle), n(r.half_w), n(r.half_d)));
    }
    o.push_str("]}");
    o.push_str(&format!(
        ",\"bank\":{{\"cx\":{},\"cz\":{},\"halfW\":{},\"halfD\":{},\"facing\":{},\"door\":{},\"inside\":[{},{},{},{}],\"post\":{},\"queue\":[",
        n(BANK_CX),
        n(BANK_CZ),
        n(BANK_HALF_W),
        n(BANK_HALF_D),
        n(BANK_FACING),
        xz(bank_door()),
        n(BANK_CX - BANK_HALF_W),
        n(BANK_CX + BANK_HALF_W),
        n(BANK_CZ - BANK_HALF_D),
        n(BANK_CZ + BANK_HALF_D),
        xz(bank_post())
    ));
    for k in 0..4 {
        if k > 0 {
            o.push(',');
        }
        o.push_str(&xz(bank_queue(k)));
    }
    o.push_str("],\"walls\":[");
    let mut bwalls: Vec<Rect> = Vec::new();
    shell_walls(BANK_CX, BANK_CZ, BANK_HALF_W, BANK_HALF_D, BANK_DOOR, BANK_FACING, &mut bwalls);
    for (k, r) in bwalls.iter().enumerate() {
        if k > 0 {
            o.push(',');
        }
        o.push_str(&format!("[{},{},{},{},{}]", n(r.cx), n(r.cz), n(r.angle), n(r.half_w), n(r.half_d)));
    }
    o.push_str("]}");
    o.push_str(&format!(
        ",\"district\":{{\"capacity\":{},\"houses\":[",
        DISTRICT_CAPACITY
    ));
    const DISTRICT_ROLES: [&str; DISTRICT_COUNT] = ["referee", "merchant", "banker", "resident", "resident"];
    const DISTRICT_NAMES: [&str; DISTRICT_COUNT] = ["심판집", "상인집", "은행장집", "새 이웃 A동", "새 이웃 B동"];
    for i in 0..DISTRICT_COUNT {
        if i > 0 {
            o.push(',');
        }
        o.push_str(&format!(
            "{{\"i\":{},\"role\":\"{}\",\"name\":\"{}\",\"angle\":{},\"pos\":{},\"stand\":{},\"halfW\":{},\"halfD\":{}}}",
            i,
            DISTRICT_ROLES[i],
            DISTRICT_NAMES[i],
            n(slot_angle(HOUSE_SLOTS[PET_SLOT_BASE + i])),
            xz(district_center(i)),
            xz(district_stand(i)),
            n(DISTRICT_HALF_W),
            n(DISTRICT_HALF_D)
        ));
    }
    o.push_str("]}");
    o.push_str(&format!(
        ",\"playground\":{{\"angle\":{},\"k\":{},\"center\":{},\"scale\":{},\"sand\":{},\"gear\":[",
        n(PLAYGROUND_ANGLE),
        n(PLAYGROUND_K),
        xz(playground_center()),
        n(PLAYGROUND_SCALE),
        n(SANDBOX_RADIUS)
    ));
    for (k, &(lx, lz, r, kind)) in PLAY_GEAR.iter().enumerate() {
        if k > 0 {
            o.push(',');
        }
        o.push_str(&format!(
            "{{\"kind\":\"{}\",\"local\":[{},{}],\"r\":{}}}",
            kind,
            n(lx * PLAYGROUND_SCALE),
            n(lz * PLAYGROUND_SCALE),
            n(r)
        ));
    }
    o.push_str("]}");
    // 맨몸 달리기 타원 트랙
    o.push_str(&format!(
        ",\"track\":{{\"kind\":\"oval\",\"cx\":{},\"cz\":{},\"ax\":{},\"az\":{},\"halfWidth\":{},\"lane\":{},\"lap\":{},\"finish\":{},\"referee\":{},\"marks\":[{},{},{}],\"stands\":[",
        n(TRACK_CX),
        n(TRACK_CZ),
        n(TRACK_AX),
        n(TRACK_AZ),
        n(TRACK_HALF_WIDTH),
        n(LANE_OFFSET),
        n(LAP_LENGTH),
        xz(finish_point()),
        xz(referee_post()),
        xz(track_point(0.25, 2.4)),
        xz(track_point(0.5, 2.4)),
        xz(track_point(0.75, 2.4))
    ));
    for k in 0..8 {
        if k > 0 {
            o.push(',');
        }
        o.push_str(&xz(stand_point(k)));
    }
    o.push_str("]}");
    // 자동차 S자 서킷
    o.push_str(&format!(
        ",\"circuit\":{{\"kind\":\"s\",\"cx\":{},\"cz\":{},\"halfWidth\":{},\"lane\":{},\"lap\":{},\"laps\":{},\"finish\":{},\"referee\":{},\"points\":[",
        n(CIRCUIT_CX),
        n(CIRCUIT_CZ),
        n(CAR_HALF_WIDTH),
        n(CAR_LANE),
        n(car_lap_length()),
        CAR_LAPS,
        xz(car_finish_point()),
        xz(car_referee_post())
    ));
    for i in 0..160 {
        if i > 0 {
            o.push(',');
        }
        o.push_str(&xz(circuit_point(i as f32 / 160.0)));
    }
    o.push_str("]}");
    o.push_str(&format!(
        ",\"garage\":{{\"cx\":{},\"cz\":{},\"halfW\":{},\"halfD\":{},\"facing\":{},\"bays\":{},\"stand\":{}}}",
        n(GARAGE_CX),
        n(GARAGE_CZ),
        n(GARAGE_HALF_W),
        n(GARAGE_HALF_D),
        n(GARAGE_FACING),
        GARAGE_BAYS,
        xz(garage_stand())
    ));
    o.push_str(&format!(
        ",\"tuning\":{{\"cx\":{},\"cz\":{},\"halfW\":{},\"halfD\":{},\"stand\":{}}}",
        n(SHOP_CX),
        n(SHOP_CZ),
        n(SHOP_W),
        n(SHOP_D),
        xz(shop_stand())
    ));
    o.push_str(&format!(
        ",\"amuse\":{{\"cx\":{},\"cz\":{},\"r\":{},\"gate\":{},\"ticket\":{},\"ferris\":{{\"cx\":{},\"cz\":{},\"r\":{},\"hub\":{},\"cabins\":{}}},\"carousel\":{{\"cx\":{},\"cz\":{},\"r\":{}}},\"coaster\":{{\"station\":{},\"rails\":[",
        n(AMUSE_CX),
        n(AMUSE_CZ),
        n(AMUSE_R),
        xz((AMUSE_GATE_X, AMUSE_GATE_Z)),
        xz(AMUSE_TICKET),
        n(FERRIS_CX),
        n(FERRIS_CZ),
        n(FERRIS_R),
        n(FERRIS_HUB),
        FERRIS_CABINS,
        n(CAROUSEL_CX),
        n(CAROUSEL_CZ),
        n(CAROUSEL_R),
        xz(COASTER_STATION)
    ));
    for (k, &(x, z, h)) in COASTER_CTRL.iter().enumerate() {
        if k > 0 {
            o.push(',');
        }
        o.push_str(&format!("[{},{},{}]", n(x), n(z), n(h)));
    }
    o.push_str("]}}");
    o.push_str(",\"trees\":[");
    for (k, &(x, z, sz)) in s.trees.iter().enumerate() {
        if k > 0 {
            o.push(',');
        }
        o.push_str(&format!("[{},{},{}]", n(x), n(z), n(sz)));
    }
    o.push_str("],\"lamps\":[");
    for (k, &p) in s.lamps.iter().enumerate() {
        if k > 0 {
            o.push(',');
        }
        o.push_str(&xz(p));
    }
    o.push_str("],\"benches\":[");
    for (k, &(x, z, yaw)) in s.benches.iter().enumerate() {
        if k > 0 {
            o.push(',');
        }
        o.push_str(&format!("[{},{},{}]", n(x), n(z), n(yaw)));
    }
    o.push_str("]}");
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
        ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
    }

    #[test]
    fn the_two_tracks_are_apart_from_the_village_and_each_other() {
        // 타원 트랙 바깥 가장자리가 마을 판 밖.
        let east_edge = TRACK_CX + TRACK_AX + TRACK_HALF_WIDTH;
        assert!(east_edge < VILLAGE_CX - VILLAGE_RADIUS - 1.0, "{east_edge}");
        // 자동차 서킷은 **남쪽 전체 폭**을 가로지른다 — 마을·타원 트랙(z ±20)보다 남쪽이다.
        for i in 0..240 {
            let (x, z) = circuit_point(i as f32 / 240.0);
            assert!(z > 30.0, "서킷이 마을 쪽으로 넘어왔다: z {z}");
            assert!(x > GROUND_X0 + 1.0 && x < GROUND_X1 && z.abs() < GROUND_Z);
        }
        assert!(STREET_X0 >= VILLAGE_CX + VILLAGE_RADIUS);
        for p in [(TRACK_CX, TRACK_CZ), (CIRCUIT_CX, CIRCUIT_CZ), (AMUSE_CX, AMUSE_CZ), (STREET_X1, STREET_Z)] {
            assert!(on_ground([p.0, 0.0, p.1]), "{p:?}");
        }
    }

    #[test]
    fn the_car_circuit_is_a_smooth_s_curve_loop() {
        let mut steps = Vec::new();
        for k in 0..400 {
            let a = circuit_point(k as f32 / 400.0);
            let b = circuit_point((k + 1) as f32 / 400.0);
            steps.push(dist(a, b));
        }
        let lo = steps.iter().cloned().fold(f32::MAX, f32::min);
        let hi = steps.iter().cloned().fold(0.0, f32::max);
        assert!(hi / lo < 1.3, "곡선이 뭉쳤다: {lo} {hi}");
        let lap: f32 = steps.iter().sum();
        assert!((lap - car_lap_length()).abs() < 2.0, "{lap} vs {}", car_lap_length());
        assert!((car_lap_length() - CAR_LAP_LENGTH).abs() < 40.0, "CAR_LAP_LENGTH 보정 필요: {}", car_lap_length());
        assert!(dist(circuit_point(-0.001), circuit_point(0.999)) < 0.8);
        // 헤어핀이 여러 곳 — 곡률이 큰 구간이 여럿이다.
        let sharp = (0..240).filter(|k| circuit_curvature(*k as f32 / 240.0) > 0.04).count();
        assert!(sharp >= 10, "헤어핀이 부족하다: {sharp}");
    }

    #[test]
    fn running_speed_is_even_along_the_oval() {
        let mut steps = Vec::new();
        for k in 0..200 {
            let a = track_point(k as f32 / 200.0, 0.0);
            let b = track_point((k + 1) as f32 / 200.0, 0.0);
            steps.push(dist(a, b));
        }
        let lo = steps.iter().cloned().fold(f32::MAX, f32::min);
        let hi = steps.iter().cloned().fold(0.0, f32::max);
        assert!(hi / lo < 1.08, "{lo} {hi}");
        let lap: f32 = steps.iter().sum();
        assert!((lap - LAP_LENGTH).abs() < 1.0, "{lap}");
        let f = finish_point();
        assert!((f.0 - (TRACK_CX + TRACK_AX)).abs() < 1e-3 && f.1.abs() < 1e-3);
        assert!(dist(track_point(0.3, 1.0), (TRACK_CX, TRACK_CZ)) > dist(track_point(0.3, -1.0), (TRACK_CX, TRACK_CZ)));
    }

    #[test]
    fn track_yaw_follows_the_running_direction() {
        for k in 0..16 {
            let p = k as f32 / 16.0;
            let a = track_point(p, 0.0);
            let b = track_point(p + 0.001, 0.0);
            let want = (b.1 - a.1).atan2(b.0 - a.0) + PI / 2.0;
            let diff = (track_yaw(p) - want).rem_euclid(TAU);
            assert!(diff < 2e-2 || diff > TAU - 2e-2, "{p}: {diff}");
        }
        for k in 0..24 {
            let p = k as f32 / 24.0;
            let a = car_track_point(p, 0.0);
            let b = car_track_point(p + 0.002, 0.0);
            let want = (b.1 - a.1).atan2(b.0 - a.0) + PI / 2.0;
            let diff = (car_yaw(p) - want).rem_euclid(TAU);
            assert!(diff < 0.25 || diff > TAU - 0.25, "car {p}: {diff}");
        }
    }

    #[test]
    fn the_js_village_uses_the_same_scale() {
        // 화면(WebView)은 `MV.S` 하나로 마을을 키운다 — 엔진의 LAYOUT_SCALE 과 어긋나면
        // 로봇이 건물 속을 걷는다. 두 값을 여기서 묶어 둔다.
        let core = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../android/app/src/main/assets/core.js"
        ))
        .expect("core.js");
        let line = core
            .lines()
            .find(|l| l.trim_start().starts_with("MV.S ="))
            .expect("core.js 에 MV.S 가 없다");
        let v: f32 = line
            .split('=')
            .nth(1)
            .unwrap()
            .trim()
            .trim_end_matches(';')
            .trim()
            .parse()
            .expect("MV.S 숫자");
        assert_eq!(v, LAYOUT_SCALE, "core.js MV.S 와 layout.rs LAYOUT_SCALE");
    }

    /// v3.4 — 화면(town.js)의 타원·공원·광장 값이 엔진(layout.rs)과 같아야 한다.
    /// 어긋나면 로봇이 집 속을 걷거나 길이 건물을 가로지른다. 두 파일을 여기서 묶어 둔다.
    #[test]
    fn the_js_village_ellipse_matches_the_engine() {
        let town = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../android/app/src/main/assets/town.js"
        ))
        .expect("town.js");
        let grab = |key: &str| -> f32 {
            let pat = format!(" {key} = ");
            let i = town
                .find(&pat)
                .unwrap_or_else(|| panic!("town.js 에 {key} 가 없다"));
            let rest = &town[i + pat.len()..];
            let end = rest
                .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
                .unwrap_or(rest.len());
            rest[..end].parse().unwrap_or_else(|_| panic!("town.js {key} 숫자"))
        };
        assert_eq!(grab("CX"), VILLAGE_CX, "VILLAGE_CX");
        assert_eq!(grab("CZ"), VILLAGE_CZ, "VILLAGE_CZ");
        assert_eq!(grab("RX"), HOUSE_RX, "HOUSE_RX");
        assert_eq!(grab("RZ"), HOUSE_RZ, "HOUSE_RZ");
        assert_eq!(grab("PLAZA_R"), PLAZA_RADIUS, "PLAZA_RADIUS");
        assert_eq!(grab("WALK_K"), WALKWAY_K, "WALKWAY_K");
        assert_eq!(grab("PARK_K"), PARK_K, "PARK_K");
        assert_eq!(grab("VILL_K"), VILLAGE_K, "VILLAGE_K");
        assert_eq!(grab("STAND_K"), HOUSE_STAND_K, "HOUSE_STAND_K");
    }

    /// v4.2.0 — 화면(fun.js)의 놀이공원 좌표·레일이 엔진과 같아야 한다.
    /// 어긋나면 로봇이 그려진 기구가 아닌 허공에 앉는다.
    #[test]
    fn the_js_amusement_park_matches_the_engine() {
        let js = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../android/app/src/main/assets/fun.js"
        ))
        .expect("fun.js");
        let grab = |key: &str| -> f32 {
            let pat = format!("{key}: ");
            let i = js.find(&pat).unwrap_or_else(|| panic!("fun.js 에 {key} 가 없다"));
            let rest = &js[i + pat.len()..];
            let end = rest
                .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
                .unwrap_or(rest.len());
            rest[..end].parse().unwrap_or_else(|_| panic!("fun.js {key} 숫자"))
        };
        assert_eq!(grab("cx"), AMUSE_CX, "PARK.cx");
        assert_eq!(grab("cz"), AMUSE_CZ, "PARK.cz");
        assert_eq!(grab("a"), AMUSE_A, "PARK.a");
        assert_eq!(grab("b"), AMUSE_B, "PARK.b");
        assert_eq!(grab("cx"), AMUSE_CX, "BUMPER.cx");
        // 범퍼카 경기장 — 화면 `var BUMPER = { cx, cz, hw, hd }`
        let b = js.find("var BUMPER = {").expect("BUMPER");
        let be = js[b..].find('}').expect("BUMPER 끝") + b;
        let block = &js[b..be];
        let num = |key: &str| -> f32 {
            let pat = format!("{key}: ");
            let i = block.find(&pat).expect("키");
            let rest = &block[i + pat.len()..];
            let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).unwrap();
            rest[..end].parse().unwrap()
        };
        assert_eq!(num("cx"), BUMPER.0, "경기장 x");
        assert_eq!(num("cz"), BUMPER.1, "경기장 z");
        assert_eq!(num("hw"), BUMPER_HALF_W, "경기장 반폭");
        assert_eq!(num("hd"), BUMPER_HALF_D, "경기장 반높이");
        // 레일 제어점 — 엔진의 COASTER_CTRL 과 같은 점들.
        let a = js.find("var COASTER_CTRL = [").expect("COASTER_CTRL");
        let b = js[a..].find("];").expect("끝") + a;
        let nums: Vec<f32> = js[a..b]
            .split(|c: char| c == '[' || c == ']' || c == ',' || c == ' ' || c == '\n')
            .filter(|t| !t.is_empty() && t.parse::<f32>().is_ok())
            .map(|t| t.parse().unwrap())
            .collect();
        assert_eq!(nums.len(), COASTER_CTRL.len() * 3, "레일 점 개수");
        for (k, &(x, z, h)) in COASTER_CTRL.iter().enumerate() {
            assert!((nums[k * 3] - x).abs() < 1e-3, "레일 {k} x");
            assert!((nums[k * 3 + 1] - z).abs() < 1e-3, "레일 {k} z");
            assert!((nums[k * 3 + 2] - h).abs() < 1e-3, "레일 {k} 높이");
        }
    }

    #[test]
    fn the_circuit_wraps_without_jumping_off_ground() {
        // v3.2 — 마지막 표본→첫 점 구간에서 f 가 폭발해 차가 200m 밖으로 튀었다.
        let mut prev = circuit_point(0.0);
        for k in 1..=4000 {
            let p = k as f32 / 4000.0;
            let q = circuit_point(p);
            assert!(on_ground([q.0, 0.0, q.1]), "p={p} ({},{})", q.0, q.1);
            let gap = ((q.0 - prev.0).powi(2) + (q.1 - prev.1).powi(2)).sqrt();
            assert!(gap < 2.0, "p={p} 구간 점프 {gap}");
            prev = q;
        }
    }

    /// v4.1.2 — 시상대가 결승선 안쪽 잔디에 서고, 트랙 노면·건물을 침범하지 않는다.
    /// 화면(pet3d.js)이 그리는 자리와 엔진이 로봇을 올리는 자리가 같아야 한다.
    #[test]
    fn the_podium_stands_on_the_infield_next_to_the_finish_line() {
        for place in 0..3 {
            let (x, y, z, yaw) = podium_step(place);
            assert!(on_ground([x, 0.0, z]), "시상대 {place}단이 땅 밖");
            // 트랙 노면(중심선에서 반폭)에서 벗어나 있어야 한다 — 로봇이 차에 치지 않게.
            let mut nearest = f32::MAX;
            for k in 0..2000 {
                let (cx, cz) = circuit_point(k as f32 / 2000.0);
                nearest = nearest.min(dist((x, z), (cx, cz)));
            }
            assert!(nearest > CAR_HALF_WIDTH + 1.0, "{place}단이 트랙 위: {nearest}");
            assert_eq!(y, PODIUM_STEP_Y[place]);
            assert!((yaw - PI).abs() < 1e-4, "시상대는 결승선 쪽(+z)을 본다");
            // 건물·소품과도 겹치지 않는다.
            assert!(
                scenery().rects.iter().all(|r| !inside_rect(x, z, r)),
                "{place}단이 건물 안"
            );
        }
        // 1등 자리가 가장 높고, 가운데에 있다.
        assert!(PODIUM_STEP_Y[0] > PODIUM_STEP_Y[1] && PODIUM_STEP_Y[1] > PODIUM_STEP_Y[2]);
        assert_eq!(PODIUM_STEP_X[0], 0.0);
        // 뒷줄(3위 밖 참가자)은 포디움 **뒤**에서 박수 — 앞에서 카메라를 가리지 않는다.
        for k in 0..4 {
            let (x, z, yaw) = podium_row(k);
            assert!(on_ground([x, 0.0, z]), "뒷줄 {k} 땅 밖");
            assert!(z < PODIUM_Z - 2.0 && z > PODIUM_Z - 6.0, "뒷줄 {k} 자리: {z}");
            assert!((yaw - PI).abs() < 1e-4, "뒷줄도 시상대와 같은 쪽을 본다");
        }
    }

    /// 화면(pet3d.js)의 시상대 좌표가 엔진과 같아야 한다 — 어긋나면 로봇이 허공에 선다.
    #[test]
    fn the_js_podium_matches_the_engine() {
        let js = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../android/app/src/main/assets/pet3d.js"
        ))
        .expect("pet3d.js");
        let grab = |key: &str| -> f32 {
            let pat = format!("{key} = ");
            let i = js.find(&pat).unwrap_or_else(|| panic!("pet3d.js 에 {key} 가 없다"));
            let rest = &js[i + pat.len()..];
            let end = rest
                .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
                .unwrap_or(rest.len());
            rest[..end].parse().unwrap_or_else(|_| panic!("pet3d.js {key} 숫자"))
        };
        assert_eq!(grab("var PODIUM_X"), PODIUM_X);
        assert_eq!(grab("var PODIUM_Z"), PODIUM_Z);
        assert!((grab("var PODIUM_YAW") - podium_yaw()).abs() < 1e-3);
        let list = |key: &str| -> Vec<f32> {
            let pat = format!("{key} = [");
            let i = js.find(&pat).unwrap_or_else(|| panic!("pet3d.js 에 {key} 가 없다"));
            let rest = &js[i + pat.len()..];
            let end = rest.find(']').unwrap_or(0);
            rest[..end]
                .split(',')
                .map(|s| s.trim().parse::<f32>().unwrap())
                .collect()
        };
        assert_eq!(list("var PODIUM_STEP_X"), PODIUM_STEP_X.to_vec());
        assert_eq!(list("var PODIUM_STEP_Y"), PODIUM_STEP_Y.to_vec());
    }

    #[test]
    fn shops_stand_side_by_side_in_one_row() {
        for k in 1..SHOP_COUNT {
            let gap = dist(shop_center(k - 1), shop_center(k));
            assert!((gap - 2.0 * SHOP_HALF_W).abs() < 0.1, "{gap}");
        }
        for k in 0..SHOP_COUNT {
            let (x, z) = shop_counter(k);
            assert!(scenery().rects.iter().all(|r| !inside_rect(x, z, r)), "카운터 {k}");
            let (cx, cz) = shop_center(k);
            assert!(scenery().rects.iter().any(|r| inside_rect(cx, cz, r)), "상점 {k} 충돌 상자");
        }
        let kinds: Vec<&str> = SHOPS.iter().map(|s| s.kind.key()).collect();
        assert_eq!(kinds, ["gear", "build", "furniture", "food", "cafe", "charge"]);
    }

    #[test]
    fn gates_east_and_west_are_open_roads() {
        for gate in [EAST_GATE, WEST_GATE] {
            for k in 0..40 {
                let r = 7.5 + k as f32 * 0.25;
                let (x, z) = polar(gate, r);
                assert!(scenery().rects.iter().all(|q| !inside_rect(x, z, q)), "gate {gate} r={r}");
            }
        }
    }

    #[test]
    fn stands_and_posts_are_free_and_on_the_ground() {
        let mut pts = vec![
            referee_post(), merchant_post(), shop_backyard(), playground_center(),
            start_point(0), start_point(1), car_start_point(0), car_start_point(1),
            car_referee_post(), garage_stand(), shop_stand(), amuse_stand(),
            ferris_stand(), carousel_stand(), coaster_stand(), coaster_exit(),
            viking_stand(), drop_stand(), bumper_stand(), harbor_stand(),
        ];
        for k in 0..8 {
            pts.push(stand_point(k));
            pts.push(car_stand_point(k));
        }
        for i in 0..10 {
            pts.push(house_stand(i));
        }
        for k in 0..SHOP_COUNT {
            pts.push(shop_counter(k));
        }
        for (x, z) in pts {
            let mut p = [x, 0.0, z];
            assert!(on_ground(p), "({x},{z})");
            assert!(scenery().rects.iter().all(|r| !inside_rect(x, z, r)), "({x},{z}) 건물 안");
            push_out(&mut p);
            assert!(dist((p[0], p[2]), (x, z)) < 0.9, "({x},{z}) → ({},{})", p[0], p[2]);
        }
    }

    #[test]
    fn the_garage_and_tuning_shop_sit_between_the_two_tracks() {
        for (cx, cz) in [(GARAGE_CX, GARAGE_CZ), (SHOP_CX, SHOP_CZ)] {
            // 타원 트랙보다 서쪽, 자동차 서킷보다 동쪽.
            assert!(cx < TRACK_CX - TRACK_AX, "차고가 타원 트랙 안쪽: {cx}");
            let mut near = f32::MAX;
            for i in 0..300 {
                let (x, z) = circuit_point(i as f32 / 300.0);
                near = near.min(((x - cx).powi(2) + (z - cz).powi(2)).sqrt());
            }
            assert!(near > CAR_HALF_WIDTH + 1.0, "서킷과 겹친다: {near}");
        }
        let mut prev = f32::MIN;
        for k in 0..GARAGE_BAYS {
            let (x, z, _) = garage_bay(k);
            assert!((x - (GARAGE_CX - GARAGE_HALF_D - 1.4)).abs() < 1e-3);
            assert!(z > prev);
            prev = z;
        }
        for (x, z) in [garage_door(), shop_door(), garage_stand(), shop_stand()] {
            assert!(scenery().rects.iter().all(|r| !inside_rect(x, z, r)), "({x},{z})");
        }
    }

    #[test]
    fn the_amusement_park_holds_rides_in_the_north() {
        // 4배로 키운 놀이공원은 **북쪽** — 남쪽 가장자리도 마을 타원보다 북쪽이다.
        assert!(AMUSE_CZ + AMUSE_B < VILLAGE_CZ - HOUSE_RZ - 4.0, "놀이공원이 마을과 겹친다");
        // v4.2.0 — 면적 정확히 4배(가로 2배 · 세로 2배).
        assert!((AMUSE_A - 80.0).abs() < 1e-3 && (AMUSE_B - 45.0).abs() < 1e-3, "4배 크기가 아니다");
        assert!(amuse_inside(FERRIS_CX, FERRIS_CZ));
        assert!(amuse_inside(CAROUSEL_CX, CAROUSEL_CZ));
        assert!(amuse_inside(COASTER_STATION.0, COASTER_STATION.1));
        assert!(amuse_inside(BUMPER.0, BUMPER.1));
        assert!(amuse_inside(VIKING.0, VIKING.1));
        assert!(amuse_inside(DROP_TOWER.0, DROP_TOWER.1));
        assert!(amuse_inside(ROSE_GARDEN.0, ROSE_GARDEN.1));
        assert!(amuse_inside(SPLASH_PAD.0, SPLASH_PAD.1));
        assert!(amuse_inside(AMUSE_GATE_X, AMUSE_GATE_Z));
        let hi = COASTER_CTRL.iter().map(|p| p.2).fold(0.0f32, f32::max);
        let lo = COASTER_CTRL.iter().map(|p| p.2).fold(f32::MAX, f32::min);
        assert!(hi - lo > 5.0, "롤러코스터에 오르내림이 없다");
        assert!(hi > 15.0, "2배로 늘린 트랙에 높은 구간이 없다");
        for &(x, z, _) in COASTER_CTRL.iter() {
            assert!(on_ground([x, 0.0, z]), "레일이 대지 밖: ({x},{z})");
            assert!(amuse_inside(x, z) || (x - AMUSE_CX).abs() < AMUSE_R + 2.0);
        }
        assert_eq!(FERRIS_CABINS, 12);
    }

    /// v4.2.0 — 놀이기구는 서로 겹치지 않는다(광장·관람차·회전목마·범프카·바이킹·드롭).
    #[test]
    fn the_rides_do_not_overlap_each_other() {
        let circles = [
            ("plaza", AMUSE_PLAZA, AMUSE_PLAZA_R),
            ("ferris", (FERRIS_CX, FERRIS_CZ), FERRIS_R + 3.0),
            ("carousel", (CAROUSEL_CX, CAROUSEL_CZ), CAROUSEL_R + 2.6),
            ("viking", VIKING, 11.0),
            ("drop", DROP_TOWER, 4.6),
            ("rose", ROSE_GARDEN, ROSE_R + 1.2),
            ("splash", SPLASH_PAD, SPLASH_R + 0.6),
        ];
        for i in 0..circles.len() {
            for j in i + 1..circles.len() {
                let (na, a, ra) = circles[i];
                let (nb, b, rb) = circles[j];
                let d = dist(a, b);
                assert!(d > ra + rb, "{na}·{nb} 가 겹칩니다: {d}");
            }
        }
        // 범프카 경기장(사각형)도 그 어느 원과도 떨어져 있다.
        for (name, c, r) in circles.iter() {
            let nearest = (
                (c.0 - BUMPER.0).abs() - BUMPER_HALF_W,
                (c.1 - BUMPER.1).abs() - BUMPER_HALF_D,
            );
            let gap = nearest.0.max(nearest.1).max(0.0);
            assert!(gap > *r, "범프카 장과 {name} 가 겹칩니다: {gap} < {r}");
        }
    }

    /// v4.2.0 — 범프카 경기장은 넓고 비어 있으며(22~24 × 16~18), 네 벽은 동쪽만 트여 있다.
    #[test]
    fn the_bumper_arena_is_wide_and_clear() {
        assert!((BUMPER_HALF_W * 2.0 - 23.0).abs() < 2.0, "경기장 가로");
        assert!((BUMPER_HALF_D * 2.0 - 17.0).abs() < 2.0, "경기장 세로");
        // 경기장 안쪽은 건물·나무 같은 장애물이 없다(차가 가로지른다).
        for r in scenery().rects.iter() {
            let inside = (r.cx - BUMPER.0).abs() < BUMPER_HALF_W
                && (r.cz - BUMPER.1).abs() < BUMPER_HALF_D;
            // 자기 네 벽은 당연히 안쪽 — 그것만 허용한다.
            assert!(
                !inside || (r.half_w <= WALL_T || r.half_d <= WALL_T),
                "경기장 안에 장애물: ({},{}) {}x{}",
                r.cx, r.cz, r.half_w, r.half_d
            );
        }
        for c in scenery().circles.iter() {
            let inside = (c.0 - BUMPER.0).abs() < BUMPER_HALF_W && (c.1 - BUMPER.1).abs() < BUMPER_HALF_D;
            assert!(!inside, "경기장 안에 장애물 원: {c:?}");
        }
        // 8대가 모두 경기장 안에서만 달린다(벽 밖으로 나가지 않는다).
        for k in 0..BUMPER_CARS {
            for step in 0..120 {
                let (p, _) = bumper_car_pose(step as f32 * 0.7, k);
                assert!(
                    (p[0] - BUMPER.0).abs() < BUMPER_HALF_W && (p[2] - BUMPER.1).abs() < BUMPER_HALF_D,
                    "범프카 {k} 가 경기장 밖: {p:?}"
                );
            }
        }
    }

    /// v4.2.0 — 롤러코스터 트랙이 예전(124m)의 **약 2배**로 늘었다.
    #[test]
    fn the_coaster_track_is_twice_as_long() {
        let mut len = 0.0f32;
        let n = 2000;
        let mut prev = coaster_point(0.0);
        for k in 1..=n {
            let p = coaster_point(k as f32 / n as f32);
            len += ((p[0] - prev[0]).powi(2) + (p[2] - prev[2]).powi(2)).sqrt();
            prev = p;
        }
        assert!(len > 220.0 && len < 280.0, "트랙 길이 {len} — 2배(약 248m)가 아니다");
    }

    /// v4.2.0 — 롤러코스터에 **내려오는 길**이 생겼고 공원 보행로와 걸어서 이어진다.
    #[test]
    fn the_coaster_has_a_way_down_to_the_park_path() {
        let (ex, ez) = coaster_exit();
        assert!(amuse_inside(ex, ez), "하차 통로가 공원 밖: ({ex},{ez})");
        assert!(on_ground([ex, 0.0, ez]));
        assert!(scenery().rects.iter().all(|r| !inside_rect(ex, ez, r)), "하차 통로가 건물 안");
        let path = route(coaster_exit(), (AMUSE_CX * 0.0 + 8.0, -47.0));
        assert!(!path.is_empty(), "하차 통로에서 광장까지 길이 없다");
        let path2 = route(coaster_stand(), coaster_exit());
        assert!(!path2.is_empty(), "승강장·하차장이 이어지지 않는다");
    }

    /// v4.2.0 — 항구는 강 기슬, 유람선은 강물 안에서만 다니며 정박 구간에 멈춘다.
    #[test]
    fn the_harbor_sits_on_the_river_and_the_cruise_stays_in_the_water() {
        assert!(on_ground([HARBOR_STAND.0, 0.0, HARBOR_STAND.1]), "항구 대기 자리가 땅 밖");
        assert!(river_distance(HARBOR_STAND.0, HARBOR_STAND.1) > RIVER_HALF_W - 4.0, "항구가 물에 잠겼다");
        assert!(river_distance(HARBOR_STAND.0, HARBOR_STAND.1) < RIVER_HALF_W + 14.0, "항구가 강에서 너무 멀다");
        assert!(scenery().rects.iter().all(|r| !inside_rect(HARBOR_STAND.0, HARBOR_STAND.1, r)));
        // 배는 정박지·항로 모두 강물 안(폭 안)에 있다.
        let mut far = 0.0f32;
        let mut docked = 0;
        for step in 0..600 {
            let t = step as f32 * CRUISE_CYCLE / 600.0;
            let (p, _) = cruise_pose(t);
            let d = river_distance(p[0], p[2]);
            far = far.max(d);
            if ((p[0] - SHIP_DOCK.0).powi(2) + (p[2] - SHIP_DOCK.1).powi(2)).sqrt() < 0.5 {
                docked += 1;
            }
        }
        assert!(far < RIVER_HALF_W - SHIP_HALF_W, "유람선이 물가로 나갔다: {far}");
        assert!(docked > 10, "정박 구간이 없다: {docked}");
        // 갑판 좌석은 배 위 높이에 있다.
        let (seat, _) = cruise_seat(0.0, 0);
        assert!(seat[1] > 1.0, "갑판 높이");
        assert!((seat[0] - SHIP_DOCK.0).abs() < SHIP_LEN, "좌석이 배에서 멀다");
    }

    #[test]
    fn fifteen_homes_sit_on_one_ring_without_touching() {
        // v3.4 — 마을 10채 + 역할 로봇 5채가 **한 타원**(24° 간격)에 고르게 앉는다.
        let mut seen: Vec<(f32, f32)> = Vec::new();
        for slot in 0..HOUSE_COUNT {
            let (x, z) = slot_center(slot);
            let a = slot_angle(slot);
            let (s, c) = a.sin_cos();
            // 타원 위의 점인가: (dx/rx)² + (dz/rz)² = 1
            let ex = (x - VILLAGE_CX) / HOUSE_RX;
            let ez = (z - VILLAGE_CZ) / HOUSE_RZ;
            assert!((ex - s).abs() < 1e-3 && (ez - c).abs() < 1e-3, "slot {slot}");
            // 집은 공원 잔디보다 바깥에 있다.
            assert!((x - VILLAGE_CX).powi(2) / (HOUSE_RX * PARK_K).powi(2)
                + (z - VILLAGE_CZ).powi(2) / (HOUSE_RZ * PARK_K).powi(2) > 1.0, "슬롯 {slot} 집이 공원 안에 있다");
            for s2 in seen.iter() {
                assert!(dist(*s2, (x, z)) > 3.9, "집이 붙었다: {slot}");
            }
            seen.push((x, z));
            let (sx, sz) = slot_stand(slot);
            let mut p = [sx, 0.0, sz];
            assert!(on_ground(p), "집 앞 {slot}");
            assert!(scenery().rects.iter().all(|q| !inside_rect(sx, sz, q)), "집 앞 {slot}");
            push_out(&mut p);
            assert!(dist((p[0], p[2]), (sx, sz)) < 1e-3, "집 앞이 겹친다 {slot}");
            assert!(scenery().rects.iter().any(|q| inside_rect(x, z, q)), "집 충돌 상자 {slot}");
        }
        // 이웃한 집 사이 간격 — 타원 둘레를 따라 넉넉하다(최소 6m).
        let mut gaps = Vec::new();
        for slot in 0..HOUSE_COUNT {
            gaps.push(dist(slot_center(slot), slot_center((slot + 1) % HOUSE_COUNT)));
        }
        let lo = gaps.iter().cloned().fold(f32::MAX, f32::min);
        let hi = gaps.iter().cloned().fold(0.0f32, f32::max);
        assert!(lo > 6.0, "집 사이가 너무 좁다: {lo}");
        assert!(hi / lo < 2.2, "간격이 고르지 않다: {lo}~{hi}");
        // 단지(역할 로봇) 집도 같은 타원 위에 번갈아 앉는다.
        for i in 0..DISTRICT_COUNT {
            let (x, z) = district_center(i);
            let ex = (x - VILLAGE_CX) / HOUSE_RX;
            let ez = (z - VILLAGE_CZ) / HOUSE_RZ;
            assert!((ex * ex + ez * ez - 1.0).abs() < 1e-3, "단지 {i}");
            let (sx, sz) = district_stand(i);
            assert!(scenery().rects.iter().all(|q| !inside_rect(sx, sz, q)), "단지 집 앞 {i}");
        }
        assert!(DISTRICT_CAPACITY > DISTRICT_COUNT);
    }

    /// v3.4 — 15채 집 현관 앞이 **원형 광장**과 상가까지 걸어서 이어진다(경유점 길).
    #[test]
    fn every_home_walks_to_the_central_plaza_and_the_shops() {
        let plaza = polar(0.0, PLAZA_RADIUS - 1.0);
        let shop = shop_counter(3);
        for slot in 0..HOUSE_COUNT {
            let stand = slot_stand(slot);
            let path = route(stand, plaza);
            assert!(!path.is_empty(), "slot {slot}: 광장까지 길이 없다");
            for p in path.iter().take(path.len() - 1) {
                assert!(walkable_at(p.0, p.1), "slot {slot}: 길 점이 막혔다 {p:?}");
            }
            // 타원 둘레를 따라 돌아가므로 먼 집은 150m쯤이다(직선 80m).
            let mut len = 0.0;
            let mut prev = stand;
            for p in route(stand, shop) {
                len += dist(prev, p);
                prev = p;
            }
            assert!(len < 160.0, "slot {slot}: 상가까지 너무 멀리 돈다 {len}");
        }
        // 광장 둘레(타일)는 트여 있다 — 분수만 막는다.
        for k in 0..24 {
            let a = k as f32 / 24.0 * TAU;
            let p = polar(a, PLAZA_RADIUS - 0.8);
            assert!(walkable_at(p.0, p.1), "광장 안이 막혔다 {a}");
        }
    }

    /// v3.5 — 집 앞 순환 오솔길이 **15채 현관 앞을 모두 지나고**, 공원 안에는 4방향
    /// 오솔길만 있다(바퀴살 15갈래는 없다). 화면(town.js)의 값도 엔진과 묶어 둔다.
    #[test]
    fn the_house_lane_passes_every_door_without_radial_spokes() {
        let lane: Vec<(f32, f32)> = (0..=240).map(|k| lane_point(k as f32 / 240.0 * TAU)).collect();
        for slot in 0..HOUSE_COUNT {
            let stand = slot_stand(slot);
            let best = lane.iter().map(|p| dist(*p, stand)).fold(f32::MAX, f32::min);
            assert!(best < 1.1, "slot {slot}: 현관 앞이 오솔길에서 {best} m");
        }
        // 집 앞(0.895)에서 집 사이(0.845)로 물결친다.
        assert!((lane_k(0.0) - LANE_K_DOOR).abs() < 0.02);
        assert!((lane_k(HOUSE_STEP * 0.5) - LANE_K_GAP).abs() < 0.02);
        // 네 갈래 오솔길은 광장 테두리 → 순환 오솔길로 이어지고, 그 사이가 휜다.
        for i in 0..TRAILS.len() {
            let a0 = TRAILS[i].0;
            let s = trail_point(i, 0.0);
            let e = trail_point(i, 1.0);
            let mid = trail_point(i, 0.5);
            assert!((dist(s, (VILLAGE_CX, VILLAGE_CZ)) - (PLAZA_RADIUS + 0.25)).abs() < 1e-2);
            assert!(dist(e, lane_point(a0)) < 1e-2, "오솔길 {i} 끝이 순환 오솔길에 닿지 않는다");
            // 가운데가 직선에서 1m 넘게 벗어난다(완만한 곡선).
            let straight = ((s.0 + e.0) * 0.5, (s.1 + e.1) * 0.5);
            assert!(dist(mid, straight) > 1.0, "오솔길 {i} 가 직선이다");
        }
        // 화면(town.js)의 물결·오솔길 값이 엔진과 같다.
        let town = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../android/app/src/main/assets/town.js"
        ))
        .expect("town.js");
        let grab = |key: &str| -> f32 {
            let pat = format!(" {key} = ");
            let i = town
                .find(&pat)
                .unwrap_or_else(|| panic!("town.js 에 {key} 가 없다"));
            let rest = &town[i + pat.len()..];
            let end = rest
                .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
                .unwrap_or(rest.len());
            rest[..end].parse().unwrap_or_else(|_| panic!("town.js {key} 숫자"))
        };
        assert_eq!(grab("LANE_DOOR_K"), LANE_K_DOOR, "LANE_DOOR_K");
        assert_eq!(grab("LANE_GAP_K"), LANE_K_GAP, "LANE_GAP_K");
        assert!(town.contains("var TRAILS = [[12, 2.0, 1.2], [84, -1.8, 1.1], [204, 1.6, 1.0], [276, -1.6, 1.1]];"));
    }

    #[test]
    fn layout_json_lists_every_structure() {
        let j = layout_json();
        assert!(j.starts_with('{') && j.ends_with('}'));
        assert_eq!(j.matches("\"owner\":").count(), 10);
        assert_eq!(j.matches("\"counter\":").count(), SHOP_COUNT);
        for name in ["씽씽 장비", "뚝딱 건축", "포근 가구", "냠냠 마트", "달콤 카페", "번쩍 충전소"] {
            assert!(j.contains(name), "{name}");
        }
        for key in [
            "\"version\":7", "\"factory\":{", "\"bank\":{", "\"district\":{", "\"spots\":[",
            "\"queue\":[", "\"garage\":{", "\"tuning\":{", "\"amuse\":{", "\"coaster\":{",
            "\"rails\":[", "\"circuit\":{", "\"kind\":\"oval\"", "\"kind\":\"s\"",
        ] {
            assert!(j.contains(key), "{key}");
        }
        assert!(j.contains("심판집") && j.contains("은행장집") && j.contains("새 이웃 A동"));
        assert!(scenery().trees.len() > 30, "{}", scenery().trees.len());
    }
}

#[cfg(test)]
mod dbg_tmp3 {
    #[test]
    fn probe_stand() {
        for (name, pt) in [("shop_stand", super::shop_stand()), ("garage_stand", super::garage_stand())] {
            let mut p = [pt.0, 0.0, pt.1];
            super::push_out(&mut p);
            println!("{name} raw={pt:?} pushed=({:.2},{:.2}) moved={:.2}", p[0], p[2],
                ((p[0]-pt.0).powi(2)+(p[2]-pt.1).powi(2)).sqrt());
            for r in super::scenery().rects.iter() {
                if super::inside_rect(pt.0, pt.1, r) { println!("  inside RECT cx={:.2} cz={:.2} hw={:.2} hd={:.2} ang={:.2}", r.cx, r.cz, r.half_w, r.half_d, r.angle); }
            }
            for c in super::scenery().circles.iter() {
                let d = ((c.0-pt.0).powi(2)+(c.1-pt.1).powi(2)).sqrt();
                if d < c.2 + 0.5 { println!("  near CIRCLE {c:?} d={d:.2}"); }
            }
        }
    }
}


