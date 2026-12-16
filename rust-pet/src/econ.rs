//! 마을 경제 `v2.0.0` — 지갑(보유 금액·예금·대출·집 10단계·로봇 부품·자동차·장비·가구·전적),
//! **맨몸 달리기(타원)** 와 **자동차 1:1 레이싱(S자 서킷)** 두 종류의 내기와 응원 배당 정산,
//! 상가 6곳의 구매 판단, 차고의 자동차 구매·수리소의 부품/차량 튜닝, 놀이공원 입장,
//! 협동조합 공장의 순환 정산·배당, 마을 은행의 예금·대출, 알바, 거래 장부.
//!
//! 이 모듈은 **순수 계산만** 한다(좌표 이동·생활 틱은 `world.rs`, 좌표는 `layout.rs`).
//! 그래야 돈이 새거나 사라지지 않는지를 단위 테스트로 바로 확인할 수 있다.
//!
//! * 10마리 로봇은 각자 `1,000만 원`으로 시작한다. 심판·상인·은행장·새 이웃도 따로 잔고를 갖는다.
//! * 내기 판돈은 두 로봇이 각자 걸고, 이긴 쪽이 판돈 전부에서 심판 수수료를 뺀 상금을 받는다.
//! * 관전 로봇의 응원 투자는 **파리뮤추얼** — 이긴 쪽에 건 사람들이 진 쪽 응원금을 나눠 갖는다.
//! * 상가 6곳: 장비점·건축사무소·가구점·마트·카페·충전소. 물건값의 **82%는 협동조합 공장 금고**로,
//!   **18%만 상인(장돌) 수수료**로 간다. 금고가 차면 마을 로봇 모두에게 **배당**으로 돌아간다.
//! * **마을 은행**: 예금에 이자를 주고, 집·장비를 살 때 모자란 돈을 대출해 준다(상환은 이자 포함).
//! * **닫힌 경제**: 알바비는 허공에서 생기지 않고 고용주(상인·심판·공장 금고·은행)가 자기 지갑에서
//!   준다. 모두 바닥일 때만 마을 지원금이 나온다(장부에 따로 남는다).
//! * 경주 속도는 출발 순간 고정되지 않는다 — **체력**이 떨어지고 **막판 스퍼트**가 터져 역전이 난다.

use std::f32::consts::PI;

pub use crate::layout::{
    car_lap_length, car_referee_post, car_stand_point, car_start_point, car_track_point, car_yaw,
    circuit_curvature, referee_post, stand_point, start_point, track_point, track_yaw, CAR_LAPS,
    CAR_LAP_LENGTH, LAP_LENGTH,
};

/// 마을 로봇 한 마리의 시작 자본 — 1,000만 원.
pub const START_MONEY: i64 = 10_000_000;
/// 심판 로봇의 시작 잔고(수수료로 불어나고 트랙 정비 알바비로 풀린다).
pub const REFEREE_START: i64 = 2_500_000;
/// 상인 로봇의 시작 잔고(수수료가 쌓이고 배달·정리 알바비로 풀린다).
pub const MERCHANT_START: i64 = 4_000_000;
/// 은행장 금고의 시작 자본 — 예금 이자를 여기서 낸다.
pub const BANK_START: i64 = 6_000_000;
/// 이 아래로 떨어지면 알바를 뛰는 선.
pub const POOR_LINE: i64 = 500_000;
/// 상점에서 사고도 남겨 두는 생활비.
pub const RESERVE: i64 = 400_000;
/// 알바 한 번의 품삯.
pub const JOB_PAY: i64 = 180_000;
/// 공장·상점 자발적 알바는 조금 더 준다(더 벌고 싶은 로봇이 스스로 나선다).
pub const SIDE_JOB_PAY: i64 = 240_000;
/// 판돈 하한·상한 — 잔고의 5%를 걸되 이 범위로 자른다.
pub const STAKE_MIN: i64 = 200_000;
pub const STAKE_MAX: i64 = 1_000_000;
/// 응원 투자 하한·상한 — 잔고의 2.5%.
pub const CHEER_MIN: i64 = 50_000;
pub const CHEER_MAX: i64 = 100_000;
/// 심판 수수료 4% (판돈), 응원 배당 수수료 5% (진 쪽 응원금).
pub const FEE_BPS: i64 = 400;
pub const CHEER_FEE_BPS: i64 = 500;
// ---------------------------------------------------------------- 그랑프리 (v4.1.0)

/// 그랑프리 참가 인원 — 4·6·8마리(짝수 그리드).
pub const GRAND_MIN: usize = 4;
pub const GRAND_MAX: usize = 8;
/// 그랑프리 참가비 — 참가상·상금의 밑돈이 된다.
pub const GRAND_ENTRY: i64 = 250_000;
/// 협동조합 후원금 — 그랑프리 상금에 이만큼을 보탠다(전력 판매·공장 금고에서).
pub const GRAND_SPONSOR: i64 = 2_400_000;
/// 그랑프리 상금 몫(1·2·3위 = 45% · 22% · 11%, 나머지 22% 는 참가상 균등).
pub const GRAND_SHARE_BPS: [i64; 3] = [3800, 1800, 900];
/// 참가상 몫(1~3위를 뺀 나머지에게 균등 분배).
pub const GRAND_ENTRY_SHARE_BPS: i64 = 3500;
/// 그랑프리도 이만큼 걸러 한 번씩 열린다(초).
pub const GRAND_INTERVAL: f32 = 2_700.0;

// ---------------------------------------------------------------- 자동차 경기 배속 (v4.1.2 → v4.1.4)

/// 자동차 경주(1:1·그랑프리)의 시뮬레이션 배속 — 이제 **1배속**(실제 속도 그대로).
///
/// v4.1.2~4.1.3 은 45바퀴를 폰에서 5분 안에 보여 주려고 5배속으로 돌렸다. 그래서 차가 화면에서
/// 초속 40~125m 로 지나가 `휙휙` 트랙을 돌았다(사용자: "걸어가는 속력보다 한 서너 배 빨라야지").
/// v4.1.4 는 차 속도를 보행의 **3~4배인 초속 6~10.5m** 로 낮추고 바퀴 수도 줄여
/// **10~15분**에 끝나는 레이스로 만들었었다. v4.2.2 는 차 최고 속도를 그때의 **2배**
/// (초속 12~21m)로 올리고, 바퀴 수도 18~36바퀴로 맞춰 전체 경기 시간(10~15분)은 그대로 둔다.
pub const CAR_RACE_SCALE: f32 = 1.0;

/// 상가 판매 대금 중 상인(장돌)이 갖는 수수료 몫 — 18%. 나머지 82%는 협동조합 공장 금고로.
pub const FACTORY_FEE_BPS: i64 = 1_800;
/// 공장 금고가 이만큼 쌓이면 마을 로봇들에게 배당한다.
pub const FACTORY_VAULT_GOAL: i64 = 1_200_000;
/// 은행 — 예금 이자율(지급 주기마다 0.35%) · 대출 이자율(상환 시 0.9%).
pub const DEPOSIT_RATE_BPS: i64 = 350;
pub const LOAN_RATE_BPS: i64 = 900;
/// 예금·대출의 최소 단위.
pub const DEPOSIT_MIN: i64 = 300_000;
pub const LOAN_MIN: i64 = 600_000;
pub const LOAN_MAX: i64 = 8_000_000;

/// 집 단계 이름 — 1단계 텐트에서 10단계 스마트 타워까지.
pub const HOUSE_NAMES: [&str; 10] = [
    "텐트",
    "오두막",
    "연립주택",
    "타운하우스",
    "단독주택",
    "2층 주택",
    "테라스 하우스",
    "정원 저택",
    "별장",
    "스마트 타워",
];
/// 집 **모양** 템플릿 30종 — 단계(`house` 1..10)와 따로, 로봇이 성향에 맞는 모양을 고른다.
/// 화면(`assets/houses.js` 의 30가지 빌더·`MV.HOUSE_STYLE_NAMES`)과 **순서까지 1:1**로 맞춘다.
pub const HOUSE_STYLES: [&str; 30] = [
    "아담 오두막",
    "기와집",
    "다락방 2층집",
    "테라스 하우스",
    "유리 온실집",
    "통나무 산장",
    "돔 하우스",
    "모던 큐브",
    "한옥 처마집",
    "시계탑 저택",
    "초가집",
    "벽돌 2층집",
    "북유럽 빨간집",
    "검은 박공집",
    "파란 지붕집",
    "층층 다락집",
    "아치 창집",
    "돌담 집",
    "발코니 탑집",
    "베란다 별장",
    // v4.2.0 — 개성 있는 집 10종 추가(총 30종)
    "등대 하우스",
    "풍차 코티지",
    "트리하우스",
    "수상 방갈로",
    "성 탑집",
    "복층 모던 빌라",
    "눈꽃 이글루",
    "우물 마당집",
    "난로 굴뚝집",
    "별빛 천문대집",
];

/// 집 모양 이름.
pub fn house_style_name(style: u8) -> &'static str {
    HOUSE_STYLES[(style as usize).min(HOUSE_STYLES.len() - 1)]
}

/// 가게(0..6)에서 **실제로 파는 품목** — 이름·값·효과. 로봇이 사는 값과 같은 표에서 만든다
/// (화면의 상점 목록과 경제 데이터가 어긋나지 않게).
pub fn shop_goods(shop: usize) -> Vec<(&'static str, i64, String)> {
    let mut out: Vec<(&'static str, i64, String)> = Vec::new();
    match shop {
        // 씽씽 장비 — 맨몸 달리기 보조
        0 => {
            for g in 1..GEAR_NAMES.len() {
                out.push((
                    GEAR_NAMES[g],
                    GEAR_COST[g],
                    format!("맨몸 달리기 +{:.0}%", GEAR_SPEED[g] * 100.0),
                ));
            }
        }
        // 뚝딱 건축 — 집 단계 올리기
        1 => {
            for h in 2..=HOUSE_NAMES.len() {
                out.push((
                    HOUSE_NAMES[h - 1],
                    HOUSE_COST[h - 1],
                    format!("{}단계 · 방 {}칸", h, HOUSE_ROOM[h - 1]),
                ));
            }
        }
        // 포근 가구 — 집 안 활동
        2 => {
            for (name, key, price) in FURNITURE.iter() {
                let what = match *key {
                    "bed" => "푹 자서 기운이 빨리 찬다",
                    "plants" => "화분에 물 주기 · 마음이 편안",
                    "books" => "책 읽기 · 지식이 자란다",
                    "kitchen" => "요리하기 · 냠냠",
                    "tv" => "TV 보기 · 기분 좋아짐",
                    "piano" => "피아노 치기 · 흥이 난다",
                    "sofa" => "소파에서 쉬기",
                    "lamp" => "노래 듣기",
                    "aquarium" => "물고기 구경",
                    "telescope" => "별 보기",
                    "console" => "게임하기",
                    "art" => "그림 그리기",
                    _ => "집 안 활동",
                };
                out.push((name, *price, what.to_string()));
            }
        }
        // 냠냠 마트 — 먹을거리 + 취미용품
        3 => {
            for (name, price, energy) in FOODS.iter() {
                out.push((name, *price, format!("기운 +{:.0}%", energy * 100.0)));
            }
            for (name, price, _skill, mood) in HOBBIES.iter() {
                out.push((name, *price, format!("기분 +{:.0}%", mood * 100.0)));
            }
        }
        // 달콤 카페 — 음료·디저트
        4 => {
            for (name, price) in DRINKS.iter() {
                out.push((name, *price, "기분이 좋아져요".to_string()));
            }
        }
        // 번쩍 충전소
        5 => out.push(("배터리 충전", CHARGE_PRICE, "배터리를 가득 채운다".to_string())),
        _ => {}
    }
    out
}

/// 성향에 맞는 집 모양 고르기 — 집을 올릴 때마다 이 중 하나를 다시 고른다.
/// 같은 성향이라도 `seed` 로 네 가지 중 하나가 나와 이웃집과 겹치지 않는다(v4.1.6 — 20종).
pub fn pick_house_style(key: &str, seed: u32) -> u8 {
    // v4.2.0 — 모양이 30종으로 늘어 성향마다 여섯 가지 중 하나(새 모양도 섞어 넣었다).
    let set: [u8; 6] = match key {
        "sleepy" | "easygoing" => [0, 6, 10, 15, 26, 28],
        "hungry" | "caring" | "affectionate" => [1, 8, 12, 19, 27, 23],
        "lively" | "curious" => [7, 2, 14, 13, 22, 29],
        "mischief" => [2, 9, 18, 16, 20, 24],
        "strict" => [3, 9, 11, 17, 25, 21],
        _ => [5, 4, 10, 12, 20, 22],
    };
    set[(seed as usize) % set.len()]
}

/// 집을 다음 단계로 올리는 값 — `HOUSE_COST[i]` 는 i단계 집을 가진 로봇이 다음 단계로 가는 값.
pub const HOUSE_COST: [i64; 10] = [
    0,
    400_000,
    900_000,
    1_600_000,
    2_600_000,
    4_000_000,
    6_000_000,
    9_000_000,
    14_000_000,
    22_000_000,
];

// ---------------------------------------------------------------- 로봇 부품 · 자동차

/// 로봇 몸 부품(달리기용 발·관절·모터) 등급 이름 — 0 기본, 4 레이싱 다리.
pub const PART_NAMES: [&str; 5] = ["기본 관절", "강화 발", "스프링 다리", "터보 관절", "레이싱 다리"];
/// 부품 값 — 다음 등급으로 가는 값.
pub const PART_COST: [i64; 5] = [0, 350_000, 900_000, 1_800_000, 3_200_000];
/// 부품이 올려 주는 맨몸 달리기 속도(배율 보너스).
pub const PART_SPEED: [f32; 5] = [0.0, 0.07, 0.15, 0.24, 0.34];
/// 부품이 올려 주는 맨몸 가속·지구력.
pub const PART_ACCEL: [f32; 5] = [0.0, 0.08, 0.16, 0.26, 0.36];

/// 자동차 등급 이름 — 0 없음(걸어 다님), 1 스쿠터 … 6 슈퍼카.
pub const CAR_NAMES: [&str; 7] = ["없음", "스쿠터", "경차", "세단", "스포츠카", "랠리카", "슈퍼카"];
/// 자동차 값 — `CAR_COST[grade]` 는 그 등급 차를 사는 값.
pub const CAR_COST: [i64; 7] = [0, 250_000, 800_000, 1_800_000, 4_000_000, 7_200_000, 13_000_000];
/// 자동차의 최고 속도(m/s) — 등급이 높을수록 빠르다.
///
/// v4.1.4 는 보행의 **3~4배인 초속 6~10.5m**로 낮췄지만(v4.2.1: 스쿠터 6.0 · 경차 6.8 ·
/// 세단 7.6 · 스포츠카 8.5 · 랠리카 9.4 · 슈퍼카 10.5), v4.2.2 는 경주 속도를 **2배**로 올렸다.
/// 스쿠터 12.0 · 경차 13.6 · 세단 15.2 · 스포츠카 17.0 · 랠리카 18.8 · 슈퍼카 21.0 m/s.
pub const CAR_TOP: [f32; 7] = [0.0, 12.0, 13.6, 15.2, 17.0, 18.8, 21.0];
/// 자동차의 코너링 그립(횡가속도 g) — 등급이 높을수록 코너를 빨리 돈다.
pub const CAR_GRIP: [f32; 7] = [0.0, 0.55, 0.68, 0.8, 1.0, 1.15, 1.32];
/// 자동차의 가속(m/s²).
pub const CAR_ACCEL: [f32; 7] = [0.0, 4.0, 5.0, 6.0, 7.5, 8.5, 10.0];

/// 차량 모터 등급 — 0 순정, 4 터보.
pub const MOTOR_NAMES: [&str; 5] = ["순정 모터", "튜닝 모터", "스포츠 모터", "레이싱 모터", "터보 모터"];
pub const MOTOR_COST: [i64; 5] = [0, 400_000, 1_100_000, 2_600_000, 5_200_000];
/// 모터가 올려 주는 최고 속도 보너스(배율)와 가속 보너스.
pub const MOTOR_TOP: [f32; 5] = [0.0, 0.06, 0.13, 0.21, 0.32];
pub const MOTOR_ACCEL: [f32; 5] = [0.0, 0.10, 0.20, 0.34, 0.50];

/// 바퀴(타이어) 등급 — 0 순정, 4 슬릭.
pub const TIRE_NAMES: [&str; 5] = ["순정 타이어", "그립 타이어", "스포츠 타이어", "세미슬릭", "슬릭 타이어"];
pub const TIRE_COST: [i64; 5] = [0, 300_000, 800_000, 1_900_000, 3_800_000];
/// 타이어가 올려 주는 그립 보너스(배율).
pub const TIRE_GRIP: [f32; 5] = [0.0, 0.08, 0.17, 0.27, 0.40];

/// 수리소에서 로봇을 수리(배터리·관절 정비)하는 값.
pub const REPAIR_PRICE: i64 = 60_000;
/// 수리하면 차오르는 기운.
pub const REPAIR_ENERGY: f32 = 0.85;
/// 놀이공원 입장료 — 한 번 놀고 나면 기운·기분이 회복된다.
pub const PARK_TICKET: i64 = 30_000;
/// 놀이공원에 놀러 간 로봇이 채우는 기운.
pub const PARK_ENERGY: f32 = 0.30;
/// 집 단계별로 들여놓을 수 있는 가구 수.
pub const HOUSE_ROOM: [u32; 10] = [2, 3, 4, 5, 6, 7, 8, 9, 10, 12];
/// 트랙 장비 이름 — 없음 → 운동화 → 터보칩 → 부스터 → 워프코어.
pub const GEAR_NAMES: [&str; 5] = ["없음", "운동화", "터보칩", "부스터", "워프코어"];
/// 장비 값.
pub const GEAR_COST: [i64; 5] = [0, 500_000, 1_200_000, 2_400_000, 4_200_000];
/// 장비가 올려 주는 트랙 속도(배율 보너스).
pub const GEAR_SPEED: [f32; 5] = [0.0, 0.06, 0.13, 0.21, 0.30];

/// 가구 — (이름, 키, 값). 집 안 활동이 이것으로 정해진다. (앞의 6개는 예전 저장과 같은 순서)
pub const FURNITURE: [(&str, &str, i64); 12] = [
    ("침대", "bed", 300_000),
    ("화분", "plants", 200_000),
    ("책장", "books", 250_000),
    ("주방", "kitchen", 400_000),
    ("TV", "tv", 600_000),
    ("피아노", "piano", 1_200_000),
    ("소파", "sofa", 550_000),
    ("스탠드", "lamp", 180_000),
    ("어항", "aquarium", 700_000),
    ("망원경", "telescope", 900_000),
    ("게임기", "console", 800_000),
    ("미술 도구", "art", 350_000),
];

/// 마트 먹을거리 — (이름, 값, 채워 주는 기운).
pub const FOODS: [(&str, i64, f32); 6] = [
    ("김밥", 8_000, 0.18),
    ("도시락", 12_000, 0.24),
    ("과일 바구니", 15_000, 0.30),
    ("샌드위치", 10_000, 0.21),
    ("떡볶이", 9_000, 0.19),
    ("삼겹살 세트", 22_000, 0.40),
];
/// 카페 메뉴 — (이름, 값).
pub const DRINKS: [(&str, i64); 6] = [
    ("아이스티", 5_000),
    ("초코라떼", 7_000),
    ("딸기 케이크", 9_000),
    ("레몬에이드", 5_500),
    ("크루아상", 6_500),
    ("티라미수", 8_500),
];
/// 취미용품 — 마트(3)에서 판다. (이름, 값, 채워 주는 기운, 기분 좋아지는 정도)
pub const HOBBIES: [(&str, i64, f32, f32); 6] = [
    ("연 만들기", 18_000, 0.05, 0.16),
    ("보드게임", 35_000, 0.04, 0.20),
    ("카메라 필름", 28_000, 0.03, 0.18),
    ("기타 줄", 22_000, 0.03, 0.17),
    ("퍼즐", 16_000, 0.02, 0.12),
    ("화방 물감", 26_000, 0.03, 0.19),
];
/// 충전소 배터리 충전 한 번 값(가득 찰 때까지).
pub const CHARGE_PRICE: i64 = 6_000;

// ---------------------------------------------------------------- 지갑

/// 로봇 한 마리의 살림 — 보유 금액·예금·대출·집 단계·부품·자동차·장비·가구·전적.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wallet {
    pub money: i64,
    /// 1 = 텐트 … 10 = 스마트 타워
    pub house: u8,
    /// 집 모양 템플릿 0..10 (`HOUSE_STYLES`) — 단계와 따로 고른다
    pub style: u8,
    /// 0 = 없음, 1 = 운동화, 2 = 터보칩, 3 = 부스터, 4 = 워프코어 (맨몸 달리기 보조)
    pub gear: u8,
    /// 로봇 몸 부품 등급 0..4 (발·관절·모터) — 맨몸 달리기
    pub parts: u8,
    /// 자동차 등급 0..6 — 0 이면 걸어 다닌다
    pub car: u8,
    /// 차량 모터 등급 0..4
    pub motor: u8,
    /// 바퀴(타이어) 등급 0..4
    pub tires: u8,
    /// 가진 가구(비트 i = FURNITURE[i])
    pub furniture: u16,
    pub wins: u16,
    pub races: u16,
    pub jobs: u16,
    /// 은행에 맡긴 예금(현금과 따로 센다)
    pub deposit: i64,
    /// 은행에서 빌린 대출 잔액(상환 전)
    pub loan: i64,
    /// 1:1 자동차 레이싱 전적(따로 센다)
    pub car_wins: u16,
    pub car_races: u16,
}

impl Wallet {
    pub fn new(money: i64) -> Self {
        Wallet {
            money,
            house: 1,
            style: 0,
            gear: 0,
            parts: 0,
            car: 0,
            motor: 0,
            tires: 0,
            furniture: 0,
            wins: 0,
            races: 0,
            jobs: 0,
            deposit: 0,
            loan: 0,
            car_wins: 0,
            car_races: 0,
        }
    }

    /// 로봇 몸 부품 이름.
    pub fn part_name(&self) -> &'static str {
        PART_NAMES[self.parts.min(4) as usize]
    }

    /// 보유 차종 이름(없으면 "걸어 다님").
    pub fn car_name(&self) -> &'static str {
        if self.car == 0 {
            "걸어 다님"
        } else {
            CAR_NAMES[self.car.min(6) as usize]
        }
    }

    pub fn motor_name(&self) -> &'static str {
        MOTOR_NAMES[self.motor.min(4) as usize]
    }

    pub fn tire_name(&self) -> &'static str {
        TIRE_NAMES[self.tires.min(4) as usize]
    }

    /// 차를 몰고 다니는가(차가 있으면 이동이 빠르다).
    pub fn has_car(&self) -> bool {
        self.car > 0
    }

    /// 다음 부품 등급의 값.
    pub fn next_part_cost(&self) -> Option<i64> {
        (self.parts < 4).then(|| PART_COST[self.parts as usize + 1])
    }

    /// 다음 차 등급의 값(슈퍼카면 None).
    pub fn next_car_cost(&self) -> Option<i64> {
        (self.car < 6).then(|| CAR_COST[self.car as usize + 1])
    }

    /// 다음 모터 등급의 값(차가 있어야 의미가 있다).
    pub fn next_motor_cost(&self) -> Option<i64> {
        (self.car > 0 && self.motor < 4).then(|| MOTOR_COST[self.motor as usize + 1])
    }

    /// 다음 타이어 등급의 값.
    pub fn next_tire_cost(&self) -> Option<i64> {
        (self.car > 0 && self.tires < 4).then(|| TIRE_COST[self.tires as usize + 1])
    }

    /// 맨몸 달리기 속도 보너스(장비 + 부품).
    pub fn foot_bonus(&self) -> f32 {
        GEAR_SPEED[self.gear.min(4) as usize] + PART_SPEED[self.parts.min(4) as usize]
    }

    /// 자동차의 최고 속도(m/s) — 등급 + 모터.
    pub fn car_top_speed(&self) -> f32 {
        if self.car == 0 {
            return 0.0;
        }
        CAR_TOP[self.car.min(6) as usize] * (1.0 + MOTOR_TOP[self.motor.min(4) as usize])
    }

    /// 자동차의 코너링 그립(g) — 등급 + 타이어.
    pub fn car_grip(&self) -> f32 {
        if self.car == 0 {
            return 0.0;
        }
        CAR_GRIP[self.car.min(6) as usize] * (1.0 + TIRE_GRIP[self.tires.min(4) as usize])
    }

    /// 자동차의 가속(m/s²).
    pub fn car_accel(&self) -> f32 {
        if self.car == 0 {
            return 0.0;
        }
        CAR_ACCEL[self.car.min(6) as usize] * (1.0 + MOTOR_ACCEL[self.motor.min(4) as usize])
    }

    pub fn house_name(&self) -> &'static str {
        HOUSE_NAMES[(self.house.clamp(1, 10) - 1) as usize]
    }

    pub fn gear_name(&self) -> &'static str {
        GEAR_NAMES[self.gear.min(4) as usize]
    }

    pub fn has(&self, item: usize) -> bool {
        item < FURNITURE.len() && self.furniture & (1 << item) != 0
    }

    pub fn furniture_count(&self) -> u32 {
        (self.furniture & 0x0fff).count_ones()
    }

    /// 지금 집에 더 들일 수 있는 가구 수.
    pub fn room_left(&self) -> u32 {
        HOUSE_ROOM[(self.house.clamp(1, 10) - 1) as usize].saturating_sub(self.furniture_count())
    }

    /// 다음 집 단계의 값(스마트 타워면 None).
    pub fn next_house_cost(&self) -> Option<i64> {
        if self.house >= 10 {
            None
        } else {
            Some(HOUSE_COST[self.house.clamp(1, 9) as usize])
        }
    }

    /// 다음 장비의 값(워프코어면 None).
    pub fn next_gear_cost(&self) -> Option<i64> {
        if self.gear >= 4 {
            None
        } else {
            Some(GEAR_COST[self.gear as usize + 1])
        }
    }

    /// 다음에 들일 가구(목록 순서대로) — 자리가 없거나 다 있으면 None.
    pub fn next_furniture(&self) -> Option<usize> {
        if self.room_left() == 0 {
            return None;
        }
        (0..FURNITURE.len()).find(|&i| !self.has(i))
    }

    /// 승률(0..1). 아직 경기가 없으면 0.5 로 본다.
    pub fn win_rate(&self) -> f32 {
        if self.races == 0 {
            0.5
        } else {
            self.wins as f32 / self.races as f32
        }
    }

    /// 장비가 올려 주는 트랙 속도 보너스.
    pub fn speed_bonus(&self) -> f32 {
        GEAR_SPEED[self.gear.min(4) as usize]
    }

    /// 현금 + 예금 − 대출. (집·장비·가구 값은 빼고)
    pub fn liquid(&self) -> i64 {
        self.money + self.deposit - self.loan
    }

    /// 집·부품·자동차·장비·가구 값까지 더한 자산 — 순위표에 쓴다.
    pub fn worth(&self) -> i64 {
        let mut v = self.liquid();
        for t in 1..self.house.clamp(1, 10) as usize {
            v += HOUSE_COST[t];
        }
        for g in 1..=self.gear.min(4) as usize {
            v += GEAR_COST[g];
        }
        for p in 1..=self.parts.min(4) as usize {
            v += PART_COST[p];
        }
        for c in 1..=self.car.min(6) as usize {
            v += CAR_COST[c];
        }
        for m in 1..=self.motor.min(4) as usize {
            v += MOTOR_COST[m];
        }
        for t in 1..=self.tires.min(4) as usize {
            v += TIRE_COST[t];
        }
        for (i, f) in FURNITURE.iter().enumerate() {
            if self.has(i) {
                v += f.2;
            }
        }
        v
    }
}

/// 이 로봇이 걸 판돈 — 잔고의 5%, 20만~100만 원.
pub fn stake_for(money: i64) -> i64 {
    (money / 20).clamp(STAKE_MIN, STAKE_MAX)
}

/// 응원 투자 금액 — 잔고의 2.5%, 5만~10만 원.
pub fn cheer_for(money: i64) -> i64 {
    (money / 40).clamp(CHEER_MIN, CHEER_MAX)
}

// ---------------------------------------------------------------- 내기

/// 트랙에서 벌어지는 내기 한 판의 단계.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// 제안을 받아들여 둘이 트랙으로 걸어가는 중
    Call,
    /// 출발선에서 달리는 중
    Run,
    /// 결승 — 심판 판정과 정산이 끝나 결과를 보여 주는 중
    Done,
}

impl Phase {
    pub fn key(self) -> &'static str {
        match self {
            Phase::Call => "call",
            Phase::Run => "run",
            Phase::Done => "done",
        }
    }
}

/// 관전 로봇 한 마리의 응원 투자.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cheer {
    /// 응원한 로봇
    pub who: usize,
    /// 어느 주자에게 걸었나 (0 = a, 1 = b)
    pub on: u8,
    pub amount: i64,
}

/// 경기 종류 — 맨몸 달리기(타원 트랙) / 자동차 1:1 레이싱(S자 서킷).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackKind {
    /// 타원 트랙 — 로봇이 맨몸으로 달린다(로봇 부품 + LLM).
    Foot,
    /// S자 서킷 — 자기 차를 몰고 달린다(차 등급·튜닝 + LLM).
    Car,
}

impl TrackKind {
    pub fn key(self) -> &'static str {
        match self {
            TrackKind::Foot => "foot",
            TrackKind::Car => "car",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            TrackKind::Foot => "맨몸 달리기",
            TrackKind::Car => "자동차 레이싱",
        }
    }

    /// 한 바퀴 길이(m).
    pub fn lap_len(self) -> f32 {
        match self {
            TrackKind::Foot => LAP_LENGTH,
            TrackKind::Car => CAR_LAP_LENGTH,
        }
    }

    /// 몇 바퀴 도는가.
    pub fn laps(self) -> u8 {
        match self {
            TrackKind::Foot => 1,
            TrackKind::Car => CAR_LAPS,
        }
    }

    /// 화면 배속 — 엔진이 실제 시간 대비 이만큼 빠르게 달린다(자동차만).
    ///
    /// v4.1.4 부터 자동차도 **1배속**이다. v4.2.2 는 `CAR_TOP` 을 2배로 올려 차가 더 빠르게
    /// 달리고, `laps_for` 가 필드 속도에 맞춰 18~36바퀴를 골라 10~15분 레이스를 지킨다.
    pub fn pace_scale(self) -> f32 {
        match self {
            // 맨몸 그랑프리는 20~30바퀴라 조금만 빠르게(1.25배) 보여 준다.
            TrackKind::Foot => 1.25,
            TrackKind::Car => CAR_RACE_SCALE,
        }
    }

    /// 진행도 → 좌표(차선 반영).
    pub fn point(self, p: f32, lane: f32) -> (f32, f32) {
        match self {
            TrackKind::Foot => track_point(p, lane),
            TrackKind::Car => car_track_point(p, lane),
        }
    }

    /// 진행도 → 좌표, 차선을 **미터**로 준다(경주차 전용 — v4.1.4).
    pub fn point_offset(self, p: f32, offset_m: f32) -> (f32, f32) {
        match self {
            TrackKind::Foot => track_point(p, offset_m / crate::layout::LANE_OFFSET),
            TrackKind::Car => crate::layout::car_track_at(p, offset_m),
        }
    }

    /// 진행도 → 달리는 방향 yaw.
    pub fn yaw(self, p: f32) -> f32 {
        match self {
            TrackKind::Foot => track_yaw(p),
            TrackKind::Car => car_yaw(p),
        }
    }

    /// 진행도의 곡률(1/m). 타원은 곡선이 완만해 사실상 직선으로 본다.
    pub fn curvature(self, p: f32) -> f32 {
        match self {
            TrackKind::Foot => 0.0,
            TrackKind::Car => circuit_curvature(p),
        }
    }

    pub fn start(self, slot: usize) -> (f32, f32) {
        match self {
            TrackKind::Foot => start_point(slot),
            TrackKind::Car => car_start_point(slot),
        }
    }

    pub fn referee(self) -> (f32, f32) {
        match self {
            TrackKind::Foot => referee_post(),
            TrackKind::Car => car_referee_post(),
        }
    }

    pub fn stand(self, k: usize) -> (f32, f32) {
        match self {
            TrackKind::Foot => stand_point(k),
            TrackKind::Car => car_stand_point(k),
        }
    }
}

/// 한 주자의 달리기 성향 — 출발 때 정해지지만 속도는 달리는 내내 바뀐다.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Runner {
    /// 직선 최고 속도(m/s) — 로봇이면 부품·장비, 차면 등급·모터
    pub base: f32,
    /// 가속(m/s²)
    pub accel: f32,
    /// 코너링 그립(횡가속도 g) — 차의 타이어·차종
    pub grip: f32,
    /// LLM 학습 숙련도 0..1 — 코너를 미리 보고 제동하는 판단
    pub skill: f32,
    /// 체력(0.55..1) — 낮을수록 뒤로 갈수록 처진다
    pub stamina: f32,
    /// 막판 스퍼트 세기(0..0.3)
    pub kick: f32,
    /// 스퍼트가 터지는 진행도(0.68..0.9)
    pub kick_at: f32,
    /// 속도 물결의 위상
    pub phase: f32,
    /// 지금 속도(m/s)
    pub v: f32,
}

impl Runner {
    /// 이 순간 노리는 속도 — 앞쪽 코너를 미리 보고(LLM 숙련도만큼 멀리) 제동한다.
    pub fn target(&self, kind: TrackKind, p: f32, t: f32) -> f32 {
        let _t = t;
        let look = 0.004 + self.skill * 0.030;
        let curv = kind.curvature((p + look).rem_euclid(1.0));
        let mut v = self.base;
        if curv > 1e-4 {
            // 횡가속도 한계 → 코너에서 낼 수 있는 속도
            let lat = self.grip.max(0.05) * 9.81 * (0.55 + 0.45 * self.skill.clamp(0.0, 1.0));
            v = v.min((lat / curv).sqrt());
        }
        if p >= self.kick_at {
            v *= 1.0 + self.kick * ((p - self.kick_at) / 0.07).clamp(0.0, 1.0);
        }
        // 체력이 약한 주자는 뒤로 갈수록 처지고, 컨디션 물결이 오르내린다 — 역전이 나는 이유.
        let fatigue = 1.0 - (1.0 - self.stamina) * 0.75 * p.clamp(0.0, 1.0);
        let wobble = 1.0 + 0.035 * (_t * 1.7 + self.phase).sin() + 0.02 * (_t * 0.9 + self.phase * 2.0).sin();
        (v * fatigue * wobble).max(0.8)
    }

    /// dt 초 달린다 — 가속·제동은 그립만큼만. 지금 속도를 돌려준다.
    pub fn step(&mut self, kind: TrackKind, p: f32, t: f32, dt: f32) -> f32 {
        let want = self.target(kind, p, t);
        let rate = if want > self.v { self.accel.max(0.5) } else { self.accel.max(0.5) * 1.7 };
        let dv = (want - self.v).clamp(-rate * dt, rate * dt);
        self.v = (self.v + dv).max(0.8);
        self.v
    }

    /// 지금 순간 속도(m/s).
    pub fn pace(&self, _p: f32, _t: f32) -> f32 {
        self.v
    }
}

/// 길이 대신 **시간**으로 레이스를 정한다 — 이 필드 속도면 몇 바퀴를 돌아야 10~15분인가.
///
/// 고정 바퀴 수로는 필드 속도에 따라 경기 길이가 크게 달라진다. 그래서 필드의 평균 속도를
/// 보고 **18~36바퀴** 사이에서 고른다 — 느린 판은 짧게, 빠른 판은 길게(v4.2.2).
/// 2배속이 되며 가속·코너 감속 손실이 커져 실제 경기 시간이 예상보다 10% 안팎 길어지므로
/// 목표를 780초 → 720초(12분)로 잡아 실제 10~15분 안에 넉넉히 들어오게 했다.
const CAR_RACE_TARGET: f32 = 720.0;

/// `speed`(필드 평균 m/s)면 몇 바퀴를 도는가 — 목표 12분, 18~36바퀴.
pub fn laps_for(kind: TrackKind, speed: f32) -> u8 {
    match kind {
        TrackKind::Foot => kind.laps(),
        TrackKind::Car => {
            let v = speed.max(3.0);
            let n = (CAR_RACE_TARGET * v / kind.lap_len().max(1.0)).round() as i32;
            n.clamp(
                crate::layout::CAR_LAPS_MIN as i32,
                crate::layout::CAR_LAPS_MAX as i32,
            ) as u8
        }
    }
}

/// 이 주자가 이 트랙을 도는 **실제 평균 속도**(m/s) — 직선·코너 60군데의 목표 속도를 모은다.
///
/// 최고 속도만 보면 코너가 많은 서킷에서 실제보다 15~20% 높게 나온다(타이어가 없으면 특히).
pub fn expected_lap_speed(kind: TrackKind, r: &Runner) -> f32 {
    let n = 60;
    let mut sum = 0.0f32;
    for k in 0..n {
        sum += r.target(kind, k as f32 / n as f32, 0.0);
    }
    sum / n as f32
}

/// 주자들의 실제 평균 속도로 바퀴 수를 정한다 — 10~15분.
pub fn laps_for_runners(kind: TrackKind, runners: &[Runner]) -> u8 {
    if runners.is_empty() {
        return laps_for(kind, 0.0);
    }
    let mean = runners.iter().map(|r| expected_lap_speed(kind, r)).sum::<f32>() / runners.len() as f32;
    laps_for(kind, mean)
}

/// 서킷 차선 · 충돌 회피 (v4.1.4)
//
// 경주차는 이제 **차선 위를 달린다**. 차선은 중심선에서 −1.9 · 0 · +1.9 m 세 개이고,
// 트랙 반폭 3.4 m 안에서 차체(폭 1.4 m)가 흰 선을 밟지 않는 자리다(`layout::CAR_LANE_*`).//
// 빠른 차가 느린 차 뒤에 붙으면 빈 옆 차선으로 부드럽게 비켜 추월하고, 옆도 막혔으면
// 앞차 속도에 맞춰 따라간다. 그래도 한 틱(0.5초)에 6~10m 를 가므로 마지막에는 **자리로
// 밀어내는 안전장치**(`keep_apart` 의 마지막 단계)가 두 차의 바운딩 박스가 절대 겹치지
// 않게 한다 — 3D 화면이 받는 좌표가 이 값이므로 화면에서도 겹치지 않는다.

/// 앞차가 이 거리 안에 들어오면 따라가며 살핀다(m).
const CAR_FOLLOW_AHEAD: f32 = 16.0;
/// 이보다 가까우면 앞차 속도에 맞춰 속도를 줄인다(차체 길이 + 여유).
const CAR_FOLLOW_BRAKE: f32 = 5.0;
/// 옆 차선으로 나갈 때 그 차선 **뒤**에 비워야 하는 거리(m).
const CAR_SIDE_BEHIND: f32 = 2.6;
/// 옆 차선 **앞**에 최소로 비워야 하는 거리(m) — 차체 길이 + 여유.
const CAR_SIDE_AHEAD: f32 = 4.4;

/// `k`번째 차가 지금 차선에서 옆으로 비켜 갈 만한 차선 — 그 차선의 앞 여유가 가장 넓은 곳.
///
/// 뒤에 코앞으로 붙은 차가 있거나 앞이 차체 길이만큼도 안 비었으면 그 차선은 버린다.
fn side_lane(k: usize, lane: &[f32], progress: &[f32], lap: f32, laps: f32) -> Option<f32> {
    let body_w = crate::layout::CAR_BODY_W;
    let mut best: Option<(f32, f32)> = None;
    for i in 0..crate::layout::CAR_LANE_COUNT {
        let c = crate::layout::car_lane(i);
        if (c - lane[k]).abs() < 0.2 {
            continue; // 지금 차선
        }
        let mut ahead = f32::MAX;
        let mut behind = f32::MAX;
        for j in 0..lane.len() {
            if j == k || progress[j] >= laps {
                continue;
            }
            // 횡으로 겹치는 차만 따진다(지금 옆차선을 지나가는 중인 차 포함).
            if (lane[j] - c).abs() >= body_w + 0.2 {
                continue;
            }
            let g = (progress[j] - progress[k]) * lap;
            if g >= 0.0 {
                ahead = ahead.min(g);
            } else {
                behind = behind.min(-g);
            }
        }
        if behind < CAR_SIDE_BEHIND || ahead < CAR_SIDE_AHEAD {
            continue;
        }
        if best.map(|(a, _)| ahead > a).unwrap_or(true) {
            best = Some((ahead, c));
        }
    }
    best.map(|(_, c)| c)
}

/// 서킷 위 차들의 차선과 간격을 한 틱 정리한다.
///
/// * `progress` — 0..laps 바퀴 진행도(음수면 출발선 뒤 그리드)
/// * `speed` — 지금 속도(m/s). 앞차에 막히면 여기서 줄인다
/// * `lane` — 지금 차선 위치(m). `want` 쪽으로 `CAR_LANE_RATE` 속도로 옮겨 간다
/// * `want` — 차가 가고 싶은 차선(m). 비었으면 `lane` 그대로 둔다
///
/// 돌아온 뒤 보장되는 것: ① 모든 차선이 `±CAR_LANE_LIMIT` 안(차체가 흰 선을 밟지 않는다),
/// ② 횡으로 겹치는 두 차의 종방향 간격이 `CAR_BODY_LEN` 이상(바운딩 박스가 겹치지 않는다).
pub fn keep_apart(
    lap: f32,
    laps: f32,
    prev: &[f32],
    progress: &mut [f32],
    speed: &mut [f32],
    lane: &mut [f32],
    want: &mut [f32],
    dt: f32,
) {
    let n = progress.len().min(speed.len()).min(lane.len()).min(want.len());
    if n < 2 || lap <= 1.0 {
        return;
    }
    let body_w = crate::layout::CAR_BODY_W;
    let body_len = crate::layout::CAR_BODY_LEN;
    let limit = crate::layout::CAR_LANE_LIMIT;

    // 1) 앞차를 살핀다 — 같은 차선(횡으로 겹치는) 바로 앞 차가 있으면 추월하거나 따라간다.
    for k in 0..n {
        if progress[k] >= laps {
            continue; // 결승선을 지난 차는 트랙을 비운다(시상대로 간다).
        }
        let mut block: Option<(usize, f32)> = None;
        for j in 0..n {
            if j == k || progress[j] >= laps {
                continue;
            }
            if (lane[j] - lane[k]).abs() >= body_w + 0.05 {
                continue; // 옆 차선은 막지 않는다.
            }
            let gap = (progress[j] - progress[k]) * lap;
            if gap > 0.0 && gap < CAR_FOLLOW_AHEAD && block.map(|(_, g)| gap < g).unwrap_or(true) {
                block = Some((j, gap));
            }
        }
        match block {
            None => {
                // 막는 차가 없으면 가까운 차선으로 돌아간다.
                let cur = lane[k];
                let mut best = cur;
                let mut bd = f32::MAX;
                for i in 0..crate::layout::CAR_LANE_COUNT {
                    let c = crate::layout::car_lane(i);
                    if (c - cur).abs() < bd {
                        bd = (c - cur).abs();
                        best = c;
                    }
                }
                want[k] = best;
            }
            Some((j, gap)) => {
                // 한 틱에 지나갈 거리까지 미리 보고 제동한다(0.5초 틱에서 뒤늦지 않게).
                //  따라가는 간격은 속도에 따라 벌어진다 — 앞차와 같은 속도만 내면 차체만큼만
                //  떨어져 줄줄이 붙어 버리기 때문(추월하려면 앞이 보여야 한다).
                let brake = (crate::layout::CAR_BODY_LEN + speed[k].max(0.0) * 0.6 + dt * speed[k]).max(5.0);
                if gap < brake {
                    speed[k] = speed[k].min(speed[j]);
                }
                let faster = speed[k] > speed[j] + 0.25;
                let room = gap > body_len + 0.4;
                match if faster && room { side_lane(k, lane, progress, lap, laps) } else { None } {
                    Some(c) => want[k] = c,
                    None => want[k] = lane[k],
                }
            }
        }
        // 차선은 정해진 속도로만 옮겨 간다 — 3D 화면에서 순간이동이 없다.
        let step = crate::layout::CAR_LANE_RATE * dt.max(0.0);
        let d = want[k] - lane[k];
        lane[k] += d.clamp(-step, step);
        lane[k] = lane[k].clamp(-limit, limit);
    }

    // 2) 안전장치 — 횡으로 겹치는 차들이 서로를 통과하지 못하게 한다.
    //   한 틱에 6~10m 를 가므로 1) 만으로는 가끔 겹친다. 여기서 절대 겹치지 않게 마무리한다.
    //   순서는 **이번 틱이 시작될 때의 위치**로 정한다 — 그래야 뒤차가 앞차를 뚫고
    //   지나가며 화면에서 서로 통과하는 일이 없다(뒤차는 그 자리에서 따라가기만 한다).
    let mut order: Vec<usize> = (0..n).filter(|&k| progress[k] < laps).collect();
    order.sort_by(|&a, &b| {
        let pa = prev.get(a).copied().unwrap_or(progress[a]);
        let pb = prev.get(b).copied().unwrap_or(progress[b]);
        pb.partial_cmp(&pa).unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut ahead: Vec<usize> = Vec::with_capacity(n);
    for &k in order.iter() {
        // 앞서 세운(더 앞선) 차 중 횡으로 겹치는 차들과는 차체 길이만큼씩 떨어져야 한다.
        //   여러 차와 겹치면 그 중 **가장 가까운 제한**을 따른다(그래야 줄줄이 설 때도 안 겹친다).
        let mut ceil: Option<f32> = None;
        let mut blocker: Option<usize> = None;
        for &j in ahead.iter() {
            if (lane[j] - lane[k]).abs() >= body_w {
                continue;
            }
            // 따라가는 간격은 앞차 속도에 따라 벌어진다 — 0.6초치 안전거리.
            let need = body_len + speed[j].max(0.0) * 0.6;
            let c = progress[j] - need / lap;
            if ceil.map(|v| c < v).unwrap_or(true) {
                ceil = Some(c);
                blocker = Some(j);
            }
        }
        if let Some(c) = ceil {
            if progress[k] > c {
                let was = progress[k];
                progress[k] = c;
                // 밀려난 만큼 속도도 줄인다(다음 틱에 다시 박지 않게).
                if let Some(j) = blocker {
                    if was > c + 1e-4 {
                        speed[k] = speed[k].min(speed[j]);
                    }
                }
            }
        }
        ahead.push(k);
    }
}

/// 1:1 내기 한 판 — 맨몸 달리기(타원) 또는 자동차 레이싱(S자 서킷).
#[derive(Clone, Debug)]
pub struct Race {
    pub seq: u64,
    pub a: usize,
    pub b: usize,
    pub phase: Phase,
    /// 맨몸 달리기 / 자동차 레이싱
    pub kind: TrackKind,
    /// 몇 바퀴 도는가(자동차는 45바퀴 · 맨몸은 한 바퀴)
    pub laps: u8,
    /// 지금 단계에서 흐른 시간(초)
    pub t: f32,
    /// 0..laps 바퀴 진행도
    pub progress: [f32; 2],
    /// 지금 순간 속도(m/s) — 화면 중계용
    pub speed: [f32; 2],
    /// 차선 위치(m, 중심선 기준) — 자동차만 쓴다(v4.1.4)
    pub lanes: [f32; 2],
    /// 가고 싶은 차선(m) — 빈 옆 차선으로 비켜 추월할 때 바뀐다
    pub want: [f32; 2],
    pub runners: [Runner; 2],
    /// 두 주자가 건 판돈(같은 값)
    pub stake: i64,
    pub bets: Vec<Cheer>,
    pub winner: Option<u8>,
    /// 화면·중계에 띄울 한 줄
    pub note: String,
    /// 제안한 쪽 (0 = a)
    pub proposer: u8,
    /// 지금 앞선 주자(0/1)
    pub leader: u8,
    /// 선두가 바뀐 횟수(역전)
    pub lead_changes: u16,
    /// 스퍼트가 터졌는가
    pub kicked: [bool; 2],
}

impl Race {
    pub fn new(seq: u64, a: usize, b: usize, stake: i64, proposer: u8, kind: TrackKind) -> Self {
        let r = Runner {
            base: 4.0,
            accel: 3.0,
            grip: 1.0,
            skill: 0.0,
            stamina: 0.8,
            kick: 0.1,
            kick_at: 0.8,
            phase: 0.0,
            v: 0.0,
        };
        Race {
            seq,
            a,
            b,
            phase: Phase::Call,
            kind,
            laps: kind.laps(),
            t: 0.0,
            progress: [0.0, 0.0],
            speed: [r.base; 2],
            // 두 주자는 좌우로 한 차선씩 비켜 선다 — 차체가 겹치지 않는다.
            //  (자동차는 미터, 맨몸 달리기는 타원 트랙 차선 폭 기준)
            lanes: [
                if kind == TrackKind::Car { crate::layout::CAR_LANE_STEP * 0.5 } else { 0.36 },
                if kind == TrackKind::Car { -crate::layout::CAR_LANE_STEP * 0.5 } else { -0.36 },
            ],
            want: [
                if kind == TrackKind::Car { crate::layout::CAR_LANE_STEP * 0.5 } else { 0.36 },
                if kind == TrackKind::Car { -crate::layout::CAR_LANE_STEP * 0.5 } else { -0.36 },
            ],
            runners: [r, r],
            stake,
            bets: Vec::new(),
            winner: None,
            note: String::new(),
            proposer,
            leader: 0,
            lead_changes: 0,
            kicked: [false; 2],
        }
    }

    /// 슬롯(0/1) → 로봇 id
    pub fn racer(&self, slot: usize) -> usize {
        if slot == 0 {
            self.a
        } else {
            self.b
        }
    }

    pub fn slot_of(&self, id: usize) -> Option<usize> {
        if id == self.a {
            Some(0)
        } else if id == self.b {
            Some(1)
        } else {
            None
        }
    }

    /// 이번 바퀴 안의 진행도(0..1) — 화면 중계·곡률 계산용.
    pub fn lap_phase(&self, slot: usize) -> f32 {
        self.progress[slot].rem_euclid(1.0)
    }

    /// 몇 바퀴째인가(1부터).
    pub fn lap_no(&self, slot: usize) -> u8 {
        ((self.progress[slot].floor() as i32) + 1).clamp(1, self.laps as i32) as u8
    }

    /// 달리는 중 한 틱을 진행한다. 결승선을 먼저 지난 주자가 있으면 그 슬롯을 돌려준다.
    ///
    /// `dt` 는 **실제로 흔른 시간**이다(0.5초 틱). 배속은 `TrackKind::pace_scale()` 이 정한다
    /// — v4.1.4 부터는 자동차도 1배속(실제 속도 그대로)이다.
    /// 역전(초반 15% 이후 선두 교체)이 나면 `lead_changes` 가 오른다.
    pub fn run(&mut self, dt: f32) -> Option<u8> {
        self.t += dt;
        let scale = if self.kind == TrackKind::Car {
            CAR_RACE_SCALE
        } else {
            1.0
        };
        self.step(dt * scale)
    }

    /// `dt`(시뮬레이션 속) 초를 달린다 — 시간은 세지 않는다(`run` 이 센다).
    pub fn step(&mut self, dt: f32) -> Option<u8> {
        let lap = self.kind.lap_len().max(1.0);
        let prev = self.progress;
        for s in 0..2 {
            let p = self.progress[s].rem_euclid(1.0);
            let v = self.runners[s].step(self.kind, p, self.t, dt);
            self.speed[s] = v;
            self.progress[s] += v / lap * dt;
            if self.progress[s].rem_euclid(1.0) >= self.runners[s].kick_at && !self.kicked[s] {
                self.kicked[s] = true;
            }
        }
        // 자동차는 차선 위에서 달린다 — 트랙 폭 안, 서로 겹치지 않게(v4.1.4).
        if self.kind == TrackKind::Car {
            let laps = self.laps as f32;
            keep_apart(
                lap,
                laps,
                &prev,
                &mut self.progress,
                &mut self.speed,
                &mut self.lanes,
                &mut self.want,
                dt,
            );
            for s in 0..2 {
                self.runners[s].v = self.speed[s].max(0.6);
            }
        }
        let lead = if self.progress[0] >= self.progress[1] { 0 } else { 1 };
        if lead != self.leader {
            if self.progress[0].max(self.progress[1]) > 0.06 {
                self.lead_changes += 1;
            }
            self.leader = lead;
        }
        if self.progress[0] >= self.laps as f32 || self.progress[1] >= self.laps as f32 {
            Some(lead)
        } else {
            None
        }
    }
}

/// 출발 그리드 `k`번의 (차선 m, 진행도) — 차선을 나눠 타고 같은 차선은 한 줄씩 뒤로.
pub fn grid_start(kind: TrackKind, n: usize, k: usize, lap: f32) -> (f32, f32) {
    let n = n.max(2);
    if kind != TrackKind::Car {
        // 맨몸 달리기 — 타원 트랙 폭 안에서 좌우로만 나눠 선다(예전 그랑프리와 같은 자리).
        let lane = (k.min(n - 1) as f32 / (n - 1) as f32 - 0.5) * 0.72;
        return (lane, 0.0);
    }
    let per_lane = crate::layout::CAR_LANE_COUNT;
    let slot = k % per_lane;
    let row = k / per_lane;
    let lane = if n >= per_lane {
        crate::layout::car_lane(slot)
    } else {
        // 두세 대면 가운데를 비우고 좌우로만 나눠 선다.
        (slot as f32 - (n as f32 - 1.0) * 0.5) * crate::layout::CAR_LANE_STEP
    };
    (lane, -(row as f32) * crate::layout::CAR_GRID_GAP / lap.max(1.0))
}

/// 그랑프리 한 판 — 4~8마리가 도는 마을 최대 경기(v4.1.0).
///
/// 바퀴 수는 자동차 40~50바퀴 · 맨몸 20~30바퀴(v4.1.2).
///
/// 1:1 내기(`Race`)와 달리 여럿이 한꺼번에 달리고, 심판(휘슬)이 출발·랩·판정·시상을 맡는다.
/// 상금은 참가비 + 협동조합 후원금으로 만들고 1·2·3위 차등 + 참가상으로 나눈다.
#[derive(Clone, Debug)]
pub struct GrandPrix {
    pub seq: u64,
    pub phase: Phase,
    pub kind: TrackKind,
    /// 몇 바퀴(20~30)
    pub laps: u8,
    /// 참가 로봇 id (그리드 순서)
    pub entrants: Vec<usize>,
    pub runners: Vec<Runner>,
    /// 0..laps 진행도
    pub progress: Vec<f32>,
    pub speed: Vec<f32>,
    /// 차선 위치(m, 중심선 기준) — 자동차만 쓴다(v4.1.4)
    pub lanes: Vec<f32>,
    /// 가고 싶은 차선(m) — 추월할 때 바뀐다
    pub want: Vec<f32>,
    /// 이 대회에서 흐른 시간
    pub t: f32,
    /// 화면·중계 한 줄
    pub note: String,
    /// 참가비(한 명당)
    pub entry: i64,
    /// 협동조합 후원금(실제로 금고에서 빠져나간 금액)
    pub sponsor: i64,
    /// 결승선을 통과한 순서(그리드 번호)
    pub finish: Vec<usize>,
    /// 심판에게 건 응원
    pub bets: Vec<Cheer>,
    pub winner: Option<usize>,
    pub lead_changes: u16,
}

impl GrandPrix {
    pub fn new(seq: u64, entrants: Vec<usize>, kind: TrackKind, laps: u8, entry: i64) -> Self {
        let n = entrants.len().max(2);
        let lap = kind.lap_len().max(1.0);
        let mut progress = vec![0.0; n];
        let mut lanes = vec![0.0; n];
        // 출발 그리드 — 차선을 앞차와 나눠 타고, 같은 차선에서는 한 줄씩 뒤로 물러선다.
        //   (v4.1.4 전에는 여덟 대를 모두 같은 자리에 세워 차체가 서로 겹쳤다.)
        for k in 0..n {
            let (l, p) = grid_start(kind, n, k, lap);
            lanes[k] = l;
            progress[k] = p;
        }
        GrandPrix {
            seq,
            phase: Phase::Call,
            kind,
            // 자동차 그랑프리는 18~36바퀴(10~15분, v4.2.2), 맨몸 달리기는 20~30바퀴.
            laps: match kind {
                TrackKind::Car => laps.clamp(crate::layout::CAR_LAPS_MIN, crate::layout::CAR_LAPS_MAX),
                TrackKind::Foot => laps.clamp(20, 30),
            },
            entrants,
            runners: vec![Race::new(0, 0, 0, 0, 0, kind).runners[0]; n],
            progress,
            speed: vec![0.0; n],
            lanes: lanes.clone(),
            want: lanes,
            t: 0.0,
            note: String::new(),
            entry,
            sponsor: 0,
            finish: Vec::new(),
            bets: Vec::new(),
            winner: None,
            lead_changes: 0,
        }
    }

    pub fn count(&self) -> usize {
        self.entrants.len()
    }

    /// 총상금 — 참가비 전부 + 후원금.
    pub fn purse(&self) -> i64 {
        self.entry * self.count() as i64 + self.sponsor
    }

    /// 심판(휘슬) 진행 수수료 — 총상금의 4%.
    pub fn fee(&self) -> i64 {
        self.purse() * FEE_BPS / 10_000
    }

    /// 결승 순서별 상금 — 1·2·3위는 차등(45%·22%·11%), 나머지는 참가상(22% 균등).
    /// 나눠떨어지지 않는 나머지는 우승자에게 붙여 **합이 정확히 상금 풀**이 되게 한다.
    pub fn shares(&self) -> Vec<i64> {
        let n = self.count();
        let pool = (self.purse() - self.fee()).max(0);
        let mut out = vec![0i64; n];
        if n == 0 {
            return out;
        }
        let top = GRAND_SHARE_BPS.len().min(n);
        for (i, bps) in GRAND_SHARE_BPS.iter().take(top).enumerate() {
            out[i] = pool * *bps / 10_000;
        }
        let tail = n.saturating_sub(top);
        if tail > 0 {
            let given: i64 = out[..top].iter().sum();
            let tail_total = (pool - given).max(0);
            for slot in out.iter_mut().skip(top) {
                *slot = tail_total / tail as i64;
            }
            let rem = tail_total - (tail_total / tail as i64) * tail as i64;
            out[0] += rem;
        } else {
            // 참가자가 셋 이하면 남은 몫은 우승자에게.
            let given: i64 = out.iter().sum();
            out[0] += (pool - given).max(0);
        }
        out
    }

    /// `place`(0 = 우승)의 상금.
    pub fn prize(&self, place: usize) -> i64 {
        self.shares().get(place).copied().unwrap_or(0)
    }

    /// 그리드 k번의 지금 차선 위치(m) — 달리는 중에는 추월하며 바뀐다.
    pub fn lane(&self, k: usize) -> f32 {
        self.lanes.get(k).copied().unwrap_or(0.0)
    }

    /// 그리드 k번의 **출발** 차선 위치(m).
    pub fn start_lane(&self, k: usize) -> f32 {
        grid_start(self.kind, self.count(), k, self.kind.lap_len()).0
    }

    /// 그리드 k번의 **출발** 진행도(같은 차선에서 줄을 서면 음수 — 결승선 뒤).
    pub fn start_progress(&self, k: usize) -> f32 {
        grid_start(self.kind, self.count(), k, self.kind.lap_len()).1
    }

    pub fn start_of(&self, k: usize) -> (f32, f32) {
        let (lane, progress) = grid_start(self.kind, self.count(), k, self.kind.lap_len());
        self.kind.point_offset(progress, lane)
    }

    /// 이번 바퀴 안 진행도(0..1).
    pub fn lap_phase(&self, k: usize) -> f32 {
        self.progress.get(k).copied().unwrap_or(0.0).rem_euclid(1.0)
    }

    /// 몇 바퀴째인가(1부터).
    pub fn lap_no(&self, k: usize) -> u8 {
        let p = self.progress.get(k).copied().unwrap_or(0.0);
        ((p.floor() as i32) + 1).clamp(1, self.laps as i32) as u8
    }

    /// 지금 선두 그리드 번호.
    pub fn leader(&self) -> usize {
        let mut best = 0;
        for k in 1..self.count() {
            if self.progress[k] > self.progress[best] {
                best = k;
            }
        }
        best
    }

    /// dt 초 달린다. 모두 결승선을 지났으면 true. (`dt` 는 실제 흐른 시간)
    pub fn run(&mut self, dt: f32) -> bool {
        self.t += dt;
        let dt = dt * self.kind.pace_scale();
        let lap = self.kind.lap_len().max(1.0);
        let before = self.leader();
        let prev = self.progress.clone();
        for k in 0..self.count() {
            if self.progress[k] >= self.laps as f32 {
                continue;
            }
            let p = self.progress[k].rem_euclid(1.0);
            let v = self.runners[k].step(self.kind, p, self.t, dt);
            self.speed[k] = v;
            self.progress[k] += v / lap * dt;
            if self.progress[k] >= self.laps as f32 {
                self.finish.push(k);
            }
        }
        let after = self.leader();
        if after != before && self.progress[after] > 0.6 {
            self.lead_changes += 1;
        }
        // 자동차는 차선 위에서 달린다 — 트랙 폭 안, 서로 겹치지 않게(v4.1.4).
        if self.kind == TrackKind::Car {
            let laps = self.laps as f32;
            keep_apart(
                lap,
                laps,
                &prev,
                &mut self.progress,
                &mut self.speed,
                &mut self.lanes,
                &mut self.want,
                dt,
            );
            for k in 0..self.count() {
                if self.progress[k] < laps {
                    self.runners[k].v = self.speed[k].max(0.6);
                }
            }
        }
        self.finish.len() == self.count()
    }
}

/// 정산 결과 — 누가 얼마를 받고 심판이 얼마를 가져가는지.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settlement {
    /// 두 주자가 건 판돈 합계
    pub pot: i64,
    /// 심판이 가져가는 판돈 수수료
    pub fee: i64,
    /// 이긴 주자가 받는 상금
    pub prize: i64,
    /// 심판이 가져가는 응원 배당 수수료
    pub cheer_fee: i64,
    /// 응원한 로봇별 돌려받는 금액
    pub payouts: Vec<(usize, i64)>,
    /// 진 주자가 잃는 돈(= 판돈)
    pub stake: i64,
}

/// 심판 정산 — 판돈에서 수수료를 떼고, 응원 배당은 파리뮤추얼로 나눈다.
///
/// * 아무도 이긴 쪽에 걸지 않았으면 응원금은 그대로 돌려준다(수수료 없음).
/// * 진 쪽 응원금이 없으면(모두 같은 편) 응원금도 그대로 돌려준다.
/// * 나눗셈 끝전(몇 원)은 심판 수수료에 얹어 돈이 한 푼도 사라지지 않게 한다.
pub fn settle(stake: i64, winner: u8, bets: &[Cheer]) -> Settlement {
    let stake = stake.max(0);
    let pot = stake.saturating_mul(2);
    let fee = pot * FEE_BPS / 10_000;
    let prize = pot - fee;

    let total: i64 = bets.iter().map(|b| b.amount.max(0)).sum();
    let win_stake: i64 = bets
        .iter()
        .filter(|b| b.on == winner)
        .map(|b| b.amount.max(0))
        .sum();
    let lose_stake = total - win_stake;

    let mut out = Settlement {
        pot,
        fee,
        prize,
        cheer_fee: 0,
        payouts: Vec::new(),
        stake,
    };

    if win_stake > 0 && lose_stake > 0 {
        out.cheer_fee = lose_stake * CHEER_FEE_BPS / 10_000;
        let pool = lose_stake - out.cheer_fee;
        for b in bets {
            if b.on == winner && b.amount > 0 {
                // 건 돈은 돌려받고, 진 쪽 응원금을 건 비율대로 나눠 갖는다.
                out.payouts
                    .push((b.who, b.amount + pool * b.amount / win_stake));
            }
        }
        let paid: i64 = out.payouts.iter().map(|(_, v)| *v).sum();
        out.cheer_fee += total - out.cheer_fee - paid; // 끝전
    } else {
        // 맞힌 사람이 없거나 모두 같은 편 — 건 돈만 그대로 돌려준다.
        for b in bets {
            if b.amount > 0 {
                out.payouts.push((b.who, b.amount));
            }
        }
    }
    out
}

/// 내기 제안을 받아들일 확률 — 성격·기운·잔고·최근 승률·친밀도를 본다.
///
/// 상대가 훨씬 세 보이거나(승률 차) 판돈이 잔고에 비해 크면 꺼린다.
pub fn accept_score(
    my_win_rate: f32,
    rival_win_rate: f32,
    energy: f32,
    money: i64,
    stake: i64,
    affinity: f32,
    key: &str,
    skill: f32,
) -> f32 {
    let mut s = 0.26;
    s += race_urge(key) * 0.42;
    s += (energy.clamp(0.0, 1.0) - 0.45) * 0.55;
    s += (money as f32 / START_MONEY as f32).clamp(0.0, 1.0) * 0.14;
    s += affinity.clamp(0.0, 1.0) * 0.22;
    // 학습한 로봇은 자기 실력을 더 잘 알고 겁이 적다.
    s += skill.clamp(0.0, 1.0) * 0.10;
    s -= (rival_win_rate - my_win_rate).max(0.0) * 1.5;
    if stake * 5 > money {
        s -= 0.45;
    }
    s.clamp(0.0, 0.97)
}

/// 성격별로 내기를 걸고 싶어 하는 정도 (0..1).
pub fn race_urge(key: &str) -> f32 {
    match key {
        "lively" => 0.95,
        "mischief" => 0.9,
        "curious" => 0.6,
        "strict" => 0.55,
        "hungry" => 0.5,
        "affectionate" => 0.4,
        "caring" => 0.34,
        "easygoing" => 0.32,
        "timid" => 0.22,
        _ => 0.15, // sleepy
    }
}

/// 성격별로 상가에 들르고 싶어 하는 정도.
pub fn shop_urge(key: &str) -> f32 {
    match key {
        "strict" => 1.35,
        "hungry" => 1.3,
        "curious" => 1.2,
        "lively" => 1.15,
        "affectionate" => 1.05,
        "caring" => 0.95,
        "mischief" => 0.9,
        "timid" => 0.85,
        "easygoing" => 0.7,
        _ => 0.6, // sleepy
    }
}

/// 성격별 카페 사랑 — v1.4.2 에서는 카페 쏠림을 줄이려고 조금 낮췄다.
pub fn cafe_urge(key: &str) -> f32 {
    match key {
        "affectionate" => 1.1,
        "caring" => 0.95,
        "easygoing" => 0.9,
        "curious" => 0.8,
        "hungry" => 0.75,
        "lively" => 0.65,
        "sleepy" => 0.65,
        "timid" => 0.5,
        "mischief" => 0.55,
        _ => 0.45, // strict
    }
}

/// 성격별 마트·집 꾸미기 사랑 — 카페 대신 마트·가구점으로 발길을 돌린다.
pub fn home_urge(key: &str) -> f32 {
    match key {
        "caring" => 1.5,
        "easygoing" => 1.4,
        "sleepy" => 1.3,
        "timid" => 1.2,
        "strict" => 1.2,
        "affectionate" => 1.1,
        "curious" => 1.05,
        "hungry" => 1.0,
        "lively" => 0.95,
        _ => 0.9, // mischief
    }
}

/// 성격별 막판 스퍼트 성향(0..1).
pub fn kick_urge(key: &str) -> f32 {
    match key {
        "lively" => 0.95,
        "mischief" => 0.85,
        "strict" => 0.7,
        "curious" => 0.6,
        "hungry" => 0.55,
        "affectionate" => 0.5,
        "caring" => 0.45,
        "timid" => 0.4,
        "easygoing" => 0.3,
        _ => 0.25,
    }
}

// ---------------------------------------------------------------- 상가

/// 상가에서 사는 것. 어느 가게인지는 [`Purchase::shop`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purchase {
    Gear(u8),
    House(u8),
    Furniture(u8),
    Food(u8),
    Drink(u8),
    /// 마트에서 사는 취미용품
    Hobby(u8),
    /// 충전소에서 배터리를 가득 채운다
    Charge,
}

impl Purchase {
    pub fn name(self) -> &'static str {
        match self {
            Purchase::Gear(g) => GEAR_NAMES[g.min(4) as usize],
            Purchase::House(h) => HOUSE_NAMES[(h.clamp(1, 10) - 1) as usize],
            Purchase::Furniture(f) => FURNITURE[(f as usize).min(FURNITURE.len() - 1)].0,
            Purchase::Food(f) => FOODS[(f as usize).min(FOODS.len() - 1)].0,
            Purchase::Drink(d) => DRINKS[(d as usize).min(DRINKS.len() - 1)].0,
            Purchase::Hobby(h) => HOBBIES[(h as usize).min(HOBBIES.len() - 1)].0,
            Purchase::Charge => "배터리 충전",
        }
    }

    pub fn price(self) -> i64 {
        match self {
            Purchase::Gear(g) => GEAR_COST[g.min(4) as usize],
            Purchase::House(h) => HOUSE_COST[(h.clamp(1, 10) - 1) as usize],
            Purchase::Furniture(f) => FURNITURE[(f as usize).min(FURNITURE.len() - 1)].2,
            Purchase::Food(f) => FOODS[(f as usize).min(FOODS.len() - 1)].1,
            Purchase::Drink(d) => DRINKS[(d as usize).min(DRINKS.len() - 1)].1,
            Purchase::Hobby(h) => HOBBIES[(h as usize).min(HOBBIES.len() - 1)].1,
            Purchase::Charge => CHARGE_PRICE,
        }
    }

    /// 파는 가게(layout::SHOPS 의 id) — 장비 0 · 건축 1 · 가구 2 · 마트 3 · 카페 4 · 충전소 5.
    pub fn shop(self) -> usize {
        match self {
            Purchase::Gear(_) => 0,
            Purchase::House(_) => 1,
            Purchase::Furniture(_) => 2,
            Purchase::Food(_) => 3,
            Purchase::Hobby(_) => 3,
            Purchase::Drink(_) => 4,
            Purchase::Charge => 5,
        }
    }

    /// 지갑에 반영한다(돈은 부르는 쪽이 옮긴다).
    pub fn apply(self, w: &mut Wallet) {
        match self {
            Purchase::Gear(g) => w.gear = g.min(4),
            Purchase::House(h) => w.house = h.clamp(1, 10),
            Purchase::Furniture(f) => w.furniture |= 1 << (f as usize).min(FURNITURE.len() - 1),
            Purchase::Food(_) | Purchase::Drink(_) | Purchase::Hobby(_) | Purchase::Charge => {}
        }
    }

    /// 사면 기운이 얼마나 차는가.
    pub fn energy(self) -> f32 {
        match self {
            Purchase::Food(f) => FOODS[(f as usize).min(FOODS.len() - 1)].2,
            Purchase::Drink(_) => 0.08,
            Purchase::Hobby(h) => HOBBIES[(h as usize).min(HOBBIES.len() - 1)].2,
            _ => 0.0,
        }
    }

    /// 사면 기분이 얼마나 좋아지는가(0..1) — 대부분은 0.
    pub fn joy(self) -> f32 {
        match self {
            Purchase::Hobby(h) => HOBBIES[(h as usize).min(HOBBIES.len() - 1)].3,
            Purchase::Furniture(_) => 0.12,
            _ => 0.0,
        }
    }
}

/// 큰 살림(장비·집·가구) 중 지금 살 만한 것 — 가장 뒤처진 쪽부터. 사고도 `reserve` 는 남긴다.
pub fn plan_purchase(w: &Wallet, reserve: i64) -> Option<Purchase> {
    let afford = |p: i64| w.money - p >= reserve;
    let gear = w
        .next_gear_cost()
        .filter(|&p| afford(p))
        .map(|_| (w.gear as f32 * 0.9, Purchase::Gear(w.gear + 1)));
    let house = w
        .next_house_cost()
        .filter(|&p| afford(p))
        .map(|_| ((w.house - 1) as f32, Purchase::House(w.house + 1)));
    let furniture = w
        .next_furniture()
        .filter(|&i| afford(FURNITURE[i].2))
        // 가구는 두 개를 한 단계로 친다 — 장비·집보다 너무 앞서지 않게.
        .map(|i| (w.furniture_count() as f32 * 0.5, Purchase::Furniture(i as u8)));
    [gear, house, furniture]
        .into_iter()
        .flatten()
        .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(_, p)| p)
}

/// 기운이 떨어졌을 때 마트에서 살 먹을거리(배고플수록 큰 것).
pub fn plan_snack(w: &Wallet, energy: f32) -> Option<Purchase> {
    if energy > 0.8 {
        return None;
    }
    let pick = if energy < 0.3 {
        5
    } else if energy < 0.45 {
        2
    } else if energy < 0.55 {
        1
    } else if energy < 0.65 {
        3
    } else {
        0
    };
    let p = Purchase::Food(pick);
    (w.money - p.price() >= RESERVE / 4).then_some(p)
}

/// 카페 한 잔 — 메뉴는 로봇마다 다르게(id 로 고른다).
pub fn plan_drink(w: &Wallet, id: usize) -> Option<Purchase> {
    let p = Purchase::Drink((id % DRINKS.len()) as u8);
    (w.money - p.price() >= RESERVE / 4).then_some(p)
}

/// 마트에서 살 취미용품 — 기분이 처져 있을 때 하나 산다.
pub fn plan_hobby(w: &Wallet, id: usize) -> Option<Purchase> {
    let p = Purchase::Hobby((id % HOBBIES.len()) as u8);
    (w.money - p.price() >= RESERVE / 3).then_some(p)
}

// ---------------------------------------------------------------- 성장 · 여가 계획

/// 수리소·차고에서 할 수 있는 일 — 로봇 부품, 자동차, 차량 튜닝, 수리.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan {
    /// 자동차 등급 올리기(사기/교체) — 차고
    Car(u8),
    /// 차량 모터 등급 — 수리소
    Motor(u8),
    /// 바퀴(타이어) 등급 — 수리소
    Tires(u8),
    /// 로봇 몸 부품(발·관절) 등급 — 수리소
    Parts(u8),
    /// 로봇 수리(배터리·관절 정비)
    Repair,
}

impl Plan {
    pub fn name(self) -> &'static str {
        match self {
            Plan::Car(c) => CAR_NAMES[c.min(6) as usize],
            Plan::Motor(m) => MOTOR_NAMES[m.min(4) as usize],
            Plan::Tires(t) => TIRE_NAMES[t.min(4) as usize],
            Plan::Parts(p) => PART_NAMES[p.min(4) as usize],
            Plan::Repair => "로봇 정비",
        }
    }

    pub fn price(self) -> i64 {
        match self {
            Plan::Car(c) => CAR_COST[c.min(6) as usize],
            Plan::Motor(m) => MOTOR_COST[m.min(4) as usize],
            Plan::Tires(t) => TIRE_COST[t.min(4) as usize],
            Plan::Parts(p) => PART_COST[p.min(4) as usize],
            Plan::Repair => REPAIR_PRICE,
        }
    }

    /// 수리소(튜닝)인가, 차고(자동차 판매)인가.
    pub fn at_garage(self) -> bool {
        matches!(self, Plan::Car(_))
    }

    /// 지갑에 반영한다.
    pub fn apply(self, w: &mut Wallet) {
        match self {
            Plan::Car(c) => w.car = c.min(6),
            Plan::Motor(m) => w.motor = m.min(4),
            Plan::Tires(t) => w.tires = t.min(4),
            Plan::Parts(p) => w.parts = p.min(4),
            Plan::Repair => {}
        }
    }
}

/// 지금 사고 싶은 성장 단계 — 차가 없으면 차부터, 있으면 뒤처진 것부터.
/// `skill`(LLM 숙련도)이 높을수록 더 일찍 투자한다(판단이 좋다).
pub fn plan_upgrade(w: &Wallet, skill: f32, reserve: i64) -> Option<Plan> {
    let eager = 1.0 + skill.clamp(0.0, 1.0) * 0.35;
    let afford = |cost: i64| w.money - cost >= reserve;
    let mut best: Option<(f32, Plan)> = None;
    let mut consider = |score: f32, p: Plan| {
        if afford(p.price()) && best.as_ref().map(|(s, _)| score < *s).unwrap_or(true) {
            best = Some((score, p));
        }
    };
    if let Some(_c) = w.next_car_cost() {
        // 차는 첫 차가 가장 급하다 — 없으면 맨 앞.
        let score = if w.car == 0 { 0.0 } else { 1.4 + w.car as f32 * 1.1 };
        consider(score / eager, Plan::Car(w.car + 1));
    }
    if let Some(c) = w.next_motor_cost() {
        consider(1.2 + w.motor as f32 * 1.2, Plan::Motor(w.motor + 1));
        let _ = c;
    }
    if let Some(c) = w.next_tire_cost() {
        consider(1.3 + w.tires as f32 * 1.2, Plan::Tires(w.tires + 1));
        let _ = c;
    }
    if let Some(c) = w.next_part_cost() {
        consider(2.2 + w.parts as f32 * 1.0, Plan::Parts(w.parts + 1));
        let _ = c;
    }
    best.map(|(_, p)| p)
}

/// 수리소에 갈 만한가 — 기운이 떨어졌거나 관절이 낡았을 때.
pub fn plan_repair(w: &Wallet, energy: f32) -> Option<Plan> {
    if energy > 0.42 {
        return None;
    }
    (w.money - REPAIR_PRICE >= RESERVE / 3).then_some(Plan::Repair)
}

/// 놀이공원에 놀러 갈 만한가 — 기운이 중간쯤이고, 돈과 시간이 있을 때.
pub fn plan_park(w: &Wallet, energy: f32, key: &str, skill: f32, roll: f32) -> bool {
    if w.money - PARK_TICKET < RESERVE / 2 || energy > 0.98 {
        return false;
    }
    // 놀기 좋아하는 성격과 LLM 숙련도(여유를 아는 지혜)가 놀이를 늘린다.
    let joy = match key {
        "lively" => 1.0,
        "mischief" => 0.95,
        "curious" => 0.9,
        "affectionate" => 0.8,
        "caring" => 0.7,
        "hungry" => 0.7,
        "easygoing" => 0.75,
        "strict" => 0.55,
        "timid" => 0.5,
        _ => 0.45,
    };
    roll < 0.0065 * joy * (1.0 + skill.clamp(0.0, 1.0) * 0.5) + 0.0015
}

/// 지쳤을 때 어떻게 기운을 되찾을까 — 집에서 쉬기 · 마트에서 먹기 · 충전소에서 충전.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recover {
    Home,
    Food,
    Charge,
}

impl Recover {
    pub fn label(self) -> &'static str {
        match self {
            Recover::Home => "집에서 쉬기",
            Recover::Food => "마트에서 먹기",
            Recover::Charge => "충전소에서 충전",
        }
    }
}

/// 회복 방법 고르기 — 성격·가진 침대·잔고·거리(집까지 `d_home`, 상가까지 `d_shop`)로 점수를 매긴다.
/// `noise` 는 방법마다 0..1 난수 세 개.
pub fn plan_recovery(w: &Wallet, key: &str, d_home: f32, d_shop: f32, noise: [f32; 3]) -> Recover {
    let near = |d: f32| 1.0 / (1.0 + d / 18.0);
    let mut home = 1.0 + if w.has(0) { 0.6 } else { 0.0 };
    let mut food = 0.75;
    let mut charge = 0.85;
    match key {
        "sleepy" | "easygoing" => home += 0.7,
        "hungry" => food += 1.1,
        "lively" | "curious" | "strict" | "mischief" => charge += 0.5,
        "caring" | "affectionate" => food += 0.3,
        _ => {}
    }
    home *= near(d_home) * (0.75 + 0.5 * noise[0]);
    food *= near(d_shop) * (0.75 + 0.5 * noise[1]);
    charge *= near(d_shop) * (0.75 + 0.5 * noise[2]);
    if w.money - FOODS[2].1 < RESERVE / 4 {
        food = 0.0;
    }
    if w.money - CHARGE_PRICE < RESERVE / 4 {
        charge = 0.0;
    }
    if home >= food && home >= charge {
        Recover::Home
    } else if food >= charge {
        Recover::Food
    } else {
        Recover::Charge
    }
}

/// 잔고가 바닥에 가까워 알바가 필요한가.
pub fn needs_job(money: i64) -> bool {
    money < POOR_LINE
}

// ---------------------------------------------------------------- 알바

/// 알바 종류 — 누가 품삯을 주는지까지.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    /// 상가 배달 — 상인이 준다
    Delivery,
    /// 공원 정리 — 상인(상가 번영회)이 준다
    Park,
    /// 트랙 정비 — 심판이 준다
    Track,
    /// 협동조합 공장 생산 라인 — 공장 금고가 준다
    Factory,
    /// 상점 계산대 돕기 — 상인이 준다(자발적 알바)
    ShopHelp,
    /// 태양광 단지 패널 청소·정비 — 협동조합이 준다(v3.0.0)
    Solar,
}

impl Job {
    pub fn from_u8(k: u8) -> Job {
        match k {
            0 => Job::Delivery,
            1 => Job::Park,
            2 => Job::Track,
            3 => Job::Factory,
            4 => Job::ShopHelp,
            _ => Job::Solar,
        }
    }

    pub fn as_u8(self) -> u8 {
        match self {
            Job::Delivery => 0,
            Job::Park => 1,
            Job::Track => 2,
            Job::Factory => 3,
            Job::ShopHelp => 4,
            Job::Solar => 5,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Job::Delivery => "상가 배달 알바",
            Job::Park => "공원 정리 알바",
            Job::Track => "트랙 정비 알바",
            Job::Factory => "협동조합 공장 알바",
            Job::ShopHelp => "상점 계산대 알바",
            Job::Solar => "태양광 단지 알바",
        }
    }

    /// 품삯을 주는 쪽 — 공장 일은 공장 금고, 나머지는 심판·상인.
    pub fn paid_by(self) -> Payer {
        match self {
            Job::Track => Payer::Referee,
            Job::Factory => Payer::Factory,
            Job::Solar => Payer::Coop,
            _ => Payer::Merchant,
        }
    }

    /// 자발적으로 나서는 일(더 벌고 싶을 때)인가 — 품삯이 조금 더 크다.
    pub fn side(self) -> bool {
        matches!(self, Job::Factory | Job::ShopHelp)
    }

    pub fn pay(self) -> i64 {
        if self.side() {
            SIDE_JOB_PAY
        } else {
            JOB_PAY
        }
    }
}

/// 품삯 출처. 고용주에게 돈이 없으면 다른 고용주가, 모두 없으면 마을 지원금.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Payer {
    Referee,
    Merchant,
    Factory,
    Bank,
    /// 태양광 협동조합 금고 — 전력 판매 수익(v3.0.0)
    Coop,
    /// 마을 지원금 — 모두 바닥일 때만(새로 생기는 돈)
    Support,
}

/// 마을 금고 네 곳의 잔고 — 품삯을 낼 수 있는 곳을 고른다.
#[derive(Clone, Copy, Debug, Default)]
pub struct Vaults {
    pub referee: i64,
    pub merchant: i64,
    pub factory: i64,
    pub bank: i64,
    pub coop: i64,
}

impl Vaults {
    pub fn get(&self, p: Payer) -> i64 {
        match p {
            Payer::Referee => self.referee,
            Payer::Merchant => self.merchant,
            Payer::Factory => self.factory,
            Payer::Bank => self.bank,
            Payer::Coop => self.coop,
            Payer::Support => 0,
        }
    }
}

/// 누가 품삯을 낼지 정한다. 고용주는 품삯을 주고도 `RESERVE` 를 남겨야 한다.
pub fn wage_payer(job: Job, v: &Vaults) -> Payer {
    let pay = job.pay();
    let can = |p: Payer| v.get(p) - pay >= RESERVE;
    let first = job.paid_by();
    if can(first) {
        return first;
    }
    // 다른 고용주가 대신 준다 — 심판 → 상인 → 공장 → 은행 순.
    for p in [Payer::Merchant, Payer::Referee, Payer::Factory, Payer::Bank, Payer::Coop] {
        if p != first && can(p) {
            return p;
        }
    }
    Payer::Support
}

/// 어떤 알바를 할까 — 돈이 많은 고용주 쪽 일이 더 자주 난다.
pub fn pick_job(roll: f32, v: &Vaults) -> Job {
    let total = (v.referee + v.merchant + v.factory + v.coop).max(1) as f32;
    let track_share = (v.referee as f32 / total).clamp(0.10, 0.45);
    let factory_share = (v.factory as f32 / total).clamp(0.10, 0.45);
    let solar_share = (v.coop as f32 / total).clamp(0.05, 0.16);
    if roll < track_share {
        Job::Track
    } else if roll < track_share + factory_share {
        Job::Factory
    } else if roll < track_share + factory_share + solar_share {
        Job::Solar
    } else if roll < track_share + factory_share + solar_share + (1.0 - track_share - factory_share - solar_share) * 0.55 {
        Job::Delivery
    } else {
        Job::Park
    }
}

/// 더 벌고 싶은 로봇이 스스로 공장·상점 알바에 나설지 — 생활비가 빠듯하거나
/// 야망(활발·깐깐·먹보)이 큰 성격이 기운이 좋을 때.
pub fn wants_side_job(money: i64, energy: f32, key: &str, roll: f32) -> bool {
    if energy < 0.4 {
        return false;
    }
    let ambition = match key {
        "lively" => 0.95,
        "strict" => 0.9,
        "hungry" => 0.85,
        "mischief" => 0.7,
        "curious" => 0.6,
        "caring" => 0.5,
        "affectionate" => 0.45,
        "easygoing" => 0.35,
        "timid" => 0.3,
        _ => 0.25,
    };
    let thin = if money < START_MONEY / 2 { 1.0 } else { 0.0 };
    roll < 0.012 * ambition + 0.02 * thin
}

// ---------------------------------------------------------------- 협동조합 공장

/// 상가 판매 대금을 상인 수수료와 공장 금고 몫으로 나눈다(합이 정확히 price).
pub fn factory_split(price: i64) -> (i64, i64) {
    let price = price.max(0);
    let fee = price * FACTORY_FEE_BPS / 10_000;
    (fee, price - fee)
}

/// 공장 금고가 목표액을 넘었으면 로봇 수만큼 나눠 줄 몫을 돌려준다.
/// (나눗셈 끝전은 금고에 남겨 한 푼도 새지 않는다.)
pub fn dividend(vault: i64, receivers: usize) -> Option<(i64, i64)> {
    if receivers == 0 || vault < FACTORY_VAULT_GOAL {
        return None;
    }
    let per = vault / receivers as i64;
    if per <= 0 {
        return None;
    }
    Some((per, per * receivers as i64))
}

// ---------------------------------------------------------------- 생산 · 기본 소득

/// 협동조합 공장이 로봇들 손으로 만들어 내는 부가가치(초당).
/// 사람이 쉬는 동안에도 로봇들이 물건을 찍어 내 마을이 풍요로워진다.
pub const PRODUCTION_RATE: i64 = 9_000;
/// 공장 생산 주기(초) — 이마다 구체적인 물건 한 묶음을 만든다.
pub const PRODUCTION_PERIOD: f32 = 20.0;
/// 생산 배당 주기(초) — 이마다 금고의 생산분을 모든 마을 로봇에게 나눈다.
pub const DIVIDEND_PERIOD: f32 = 60.0;
/// 기본 소득 아래로 떨어지면 금고에서 채워 준다(빈곤 없음).
pub const BASIC_INCOME: i64 = 3_000_000;

/// 공장이 만드는 물건 — 가구 자재·자동차 부품·배터리 셀·관절 키트·관광 기념품.
pub const FACTORY_ITEMS: [&str; 5] = [
    "가구 자재",
    "자동차 부품",
    "배터리 셀",
    "로봇 관절 키트",
    "관광 기념품",
];

/// 놀이공원에서 받는 기념품 — 방문할 때마다 하나씩 는다.
pub const SOUVENIRS: [&str; 6] = [
    "롤러코스터 미니어처",
    "관람차 열쇠고리",
    "회전목마 엽서",
    "놀이공원 풍선",
    "솜사탕 컵",
    "마스코트 인형",
];

/// dt 초 동안 공장이 만들어 낸 부가가치.
pub fn production_value(dt: f32) -> i64 {
    (PRODUCTION_RATE as f32 * dt.clamp(0.0, 600.0)) as i64
}

/// 기본 소득까지 모자란 금액(0이면 그만하다).
pub fn basic_income_gap(money: i64) -> i64 {
    (BASIC_INCOME - money).max(0)
}

/// 생산 배당 + 기본 소득을 받은 뒤의 잔고 — 복지 상한을 둬 무한정 불어나지 않는다.
pub fn dividend_floor(money: i64, per: i64) -> i64 {
    if money < BASIC_INCOME {
        per + basic_income_gap(money).min(per * 2)
    } else {
        per
    }
}

// ---------------------------------------------------------------- 마을 은행

/// 예금 이자 — 은행 자본에서 낸다(없으면 0). `bps` 는 지급 주기 이자율.
pub fn deposit_interest(deposit: i64, bps: i64) -> i64 {
    (deposit.max(0) * bps / 10_000).max(0)
}

/// 대출 상환액 — 원금 + 이자(이자도 은행 자본으로 간다).
pub fn loan_due(loan: i64) -> i64 {
    let l = loan.max(0);
    l + l * LOAN_RATE_BPS / 10_000
}

/// 일부만 갚을 때의 상환액 — 갚는 원금에 붙는 이자까지.
pub fn loan_due_share(loan: i64, principal: i64) -> i64 {
    let p = principal.clamp(0, loan.max(0));
    p + p * LOAN_RATE_BPS / 10_000
}

/// 은행에 예금할 만한가 — 현금이 넉넉하고 예금이 현금의 절반보다 적을 때.
pub fn plan_deposit(w: &Wallet) -> Option<i64> {
    let spare = w.money - RESERVE * 3;
    if spare < DEPOSIT_MIN || w.deposit * 2 >= w.money {
        return None;
    }
    Some((spare * 45 / 100).max(DEPOSIT_MIN).min(spare))
}

/// 다음에 사고 싶은 큰 살림의 값 — 돈이 모자라도 계획은 세운다(대출 판단용).
pub fn next_goal(w: &Wallet) -> Option<i64> {
    let gear = w.next_gear_cost().map(|p| (w.gear as f32 * 0.9, p));
    let house = w.next_house_cost().map(|p| ((w.house - 1) as f32, p));
    let furniture = w
        .next_furniture()
        .map(|i| (w.furniture_count() as f32 * 0.5, FURNITURE[i].2));
    [gear, house, furniture]
        .into_iter()
        .flatten()
        .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(_, p)| p)
}

/// 대출이 필요한가 — 사고 싶은 살림 값에 현금이 모자랄 때.
pub fn plan_loan(w: &Wallet, reserve: i64) -> Option<i64> {
    if w.loan > 0 || w.loan >= LOAN_MAX {
        return None;
    }
    let need = next_goal(w)?;
    let short = need + reserve - w.money;
    if short < LOAN_MIN {
        return None;
    }
    Some((short + LOAN_MIN / 2).min(LOAN_MAX))
}

/// 빚을 갚을 수 있는가 — 생활비를 남기고도 넉넉할 때.
pub fn plan_repay(w: &Wallet) -> Option<i64> {
    if w.loan <= 0 {
        return None;
    }
    let spare = w.money - RESERVE * 4;
    if spare < LOAN_MIN / 2 {
        return None;
    }
    Some(spare.min(w.loan))
}

// ---------------------------------------------------------------- 트랙 속도

/// 맨몸 달리기 처음 속도(m/s) — 성격 속도·로봇 부품·장비·기운으로 정해진다.
pub fn race_speed(design_speed: f32, gear: u8, energy: f32) -> f32 {
    let base = 3.6 + design_speed.clamp(0.0, 1.0) * 1.8;
    let gear_bonus = 1.0 + GEAR_SPEED[gear.min(4) as usize];
    let energy_bonus = (energy.clamp(0.0, 1.0) - 0.4).max(0.0) * 0.6;
    base * gear_bonus + energy_bonus
}

/// 자동차 최고 속도(m/s) — 차 등급·모터·LLM 숙련도.
pub fn car_race_speed(w: &Wallet, skill: f32) -> f32 {
    w.car_top_speed() * (1.0 + 0.06 * skill.clamp(0.0, 1.0))
}

/// 이 주자가 어떤 경기를 뛰는가에 맞는 주자 성향을 만든다.
/// `r1..r3` 은 0..1 난수.
pub fn make_runner(
    kind: TrackKind,
    design_speed: f32,
    w: &Wallet,
    energy: f32,
    skill: f32,
    key: &str,
    r1: f32,
    r2: f32,
    r3: f32,
) -> Runner {
    let energy = energy.clamp(0.0, 1.0);
    let skill = skill.clamp(0.0, 1.0);
    let (base, accel, grip) = match kind {
        TrackKind::Foot => {
            let base = race_speed(design_speed, w.gear, energy)
                * (1.0 + PART_SPEED[w.parts.min(4) as usize] + 0.10 * skill);
            let accel = 3.0 + PART_ACCEL[w.parts.min(4) as usize] * 2.2 + skill * 0.8;
            (base, accel, 1.0)
        }
        TrackKind::Car => {
            let base = w.car_top_speed() * (0.80 + 0.20 * energy) * (1.0 + 0.05 * skill);
            let accel = w.car_accel() * (0.85 + 0.15 * energy) * (1.0 + 0.10 * skill);
            (base.max(4.0), accel.max(1.2), w.car_grip())
        }
    };
    // 같은 조건이라도 그날의 컨디션(난수)이 조금씩 다르다 — 역전이 나오는 이유.
    let base = base * (0.95 + r1 * 0.10);
    Runner {
        base,
        accel,
        grip,
        skill,
        stamina: (0.60 + energy * 0.25 + r1 * 0.15).min(1.0),
        kick: (kick_urge(key) * 0.18 + r2 * 0.08).min(0.26),
        kick_at: 0.68 + r3 * 0.20,
        phase: r1 * std::f32::consts::TAU,
        v: base * 0.55,
    }
}

/// 이 주자가 이길 것 같은 정도(관전 로봇의 응원 판단용).
pub fn form_score(speed: f32, win_rate: f32, noise: f32) -> f32 {
    speed * 0.7 + win_rate * 0.9 + noise
}

// ---------------------------------------------------------------- 거래 장부

/// 장부 한 줄의 종류.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DealKind {
    /// 상가 구매 (who → 상인)
    Buy,
    /// 트랙 내기 상금/판돈
    Race,
    /// 응원 배당
    Cheer,
    /// 알바 품삯 (고용주 → who)
    Job,
    /// 마을 지원금
    Support,
    /// 상가 판매 대금 중 공장 몫(공장 금고 → who 아님, 장부용)
    Factory,
    /// 협동조합 배당 (공장 금고 → who)
    Dividend,
    /// 은행 예금·출금 (who ↔ 은행)
    Deposit,
    /// 예금 이자 (은행 → who)
    Interest,
    /// 대출·상환 (은행 ↔ who)
    Loan,
    /// 차고에서 자동차 구매·교체
    Vehicle,
    /// 수리소에서 부품·차량 튜닝
    Tune,
    /// 수리소에서 로봇 정비
    Repair,
    /// 놀이공원 입장
    Park,
}

impl DealKind {
    pub fn key(self) -> &'static str {
        match self {
            DealKind::Buy => "buy",
            DealKind::Race => "race",
            DealKind::Cheer => "cheer",
            DealKind::Job => "job",
            DealKind::Support => "support",
            DealKind::Factory => "factory",
            DealKind::Dividend => "dividend",
            DealKind::Deposit => "deposit",
            DealKind::Interest => "interest",
            DealKind::Loan => "loan",
            DealKind::Vehicle => "vehicle",
            DealKind::Tune => "tune",
            DealKind::Repair => "repair",
            DealKind::Park => "park",
        }
    }

    pub fn from_u8(k: u8) -> DealKind {
        match k {
            0 => DealKind::Buy,
            1 => DealKind::Race,
            2 => DealKind::Cheer,
            3 => DealKind::Job,
            4 => DealKind::Support,
            5 => DealKind::Factory,
            6 => DealKind::Dividend,
            7 => DealKind::Deposit,
            8 => DealKind::Interest,
            9 => DealKind::Loan,
            10 => DealKind::Vehicle,
            11 => DealKind::Tune,
            12 => DealKind::Repair,
            _ => DealKind::Park,
        }
    }

    pub fn as_u8(self) -> u8 {
        match self {
            DealKind::Buy => 0,
            DealKind::Race => 1,
            DealKind::Cheer => 2,
            DealKind::Job => 3,
            DealKind::Support => 4,
            DealKind::Factory => 5,
            DealKind::Dividend => 6,
            DealKind::Deposit => 7,
            DealKind::Interest => 8,
            DealKind::Loan => 9,
            DealKind::Vehicle => 10,
            DealKind::Tune => 11,
            DealKind::Repair => 12,
            DealKind::Park => 13,
        }
    }

    /// 장부 카드에서 '큰 거래'로 묶어 보여 줄 종류인가.
    pub fn major(self) -> bool {
        !matches!(self, DealKind::Buy | DealKind::Park | DealKind::Repair)
    }
}

/// 거래 장부 한 줄 — `who` 의 돈이 `amount` 만큼 바뀌었다(+ 받음, - 냄).
#[derive(Clone, Debug, PartialEq)]
pub struct Deal {
    pub seq: u64,
    pub clock: f32,
    pub kind: DealKind,
    pub who: usize,
    /// 거래 상대(상인·심판·주자). 없으면 who 와 같다.
    pub other: usize,
    /// 상가 구매면 가게 id
    pub shop: Option<u8>,
    /// 산 물건·알바 이름 등
    pub item: String,
    pub amount: i64,
    /// 거래 뒤 who 의 잔고
    pub balance: i64,
}

/// 장부를 몇 줄까지 들고 있을지(저장도 이만큼).
pub const LEDGER_KEEP: usize = 120;

/// 가게별 장사 기록.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShopBook {
    pub revenue: i64,
    pub sales: u32,
}

/// 만 원 단위 짧은 표기 — "1,024만" / "82만" / "9,800원".
pub fn short_money(money: i64) -> String {
    let neg = money < 0;
    let m = money.abs();
    let body = if m >= 10_000 {
        let man = (m as f64 / 10_000.0).round() as i64;
        format!("{}만", grouped(man))
    } else {
        format!("{}원", grouped(m))
    };
    if neg {
        format!("-{body}")
    } else {
        body
    }
}

/// 천 단위 쉼표 — std 만으로(포맷 문자열은 `,` 그룹핑을 지원하지 않는다).
fn grouped(n: i64) -> String {
    let digits = n.abs().to_string();
    let bytes = digits.as_bytes();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(*c as char);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// v4.2.0 — 집 모양이 20종에서 30종으로 늘었다. 이름은 서로 달라야 하고,
    /// 성향·씨앗 어떤 조합을 넣어도 0..30 안의 모양이 나와야 하며, 30종이 모두 한 번씩은 나와야 한다.
    #[test]
    fn house_styles_are_thirty_and_all_reachable() {
        assert_eq!(HOUSE_STYLES.len(), 30);
        let mut seen: Vec<&str> = HOUSE_STYLES.to_vec();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), HOUSE_STYLES.len(), "집 모양 이름이 겹칩니다");
        let keys = [
            "sleepy", "easygoing", "hungry", "caring", "affectionate",
            "lively", "curious", "mischief", "strict", "other",
        ];
        let mut hit = [false; 30];
        for k in keys.iter() {
            for seed in 0..8u32 {
                let s = pick_house_style(k, seed);
                assert!(
                    (s as usize) < HOUSE_STYLES.len(),
                    "{k}/{seed} → 모양 {s} 가 범위 밖"
                );
                hit[s as usize] = true;
            }
        }
        let missing: Vec<usize> = (0..30).filter(|i| !hit[*i]).collect();
        assert!(missing.is_empty(), "한 번도 안 나오는 집 모양: {missing:?}");
        // 이름으로 찾을 때도 마지막 모양까지 그대로 나온다.
        assert_eq!(house_style_name(29), HOUSE_STYLES[29]);
        assert_eq!(house_style_name(99), HOUSE_STYLES[29]);
    }

    /// 화면(houses.js)의 모양 목록·빌더 수가 엔진과 1:1 인가 — 어긋나면 로봇이 사는 집과
    /// 화면에 서는 집이 다른 모양이 된다.
    #[test]
    fn the_js_house_styles_match_the_engine() {
        let js = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../android/app/src/main/assets/houses.js"
        ))
        .expect("houses.js");
        let start = js.find("MV.HOUSE_STYLE_NAMES = [").expect("이름 목록");
        let end = js[start..].find("];").expect("목록 끝") + start;
        let block = &js[start..end];
        let names: Vec<&str> = block
            .split('\'')
            .enumerate()
            .filter(|(k, _)| k % 2 == 1)
            .map(|(_, v)| v)
            .collect();
        assert_eq!(names.len(), HOUSE_STYLES.len(), "이름 개수: {names:?}");
        for (k, n) in names.iter().enumerate() {
            assert_eq!(*n, HOUSE_STYLES[k], "{k}번째 모양 이름");
        }
        // 빌더 목록도 같은 수여야 한다.
        let b = js.find("var BUILDERS = [").expect("BUILDERS");
        let be = js[b..].find(']').expect("BUILDERS 끝") + b;
        let count = js[b..be].matches(',').count() + 1;
        assert_eq!(count, HOUSE_STYLES.len(), "빌더 개수");
    }

    #[test]
    fn ten_million_stake_and_cheer_are_small_share() {
        assert_eq!(stake_for(START_MONEY), 500_000);
        assert_eq!(stake_for(1_000_000), 200_000); // 하한
        assert_eq!(stake_for(200_000_000), STAKE_MAX);
        assert_eq!(cheer_for(START_MONEY), 100_000); // 상한
        assert_eq!(cheer_for(600_000), CHEER_MIN);
    }

    #[test]
    fn settlement_pays_prize_and_referee_fee_without_losing_money() {
        let s = settle(500_000, 0, &[]);
        assert_eq!(s.pot, 1_000_000);
        assert_eq!(s.fee, 40_000);
        assert_eq!(s.prize, 960_000);
        assert!(s.payouts.is_empty());
        // 이긴 쪽 순이익 = 상금 - 판돈 = 460,000, 심판 수수료 40,000 → 합이 판돈과 같다.
        assert_eq!(s.prize - s.stake + s.fee, s.stake);
    }

    #[test]
    fn cheering_on_the_winner_divides_the_loser_pool() {
        let bets = [
            Cheer { who: 3, on: 0, amount: 100_000 },
            Cheer { who: 4, on: 0, amount: 50_000 },
            Cheer { who: 5, on: 1, amount: 100_000 },
        ];
        let s = settle(500_000, 0, &bets);
        // 진 쪽 응원금 10만의 5% = 5,000 + 나눗셈 끝전 1원
        assert_eq!(s.cheer_fee, 5_001);
        let paid = |who: usize| s.payouts.iter().find(|(w, _)| *w == who).map(|(_, v)| *v);
        assert_eq!(paid(3), Some(163_333));
        assert_eq!(paid(4), Some(81_666));
        assert_eq!(paid(5), None, "진 쪽에 건 사람은 잃는다");
    }

    #[test]
    fn cheering_money_stays_inside_the_village_to_the_won() {
        let bets = [
            Cheer { who: 1, on: 0, amount: 100_000 },
            Cheer { who: 2, on: 1, amount: 70_000 },
            Cheer { who: 3, on: 1, amount: 30_000 },
        ];
        let s = settle(300_000, 1, &bets);
        let refunded: i64 = s.payouts.iter().map(|(_, v)| *v).sum();
        let paid_in: i64 = bets.iter().map(|b| b.amount).sum();
        // 돌려준 돈 + 심판이 가져간 수수료 = 들어온 응원금 (끝전까지 정확히)
        assert_eq!(refunded + s.cheer_fee, paid_in, "{s:?}");
    }

    #[test]
    fn nobody_on_the_winner_makes_a_full_refund() {
        let bets = [Cheer { who: 2, on: 1, amount: 60_000 }];
        let s = settle(200_000, 0, &bets);
        assert_eq!(s.cheer_fee, 0);
        assert_eq!(s.payouts, vec![(2, 60_000)]);
    }

    #[test]
    fn rival_strength_and_thin_wallet_make_a_robot_refuse() {
        let bold = accept_score(0.5, 0.5, 0.9, START_MONEY, 500_000, 0.6, "lively", 0.2);
        let scared = accept_score(0.2, 0.95, 0.9, START_MONEY, 500_000, 0.6, "lively", 0.2);
        let broke = accept_score(0.5, 0.5, 0.9, 600_000, 500_000, 0.6, "lively", 0.2);
        let sleepy = accept_score(0.5, 0.5, 0.2, START_MONEY, 500_000, 0.0, "sleepy", 0.0);
        let learned = accept_score(0.2, 0.5, 0.9, START_MONEY, 500_000, 0.2, "lively", 1.0);
        let rookie = accept_score(0.2, 0.5, 0.9, START_MONEY, 500_000, 0.2, "lively", 0.0);
        assert!(bold > 0.6, "{bold}");
        assert!(scared < 0.3, "{scared}");
        assert!(broke < 0.65 && broke < bold, "{broke} {bold}");
        assert!(sleepy < 0.35, "{sleepy}");
        assert!(learned > rookie, "배운 로봇이 더 자신 있다: {learned} {rookie}");
    }

    #[test]
    fn shopping_walks_a_house_all_the_way_to_ten_and_keeps_the_reserve() {
        let mut w = Wallet::new(120_000_000);
        let mut bought = Vec::new();
        for _ in 0..80 {
            let Some(p) = plan_purchase(&w, RESERVE) else { break };
            assert!(w.money - p.price() >= RESERVE, "생활비를 남겨야 한다");
            w.money -= p.price();
            p.apply(&mut w);
            bought.push(p.name());
        }
        // 장비·집·가구가 골고루 오른다 — 한쪽만 먼저 다 사지 않는다.
        assert_eq!(&bought[..3], &["운동화", "오두막", "침대"], "{bought:?}");
        assert_eq!(w.gear, 4, "워프코어까지");
        assert_eq!(w.house, 10, "스마트 타워까지");
        assert_eq!(w.furniture_count(), 12, "마지막 집에는 가구 12개가 다 들어간다");
        assert!(w.money >= RESERVE);
        assert_eq!(plan_purchase(&w, RESERVE), None, "다 사면 더 안 산다");
    }

    #[test]
    fn house_tiers_ten_have_rising_cost_and_room() {
        assert_eq!(HOUSE_NAMES.len(), 10);
        assert_eq!(HOUSE_NAMES[0], "텐트");
        assert_eq!(HOUSE_NAMES[9], "스마트 타워");
        for i in 1..10 {
            assert!(HOUSE_COST[i] > HOUSE_COST[i - 1], "{i}");
            assert!(HOUSE_ROOM[i] > HOUSE_ROOM[i - 1], "{i}");
        }
        let mut w = Wallet::new(START_MONEY);
        w.house = 10;
        assert_eq!(w.house_name(), "스마트 타워");
        assert_eq!(w.next_house_cost(), None);
        assert_eq!(HOUSE_ROOM[9], 12);
    }

    #[test]
    fn a_small_house_has_room_for_only_a_little_furniture() {
        let mut w = Wallet::new(START_MONEY);
        w.furniture = 0b11; // 침대·화분
        assert_eq!(w.room_left(), 0, "텐트는 가구 두 개");
        assert_eq!(w.next_furniture(), None);
        w.house = 2;
        assert_eq!(w.next_furniture(), Some(2), "오두막이면 책장을 들인다");
        assert!(w.worth() > START_MONEY);
    }

    #[test]
    fn a_poor_wallet_cannot_buy_anything() {
        let w = Wallet::new(POOR_LINE - 1);
        assert_eq!(plan_purchase(&w, RESERVE), None);
        assert!(needs_job(w.money));
        assert!(!needs_job(START_MONEY));
    }

    #[test]
    fn snacks_drinks_and_hobbies_are_spread_across_the_mart() {
        let w = Wallet::new(START_MONEY);
        assert_eq!(plan_snack(&w, 0.95), None, "배부르면 안 산다");
        let big = plan_snack(&w, 0.2).unwrap();
        let small = plan_snack(&w, 0.65).unwrap();
        assert!(big.energy() > small.energy());
        assert_eq!(big.shop(), 3);
        assert_eq!(plan_snack(&w, 0.35).unwrap().name(), "과일 바구니");
        let d = plan_drink(&w, 7).unwrap();
        assert_eq!(d.shop(), 4);
        assert!(d.price() < 10_000);
        let h = plan_hobby(&w, 2).unwrap();
        assert_eq!(h.shop(), 3, "취미용품은 마트에서");
        assert!(h.joy() > 0.0);
        // 카페 쏠림 완화 — 마트·가구·집 쪽 성향이 카페보다 세다.
        for key in ["caring", "easygoing", "strict", "hungry"] {
            assert!(home_urge(key) >= cafe_urge(key), "{key}");
        }
        assert!(FOODS.len() >= 6 && DRINKS.len() >= 6 && HOBBIES.len() >= 6 && FURNITURE.len() >= 12);
    }

    #[test]
    fn wages_come_from_the_employer_and_support_only_when_all_are_broke() {
        let rich = Vaults { referee: 3_000_000, merchant: 3_000_000, factory: 3_000_000, bank: 3_000_000, coop: 3_000_000 };
        assert_eq!(wage_payer(Job::Track, &rich), Payer::Referee);
        assert_eq!(wage_payer(Job::Delivery, &rich), Payer::Merchant);
        assert_eq!(wage_payer(Job::Factory, &rich), Payer::Factory);
        // 고용주가 바닥이면 다른 고용주가 낸다.
        let dry = Vaults { referee: 100_000, merchant: 3_000_000, factory: 0, bank: 0, coop: 0 };
        assert_eq!(wage_payer(Job::Track, &dry), Payer::Merchant);
        assert_eq!(wage_payer(Job::Park, &Vaults { referee: 3_000_000, merchant: 100_000, factory: 0, bank: 0, coop: 0 }), Payer::Referee);
        assert_eq!(wage_payer(Job::Park, &Vaults::default()), Payer::Support);
        // 돈 많은 고용주의 일이 더 자주 난다.
        let rich_ref = (0..100).filter(|k| pick_job(*k as f32 / 100.0, &rich) == Job::Track).count();
        let poor_ref = (0..100)
            .filter(|k| pick_job(*k as f32 / 100.0, &Vaults { referee: 1, merchant: 9_000_000, factory: 0, bank: 0, coop: 0 }) == Job::Track)
            .count();
        assert!(rich_ref > poor_ref, "{rich_ref} {poor_ref}");
        assert!(Job::Factory.pay() > Job::Delivery.pay(), "공장 알바는 품삯이 조금 더 크다");
    }

    #[test]
    fn ambitious_robots_take_side_jobs_when_they_want_more() {
        assert!(wants_side_job(3_000_000, 0.9, "lively", 0.001));
        assert!(!wants_side_job(3_000_000, 0.2, "lively", 0.001), "기운이 없으면 안 나선다");
        assert!(!wants_side_job(START_MONEY, 0.9, "sleepy", 0.5));
        let thin = (0..1000).filter(|k| wants_side_job(200_000, 0.9, "caring", *k as f32 / 1000.0)).count();
        let rich = (0..1000).filter(|k| wants_side_job(START_MONEY, 0.9, "caring", *k as f32 / 1000.0)).count();
        assert!(thin > rich, "{thin} {rich}");
    }

    #[test]
    fn a_lap_takes_fifteen_to_thirty_seconds() {
        for (spd, gear, energy) in [(0.2, 0, 0.3), (0.85, 4, 1.0), (0.5, 1, 0.7)] {
            let v = race_speed(spd, gear, energy);
            let lap = LAP_LENGTH / v;
            assert!((12.0..34.0).contains(&lap), "{spd} {gear}: {lap}s");
        }
        assert!(race_speed(0.5, 4, 0.8) > race_speed(0.5, 0, 0.8));
        // v4.2.2 — 차 최고 속도를 2배(12~21 m/s)로 올려 서킷 402m 를 14~34초에 돈다.
        let mut w = Wallet::new(START_MONEY);
        w.car = 1;
        let slow = CAR_LAP_LENGTH / car_race_speed(&w, 0.0);
        w.car = 6;
        w.motor = 4;
        let fast = CAR_LAP_LENGTH / car_race_speed(&w, 1.0);
        assert!((30.0..40.0).contains(&slow), "느린 차 한 바퀴 {slow}초");
        assert!((12.0..20.0).contains(&fast), "빠른 차 한 바퀴 {fast}초");
        assert!(fast < slow * 0.5, "{fast} vs {slow}");
        // v4.2.1(6.0~10.5 m/s)의 2배 — 스쿠터 12.0, 슈퍼카 21.0.
        assert_eq!(CAR_TOP, [0.0, 12.0, 13.6, 15.2, 17.0, 18.8, 21.0]);
        assert!((12.0..=13.6).contains(&CAR_TOP[1]) && (18.8..=21.0).contains(&CAR_TOP[6]), "{:?}", CAR_TOP);
        assert!(CAR_TOP[1] >= 2.0 * 6.0 && CAR_TOP[6] <= 2.0 * 10.5, "{:?}", CAR_TOP);
    }

    #[test]
    fn stamina_and_kick_make_comebacks_possible() {
        // 빨리 출발하지만 지구력이 약한 주자 vs 느리지만 스퍼트가 센 주자
        let hare = Runner { base: 4.9, accel: 5.0, grip: 1.0, skill: 0.0, stamina: 0.55, kick: 0.0, kick_at: 0.95, phase: 0.0, v: 4.9 };
        let tortoise = Runner { base: 4.55, accel: 5.0, grip: 1.0, skill: 0.5, stamina: 1.0, kick: 0.26, kick_at: 0.72, phase: 1.0, v: 4.55 };
        let mut r = Race::new(1, 0, 1, 200_000, 0, TrackKind::Foot);
        r.runners = [hare, tortoise];
        let mut winner = None;
        let mut steps = 0;
        while winner.is_none() && steps < 10_000 {
            winner = r.run(0.05);
            steps += 1;
        }
        assert_eq!(winner, Some(1), "뒤에서 따라잡아 이긴다");
        assert!(r.lead_changes >= 1, "역전이 기록된다");
        assert!(r.kicked[1]);
        // 같은 처음 속도가 늘 같은 결과를 내지 않는다(체력·스퍼트).
        assert!(hare.target(TrackKind::Foot, 0.95, 0.0) < hare.target(TrackKind::Foot, 0.1, 0.0));
        assert!(tortoise.target(TrackKind::Foot, 0.95, 0.0) > tortoise.target(TrackKind::Foot, 0.5, 0.0));
    }

    #[test]
    fn a_car_with_better_tuning_wins_the_s_circuit() {
        // 같은 로봇·같은 기운이라도 차와 튜닝이 좋으면 코너에서 더 빠르다.
        let mut slow = Wallet::new(START_MONEY);
        slow.car = 2; // 경차
        let mut fast = Wallet::new(START_MONEY);
        fast.car = 5; // 랠리카
        fast.motor = 3;
        fast.tires = 3;
        let a = make_runner(TrackKind::Car, 0.5, &slow, 0.9, 0.2, "lively", 0.4, 0.4, 0.4);
        let b = make_runner(TrackKind::Car, 0.5, &fast, 0.9, 0.2, "lively", 0.4, 0.4, 0.4);
        assert!(b.base > a.base + 3.0, "{} vs {}", a.base, b.base);
        // 급코너(곡률 0.1)에서 차의 그립이 속도를 제한한다 — 타이어가 좋으면 더 빠르다.
        let corner = 0.08;
        let v_slow = (slow.car_grip() * 9.81 * 0.64 / corner).sqrt();
        let v_fast = (fast.car_grip() * 9.81 * 0.64 / corner).sqrt();
        assert!(v_fast > v_slow, "{v_slow} {v_fast}");
        // 바퀴 수를 다 돌아야 끝난다(v4.2.2 — 실제 속도, 18~36바퀴).
        let mut r = Race::new(2, 0, 1, 200_000, 0, TrackKind::Car);
        r.phase = Phase::Run;
        r.runners = [b, b];
        let mut guard = 0;
        while r.run(0.05).is_none() && guard < 400_000 {
            guard += 1;
        }
        assert!(r.progress[0] >= CAR_LAPS as f32 - 0.01, "{}", r.progress[0]);
        // 폰에서 기다릴 만한 시간 — 10~15분.
        assert!(r.t > 400.0 && r.t < 1000.0, "자동차 {CAR_LAPS}바퀴가 이상하다: {}", r.t);
    }

    /// v4.2.2 — 필드 속도에 맞춰 고른 18~36바퀴가 **10~15분**에 끝나는가(1배속).
    /// 차·튜닝이 보통(등급 2~5)인 주자로 느린 판·빠른 판을 한 번씩 돌려 본다.
    #[test]
    fn a_car_race_takes_minutes_not_hours() {
        for car in [2u8, 3, 5] {
            let mut w = Wallet::new(START_MONEY);
            w.car = car;
            w.motor = 2;
            w.tires = 2;
            let r0 = make_runner(TrackKind::Car, 0.5, &w, 0.9, 0.3, "lively", 0.4, 0.4, 0.4);
            let laps = laps_for_runners(TrackKind::Car, &[r0]);
            let mut race = Race::new(9, 0, 1, 0, 0, TrackKind::Car);
            race.laps = laps;
            race.phase = Phase::Run;
            race.runners = [r0, r0];
            let mut t = 0.0f32;
            while t < 7_200.0 {
                if race.run(0.5).is_some() {
                    break;
                }
                t += 0.5;
            }
            eprintln!("차 {car} · {laps}바퀴 → {t:.0}초 ({:.1}분)", t / 60.0);
            assert!(t < 1_100.0, "차 {car} {laps}바퀴가 {t:.0}초 — 18분을 넘는다");
            assert!(t > 300.0, "차 {car} {laps}바퀴가 {t:.0}초 — 5분에 끝나면 레이스가 아니다");
        }
    }

    /// 바퀴 수는 필드 속도로 정해진다 — 느린 차도 빠른 차도 10~15분(`laps_for`).
    #[test]
    fn the_lap_count_is_chosen_so_every_race_lasts_ten_to_fifteen_minutes() {
        for speed in [9.5f32, 10.0, 12.0, 15.0, 18.0, 21.0, 22.0] {
            let laps = laps_for(TrackKind::Car, speed);
            let seconds = laps as f32 * CAR_LAP_LENGTH / speed;
            eprintln!("평균 {speed} m/s → {laps}바퀴 · {:.1}분", seconds / 60.0);
            assert!((crate::layout::CAR_LAPS_MIN..=crate::layout::CAR_LAPS_MAX).contains(&laps), "{laps}");
            assert!(seconds > 480.0 && seconds < 940.0, "{speed} m/s {laps}바퀴 = {seconds:.0}초");
        }
    }

    #[test]
    fn a_learned_robot_drives_corners_better() {
        // LLM 숙련도가 높으면 코너 앞에서 미리 제동하고 더 빨리 빠져나온다.
        let w = Wallet::new(START_MONEY);
        let mut w = w;
        w.car = 3;
        let rookie = make_runner(TrackKind::Car, 0.5, &w, 0.9, 0.0, "strict", 0.5, 0.5, 0.5);
        let veteran = make_runner(TrackKind::Car, 0.5, &w, 0.9, 1.0, "strict", 0.5, 0.5, 0.5);
        let mut rookie_lap = 0.0f32;
        let mut vet_lap = 0.0f32;
        for k in 0..200 {
            let p = k as f32 / 200.0;
            rookie_lap += rookie.target(TrackKind::Car, p, 0.0);
            vet_lap += veteran.target(TrackKind::Car, p, 0.0);
        }
        assert!(vet_lap > rookie_lap, "숙련된 로봇이 코너를 더 빨리 돈다: {rookie_lap} {vet_lap}");
    }

    /// v4.1.4 — 8대 그랑프리 전체 주행에서 **매 틱** 트랙 폭 안, 차끼리 안 겹침을 확인한다.
    #[test]
    fn eight_cars_stay_inside_the_track_and_never_overlap() {
        use crate::layout::{CAR_BODY_LEN, CAR_BODY_W, CAR_HALF_WIDTH, CAR_LANE_LIMIT, CAR_LAPS_MIN};
        // 차선 자체가 트랙 안쪽인가 — 흰 선(반폭 3.4m)을 차체가 밟지 않는다.
        assert!(CAR_LANE_LIMIT + CAR_BODY_W * 0.5 < CAR_HALF_WIDTH, "차선이 트랙 밖");
        assert!(CAR_LANE_LIMIT <= CAR_HALF_WIDTH - 0.9, "여유가 너무 적다");
        let n = 8usize;
        let mut gp = GrandPrix::new(1, (0..n).collect(), TrackKind::Car, CAR_LAPS_MIN, 0);
        gp.phase = Phase::Run;
        for k in 0..n {
            let mut w = Wallet::new(START_MONEY);
            w.car = 2 + (k % 5) as u8;
            w.motor = (k % 5) as u8;
            w.tires = (k % 3) as u8;
            gp.runners[k] = make_runner(
                TrackKind::Car,
                0.4 + 0.05 * k as f32,
                &w,
                0.9,
                0.3,
                "lively",
                0.3 + 0.05 * k as f32,
                0.4,
                0.5,
            );
            gp.speed[k] = gp.runners[k].base;
        }
        let lap = gp.kind.lap_len();
        let laps = gp.laps as f32;
        let mut ticks = 0;
        let mut outside = 0;
        let mut overlaps = 0;
        let mut closest = f32::MAX;
        while !gp.run(0.5) && ticks < 4000 {
            ticks += 1;
            for k in 0..n {
                if gp.lanes[k].abs() > CAR_LANE_LIMIT + 1e-3 {
                    outside += 1;
                }
                for j in (k + 1)..n {
                    if gp.progress[k] >= laps || gp.progress[j] >= laps {
                        continue; // 결승선을 지난 차는 트랙을 비운다(흰 선 밖으로).
                    }
                    let ds = (gp.progress[j] - gp.progress[k]).abs() * lap;
                    let dl = (gp.lanes[j] - gp.lanes[k]).abs();
                    if ds < CAR_BODY_LEN - 1e-2 && dl < CAR_BODY_W - 1e-2 {
                        overlaps += 1;
                    }
                    if dl < CAR_BODY_W - 1e-2 {
                        closest = closest.min(ds);
                    }
                }
            }
        }
        assert!(ticks > 100 && ticks < 4000, "레이스가 {ticks}틱(0.5초) 만에 끝났다");
        assert_eq!(outside, 0, "차선 이탈 {outside}건");
        assert_eq!(overlaps, 0, "차체 겹침 {overlaps}건");
        assert!(closest >= CAR_BODY_LEN - 1e-2, "같은 차선 최소 간격 {closest}");
        // 모두 결승선을 지났다.
        assert_eq!(gp.finish.len(), n, "{:?}", gp.finish);
        // 3D 화면 좌표로도 확인 — 차 두 대의 중심이 몸폭보다 가깝지 않다.
        let mut min_dist = f32::MAX;
        for k in 0..n {
            let track = |p: f32, lane: f32| crate::layout::car_track_at(p, lane);
            let (x, z) = track(gp.progress[k].rem_euclid(1.0), gp.lanes[k]);
            for j in (k + 1)..n {
                if gp.progress[k] >= laps || gp.progress[j] >= laps {
                    continue;
                }
                let (x2, z2) = track(gp.progress[j].rem_euclid(1.0), gp.lanes[j]);
                let d = ((x - x2).powi(2) + (z - z2).powi(2)).sqrt();
                min_dist = min_dist.min(d);
            }
        }
        assert!(min_dist > CAR_BODY_W * 0.5, "마지막 화면 좌표 간격 {min_dist}");
    }

    /// v4.2.2 — 튜닝(모터·타이어·부품)이 12~21 m/s 경쟁 속도에서도 체감된다.
    #[test]
    fn tuning_lifts_speed_grip_and_acceleration_on_the_new_pace() {
        let mut w = Wallet::new(START_MONEY);
        w.car = 3;
        let base = (w.car_top_speed(), w.car_grip(), w.car_accel());
        w.motor = 4;
        let more_top = w.car_top_speed();
        w.tires = 4;
        let more_grip = w.car_grip();
        let more_accel = w.car_accel();
        assert!(more_top > base.0 + 1.0, "모터 튜닝으로 최고 속도 {:.2} → {:.2}", base.0, more_top);
        assert!(more_grip > base.1 + 0.2, "타이어 튜닝으로 그립 {:.2} → {:.2}", base.1, more_grip);
        assert!(more_accel > base.2 + 1.0, "가속 {:.2} → {:.2}", base.2, more_accel);
        // 402m 를 튜닝 전/후로 한 바퀴 — 확실히 빨라진다.
        let mut stock = Wallet::new(START_MONEY);
        stock.car = 3;
        let a = make_runner(TrackKind::Car, 0.5, &stock, 0.9, 0.3, "lively", 0.5, 0.5, 0.5);
        let b = make_runner(TrackKind::Car, 0.5, &w, 0.9, 0.3, "lively", 0.5, 0.5, 0.5);
        assert!(b.base > a.base, "{} vs {}", a.base, b.base);
        let mut lap_a = 0.0f32;
        let mut lap_b = 0.0f32;
        for k in 0..400 {
            let p = k as f32 / 400.0;
            lap_a += a.target(TrackKind::Car, p, 0.0);
            lap_b += b.target(TrackKind::Car, p, 0.0);
        }
        assert!(lap_b > lap_a * 1.05, "튜닝해도 한 바퀴가 같다: {lap_a} {lap_b}");
    }

    #[test]
    fn upgrades_go_car_first_then_motor_tires_and_body_parts() {
        let mut w = Wallet::new(START_MONEY);
        assert_eq!(plan_upgrade(&w, 0.0, RESERVE), Some(Plan::Car(1)), "첫 차가 가장 급하다");
        w.car = 1;
        assert_eq!(plan_upgrade(&w, 0.0, RESERVE), Some(Plan::Motor(1)));
        w.motor = 4;
        assert_eq!(plan_upgrade(&w, 0.0, RESERVE), Some(Plan::Tires(1)));
        w.tires = 4;
        assert_eq!(plan_upgrade(&w, 0.0, RESERVE), Some(Plan::Parts(1)), "로봇 부품도 차례가 온다");
        w.parts = 4;
        assert_eq!(plan_upgrade(&w, 0.0, RESERVE), Some(Plan::Car(2)));
        // 돈이 모자라면 아무것도 안 산다.
        let poor = Wallet::new(500_000);
        assert_eq!(plan_upgrade(&poor, 0.0, RESERVE), None);
        assert!(plan_repair(&Wallet::new(2_000_000), 0.2).is_some());
        assert_eq!(plan_repair(&Wallet::new(2_000_000), 0.9), None);
        // 놀이공원은 돈과 기운이 어울릴 때 가끔 간다.
        let rich = Wallet::new(5_000_000);
        let visits = (0..1000).filter(|k| plan_park(&rich, 0.6, "lively", 0.5, *k as f32 / 1000.0)).count();
        assert!(visits >= 1 && visits < 200, "{visits}");
        assert!(!plan_park(&Wallet::new(100_000), 0.6, "lively", 0.5, 0.0));
    }

    #[test]
    fn the_factory_produces_value_and_nobody_stays_poor() {
        assert_eq!(production_value(60.0), PRODUCTION_RATE * 60);
        assert!(production_value(1.0) > 0);
        assert_eq!(basic_income_gap(1_000_000), BASIC_INCOME - 1_000_000);
        assert_eq!(basic_income_gap(9_000_000), 0);
        assert!(dividend_floor(0, 100_000) > 100_000, "가난한 로봇은 기본 소득을 더 받는다");
        assert_eq!(dividend_floor(9_000_000, 100_000), 100_000);
    }

    #[test]
    fn tired_robots_pick_a_way_to_recover_by_personality() {
        let w = Wallet::new(START_MONEY);
        let mid = [0.5; 3];
        assert_eq!(plan_recovery(&w, "hungry", 10.0, 10.0, mid), Recover::Food);
        assert_eq!(plan_recovery(&w, "sleepy", 10.0, 10.0, mid), Recover::Home);
        assert_eq!(plan_recovery(&w, "lively", 10.0, 10.0, mid), Recover::Charge);
        // 돈이 없으면 집으로
        let broke = Wallet::new(10_000);
        assert_eq!(plan_recovery(&broke, "lively", 10.0, 10.0, mid), Recover::Home);
        // 집이 아주 가깝고 상가가 멀면 집
        assert_eq!(plan_recovery(&w, "lively", 1.0, 40.0, mid), Recover::Home);
        assert_eq!(Purchase::Charge.shop(), 5);
        assert_eq!(Purchase::Charge.price(), CHARGE_PRICE);
    }

    #[test]
    fn purchases_name_their_shop() {
        assert_eq!(Purchase::Gear(1).shop(), 0);
        assert_eq!(Purchase::House(2).shop(), 1);
        assert_eq!(Purchase::Furniture(0).shop(), 2);
        assert_eq!(Purchase::Furniture(4).name(), "TV");
        assert_eq!(Purchase::House(2).price(), 400_000);
        assert_eq!(Purchase::House(10).price(), 22_000_000);
        assert_eq!(Purchase::Hobby(1).shop(), 3);
        let mut w = Wallet::new(START_MONEY);
        Purchase::Furniture(11).apply(&mut w);
        assert!(w.has(11), "12번째 가구도 들어간다");
        assert_eq!(w.furniture_count(), 1);
    }

    #[test]
    fn shop_money_is_split_between_the_merchant_and_the_coop_factory() {
        let (fee, pot) = factory_split(1_000_000);
        assert_eq!(fee + pot, 1_000_000, "한 푼도 새지 않는다");
        assert_eq!(fee, 180_000, "상인은 18%만");
        assert_eq!(pot, 820_000, "나머지 82%는 공장 금고로");
        let (f2, p2) = factory_split(8_000);
        assert_eq!(f2 + p2, 8_000);
        assert!(p2 > 0);
    }

    #[test]
    fn the_factory_pays_dividends_that_add_up_to_the_vault_share() {
        assert_eq!(dividend(100_000, 15), None, "금고가 모자라면 배당 없음");
        let (per, total) = dividend(1_500_000, 15).expect("배당");
        assert_eq!(per, 100_000);
        assert_eq!(total, 1_500_000);
        assert!(total <= 1_500_000);
        // 끝전은 금고에 남는다.
        let (per, total) = dividend(1_500_001, 15).expect("배당");
        assert_eq!(per, 100_000);
        assert_eq!(total, 1_500_000);
        assert_eq!(dividend(2_000_000, 0), None);
    }

    #[test]
    fn the_bank_lends_only_what_is_missing_and_charges_interest() {
        let mut w = Wallet::new(700_000); // 집 값 400,000? 다음 집(오두막) 400,000 — 모자라지 않다
        assert_eq!(plan_loan(&w, RESERVE), None);
        w.money = 500_000;
        w.house = 1;
        // 다음 집 값 400,000 + 생활비 400,000 - 현금 500,000 = 300,000 부족 → 최소 대출보다 작다
        assert_eq!(plan_loan(&w, RESERVE), None);
        // 장비·가구를 다 사 두면 다음 목표는 저택(14,000,000)
        w.house = 8;
        w.gear = 4;
        w.furniture = 0x0fff;
        w.money = 3_000_000;
        let amount = plan_loan(&w, RESERVE).expect("대출");
        assert!(amount >= LOAN_MIN && amount <= LOAN_MAX);
        w.loan = amount;
        assert!(loan_due(amount) > amount, "이자가 붙는다");
        assert!(plan_loan(&w, RESERVE).is_none(), "이미 빚이 있으면 더 안 빌린다");
        // 상환
        w.money = 4_000_000;
        let repay = plan_repay(&w).expect("상환");
        assert!(repay > 0 && repay <= w.loan);
        w.money = 500_000;
        assert_eq!(plan_repay(&w), None);
    }

    #[test]
    fn deposits_earn_interest_and_leave_the_pocket() {
        let mut w = Wallet::new(10_000_000);
        let amount = plan_deposit(&w).expect("예금");
        assert!(amount >= DEPOSIT_MIN);
        w.money -= amount;
        w.deposit += amount;
        assert_eq!(w.liquid(), 10_000_000, "예금은 자산에서 사라지지 않는다");
        let interest = deposit_interest(w.deposit, DEPOSIT_RATE_BPS);
        assert!(interest > 0);
        w.deposit += interest;
        assert!(w.liquid() > 10_000_000);
        // 현금이 적으면 예금하지 않는다.
        let poor = Wallet::new(RESERVE);
        assert_eq!(plan_deposit(&poor), None);
    }

    #[test]
    fn money_reads_in_korean_units() {
        assert_eq!(short_money(10_000_000), "1,000만");
        assert_eq!(short_money(8_234_000), "823만");
        assert_eq!(short_money(9_800), "9,800원");
        assert_eq!(short_money(-180_000), "-18만");
    }
}


// ---------------------------------------------------------------- 태양광 협동조합 (v3.0.0)

/// 태양광 단지 설비 용량(kW) — 패널 11열.
pub const SOLAR_CAPACITY_KW: f32 = 240.0;
/// 공장이 돌아갈 때 필요한 전력(kW).
pub const FACTORY_DEMAND_KW: f32 = 150.0;
/// 공장이 꺼져 있을 때(야간 대기) 쓰는 전력.
pub const FACTORY_IDLE_KW: f32 = 35.0;
/// 축전 용량(kW·초) — 900 kW·h. 낮에 남은 전기를 밤에 쓴다.
pub const SOLAR_STORAGE: f64 = 900.0 * 3600.0;
/// 협동조합이 전기를 사들이는 값(원 / kW·초).
pub const POWER_PRICE: i64 = 6;
/// 전력이 모자랄 때 바깥 전력망에서 사 오는 값 — 두 배.
pub const POWER_IMPORT_PRICE: i64 = 8;
/// 협동조합 배당 주기(초).
pub const COOP_PERIOD: f32 = 90.0;
/// 협동조합 금고가 이만큼 모이면 배당한다.
pub const COOP_PAYOUT_FLOOR: i64 = 900_000;
/// 배당에서 노동 기여 비중(나머지는 출자=집 크기).
pub const COOP_LABOR_WEIGHT: f32 = 0.55;
/// 한 로봇이 받을 수 있는 배당 상한(전체의 18%) — 한 곳에 몰리지 않게.
pub const COOP_PER_ROBOT_CAP: f32 = 0.18;

/// 시각(0..24)과 날씨에 따른 발전 비율 — 밤 0, 한낮 1.
pub fn solar_factor(hour: f32, weather: f32) -> f32 {
    let h = hour.rem_euclid(24.0);
    let sun = if (6.0..19.0).contains(&h) {
        let t = (h - 6.0) / 13.0;
        (t * PI).sin().max(0.0)
    } else {
        0.0
    };
    (sun * weather).clamp(0.0, 1.0)
}

/// 발전량(kW).
pub fn solar_kw(hour: f32, weather: f32) -> f32 {
    SOLAR_CAPACITY_KW * solar_factor(hour, weather)
}

/// 하루 중 날씨 배율 — 맑음 1.0, 구름 0.62, 비 0.28 (주기적으로 바뀐다).
pub fn weather_factor(clock: f32) -> f32 {
    let slot = (clock / 3600.0).floor() as i64;
    match slot.rem_euclid(7) {
        0 | 1 | 2 | 4 => 1.0,
        3 | 5 => 0.62,
        _ => 0.28,
    }
}

/// 배당 가중치 — 노동(태양광·공장에서 일한 시간)과 출자(집 크기).
pub fn coop_shares(labor: &[f32], house: &[u8]) -> Vec<f32> {
    let n = labor.len().min(house.len());
    if n == 0 {
        return Vec::new();
    }
    let labor_sum: f32 = labor.iter().take(n).sum::<f32>().max(1.0);
    let equity_sum: f32 = house.iter().take(n).map(|h| *h as f32).sum::<f32>().max(1.0);
    (0..n)
        .map(|i| {
            let l = labor[i] / labor_sum;
            let e = house[i] as f32 / equity_sum;
            COOP_LABOR_WEIGHT * l + (1.0 - COOP_LABOR_WEIGHT) * e
        })
        .collect()
}

/// 금고의 나눌 몫(상한 적용 전) — 상한을 넘는 로봇 몫을 다시 돌려 나눈다.
pub fn coop_payouts(vault: i64, shares: &[f32]) -> Vec<i64> {
    let n = shares.len();
    if n == 0 || vault <= 0 {
        return vec![0; n];
    }
    let cap = (vault as f32 * COOP_PER_ROBOT_CAP) as i64;
    let mut give: Vec<i64> = shares.iter().map(|s| (vault as f32 * s) as i64).collect();
    // 상한을 넘은 몫을 모아 남은 로봇에게 비율대로 한 번 더 나눈다.
    let mut excess = 0i64;
    for g in give.iter_mut() {
        if *g > cap {
            excess += *g - cap;
            *g = cap;
        }
    }
    if excess > 0 {
        let rest: Vec<usize> = (0..n).filter(|i| give[*i] < cap).collect();
        let total: f32 = rest.iter().map(|i| shares[*i]).sum::<f32>().max(1e-6);
        for i in rest {
            let add = (excess as f32 * shares[i] / total) as i64;
            give[i] += add.min(cap - give[i]);
        }
    }
    give
}

#[cfg(test)]
mod coop_tests {
    use super::*;

    #[test]
    fn solar_makes_power_only_in_daylight() {
        assert_eq!(solar_kw(0.0, 1.0), 0.0);
        assert_eq!(solar_kw(23.5, 1.0), 0.0);
        assert!(solar_kw(12.5, 1.0) > SOLAR_CAPACITY_KW * 0.9);
        assert!(solar_kw(12.5, 0.62) < solar_kw(12.5, 1.0));
    }

    #[test]
    fn dividends_follow_labor_and_never_all_to_one() {
        let labor = [10.0, 2.0, 1.0, 0.0];
        let house = [3u8, 5, 1, 2];
        let shares = coop_shares(&labor, &house);
        let sum: f32 = shares.iter().sum();
        assert!((sum - 1.0).abs() < 1e-3, "{sum}");
        assert!(shares[0] > shares[1] && shares[1] > shares[2]);
        let give = coop_payouts(1_000_000, &shares);
        assert!(give[0] > 0);
        for g in &give {
            assert!(*g <= 180_000, "한 로봇 상한 18%: {g}");
        }
        assert!(give.iter().sum::<i64>() <= 1_000_000);
    }
}
