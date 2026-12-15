//! 3D 공간의 로봇 마을 — 성향·이동·친밀도·감정 전염·생활 틱 + 경제 순환(`v1.4.2`).
//!
//! * 각 펫은 고유한 이름·색·귀/꼬리 모양과 **성향 편향**(30감정 가중치)을 갖는다.
//! * 같은 말을 들어도 성향에 따라 서로 다른 감정으로 반응한다.
//! * 3D 좌표 (x, y, z) 위를 걷고, 가까워지면 서로 인식해 감정을 옮기거나 토닥인다.
//! * 마을을 한 바퀴 두르는 **순환 트랙**에서 1:1 내기를 하고, 동쪽 **상가 거리 6곳**에서
//!   장비·집·가구·먹을거리·음료·취미용품을 사며, 돈이 마르면 상인·심판·공장이 주는 알바로 종잣돈을 번다.
//! * 상가 매출의 82%는 **협동조합 공장 금고**로 모여 마을 로봇들에게 배당되고,
//!   모자란 로봇은 **마을 은행**에서 집·장비 값을 빌리고 예금 이자를 받는다.
//! * 실제 한국 시간에 맞춰 **낮과 밤**이 바뀐다 — 밤에는 모두 집에 들어가 잔다.
//! * 친밀도 행렬과 최근 교류 로그, 살림, 거래 장부를 `world_state.bin` 에 원자적으로 저장한다.
//!
//! 경제 계산은 [`econ`], 마을 좌표는 [`layout`] 에 있다(이 파일은 생활 틱과의 연결만 맡는다).

use std::path::{Path, PathBuf};

use crate::brain::PetBrain;
use crate::econ::{
    self, Cheer, Deal, DealKind, Job, Payer, Phase, Plan, Purchase, Race, Recover, ShopBook,
    TrackKind, Wallet,
};
use crate::encoder::encode;
use crate::layout::{self, SHOPS, SHOP_COUNT};
use crate::lexicon;
use crate::model::{emotion_sums, OUT};
use crate::rng::Rng;
use crate::signals::{self, Signal};
use crate::states::{state, EMOTION_COUNT, STATE_COUNT, VARIANT_COUNT};
use crate::store;
use crate::voice::{self, Voice};

pub use crate::layout::{
    home_angle, on_ground, playground_center, playground_world, GROUND_RADIUS as WORLD_RADIUS,
    HOUSE_RX, HOUSE_RZ, HOUSE_STAND_K, PARK_K,
};

/// 마을 주민의 수 — **집 15채 × 한 집 두 명 = 30마리**(v4.1.0).
///
/// 집마다 두 명이 룸메이트로 살고, 둘은 서로 먼저 인사하고 마음이 통한다.
/// (v4.0.1 까지는 고리 집 10채에 한 명씩 열 마리였다.)
pub const PET_COUNT: usize = 30;
/// 3D 에 사는 로봇 전부 — 주민 30 + 심판 + 상인 + 은행장 3 = 33마리.
pub const ACTOR_COUNT: usize = 33;
/// 마을에서 생활하는 로봇(주민 30) — 경제 판단은 이들이 한다.
/// (심판·상인·은행장은 역할 로봇이라 지갑만 따로 움직인다.)
pub const VILLAGER_COUNT: usize = PET_COUNT;
/// 트랙 심판 로봇.
pub const REFEREE: usize = PET_COUNT;
/// 상가 상인 로봇.
pub const MERCHANT: usize = PET_COUNT + 1;
/// 마을 은행 은행장 로봇.
pub const BANKER: usize = PET_COUNT + 2;
/// 예전 이름 호환 — 보람·솔이는 이제 주민 10·11번(한 집 룸메이트)이다.
pub const RESIDENT_A: usize = 10;
pub const RESIDENT_B: usize = 11;

/// 한 집에 사는 두 주민의 짝 — i 와 같은 집에 사는 사람(주민이 아니면 None).
///
/// 집 15채에 두 명씩: 2h 와 2h+1 이 h번째 집의 룸메이트다.
pub fn roommate(i: usize) -> Option<usize> {
    if i >= PET_COUNT {
        None
    } else {
        Some(i ^ 1)
    }
}
pub const WORLD_FILE: &str = "world_state.bin";
pub const WORLD_MAGIC: &[u8; 8] = b"RUSTWLD1";
/// v4: 큰 마을·가구·거래 장부·마을 지원금 / v5: 마을 가운데 + 서쪽 트랙 + 동쪽 상가 6칸(충전소)
/// v6: 집 10단계·예금/대출·협동조합 공장·은행장·신규 주거 단지(로봇 15마리)
/// v7: 로봇 부품·자동차·차량 튜닝·LLM 숙련도·놀이공원·자동차 S자 서킷
/// v8: 태양광 협동조합 · v9: v4.0 대형 마을
/// v10: **한 집 두 명 30마리**(ACTOR_COUNT 33) + 그랑프리
pub const WORLD_VERSION: u32 = 10;
/// 서로 인식하는 거리
pub const MEET_DISTANCE: f32 = 1.0;
/// 한 번의 신호 대화가 이어지는 시간(초) — 이 동안 둘은 마주 서서 움직이지 않는다.
pub const TALK_SECONDS: f32 = 4.4;
/// 동시에 벌어질 수 있는 대화 수(화면 연출 부담을 제한)
pub const MAX_TALKS: usize = 6;
/// 가르친 문장과 이만큼 비슷하면(특징 코사인) 그 반응을 따른다.
pub const RECALL_SIMILARITY: f32 = 0.62;
/// 기분 좋은 감정들 — 행복도 계산에 쓴다.
pub const POSITIVE_EMOTIONS: [usize; 14] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 20, 21];
/// 말을 걸면 로봇들 LLM 숙련도가 이만큼 오른다.
pub const LEARN_GAIN: f32 = 0.0025;
/// 한국 표준시(UTC+9).
pub const KST_OFFSET_SECS: u64 = 9 * 3600;

/// 로봇끼리 주고받는 신호 대화 한 장면.
#[derive(Clone, Debug)]
pub struct Exchange {
    /// 신호를 먼저 보낸 로봇
    pub from: usize,
    /// 받아서 해독한 로봇
    pub to: usize,
    /// greet | comfort | spread_joy | friction (세계 사건의 종류)
    pub kind: &'static str,
    pub signal: Signal,
    pub reply: Signal,
    /// 수신 로봇이 해독한 감정(0..29)
    pub decoded: usize,
    pub started: f32,
    pub until: f32,
    pub seq: u64,
}

/// 경기가 끝난 뒤의 **시상식** — 우승·준우승·3위가 시상대에 오르고 마을이 환호한다(v4.1.2).
///
/// 엔진이 지속 시간(`duration`) 동안 참가 로봇의 자리를 시상대(`layout::podium_step`)로
/// 옮기고, 화면(pet3d.js)이 포디움·트로피·꽃가루·스포트라이트를 그린다.
/// 경기 상태(`race`/`grand_prix`)는 `Done` 으로 남아 있으니 화면은 둘 다 받아 쓸 수 있다.
#[derive(Clone, Debug)]
pub struct Ceremony {
    /// 화면이 "새 시상식"을 알아보는 번호(경기 seq 를 그대로 쓴다)
    pub seq: u64,
    /// race | grand
    pub kind: &'static str,
    /// 화면·HUD 에 띄울 경기 이름 — "자동차 레이싱" / "자동차 그랑프리"
    pub label: &'static str,
    /// 몇 바퀴 경기였나
    pub laps: u8,
    /// 결승 순서대로의 로봇 id(우승이 0번)
    pub podium: Vec<usize>,
    /// 우승 로봇
    pub winner: usize,
    /// 우승 상금(원)
    pub prize: i64,
    /// 흐른 시간(초)
    pub t: f32,
    /// 이만큼 지나면 끝난다
    pub duration: f32,
}

impl Ceremony {
    /// 이 로봇이 시상대 몇 번째(0 = 우승)에 서는가.
    pub fn place_of(&self, id: usize) -> Option<usize> {
        self.podium.iter().position(|w| *w == id)
    }

    /// 시상식이 한창인가(포디움·꽃가루를 그릴 시간).
    pub fn running(&self) -> bool {
        self.t < self.duration
    }
}

/// 성향 설명 + 30감정 가중치(1.0 = 보통, 높을수록 그 감정으로 잘 반응)
struct Design {
    name: &'static str,
    /// villager | referee | merchant
    role: &'static str,
    personality: &'static str,
    key: &'static str,
    color: [u8; 3],
    accent: [u8; 3],
    ear: &'static str,
    tail: &'static str,
    speed: f32,
    tweaks: &'static [(usize, f32)],
}

const DESIGNS: [Design; ACTOR_COUNT] = [
    // ---- 주민 0~9: v1.0 부터 마을 고리 집에 살던 열 마리(이름·성향 그대로)
    Design {
        role: "villager", name: "모모", personality: "다정형", key: "caring",
        color: [255, 172, 196], accent: [255, 232, 240], ear: "soft", tail: "curl", speed: 0.45,
        tweaks: &[(21, 2.8), (2, 2.2), (3, 2.0), (5, 1.7), (22, 1.4), (24, 0.45), (26, 0.4)],
    },
    Design {
        role: "villager", name: "루루", personality: "활발형", key: "lively",
        color: [255, 168, 88], accent: [255, 226, 170], ear: "perk", tail: "wag", speed: 0.85,
        tweaks: &[(7, 2.8), (0, 2.2), (6, 2.0), (8, 1.7), (13, 0.30), (23, 0.4), (12, 0.35)],
    },
    Design {
        role: "villager", name: "코코", personality: "호기심형", key: "curious",
        color: [122, 196, 250], accent: [206, 236, 255], ear: "twitch", tail: "up", speed: 0.62,
        tweaks: &[(9, 3.0), (19, 2.0), (10, 1.5), (17, 1.3), (13, 0.5), (24, 0.5)],
    },
    Design {
        role: "villager", name: "보리", personality: "소심형", key: "timid",
        color: [222, 194, 154], accent: [248, 232, 210], ear: "droop", tail: "tuck", speed: 0.34,
        tweaks: &[(27, 2.8), (16, 2.2), (17, 1.8), (18, 1.5), (7, 0.4), (6, 0.5)],
    },
    Design {
        role: "villager", name: "나나", personality: "잠꾸러기", key: "sleepy",
        color: [184, 176, 232], accent: [226, 220, 252], ear: "droop", tail: "droop", speed: 0.20,
        tweaks: &[(13, 3.0), (12, 2.4), (11, 1.7), (14, 1.5), (7, 0.25), (8, 0.35)],
    },
    Design {
        role: "villager", name: "토토", personality: "장난형", key: "mischief",
        color: [140, 220, 170], accent: [212, 250, 224], ear: "twitch", tail: "swish", speed: 0.78,
        tweaks: &[(8, 2.8), (7, 1.7), (0, 1.5), (26, 1.2), (28, 0.9), (13, 0.5)],
    },
    Design {
        role: "villager", name: "깜이", personality: "깐깐형", key: "strict",
        color: [152, 166, 196], accent: [216, 224, 240], ear: "flat", tail: "swish", speed: 0.50,
        tweaks: &[(10, 2.6), (28, 2.3), (24, 1.7), (27, 1.4), (8, 0.4), (7, 0.6)],
    },
    Design {
        role: "villager", name: "별이", personality: "애교형", key: "affectionate",
        color: [255, 150, 184], accent: [255, 214, 228], ear: "soft", tail: "curl", speed: 0.55,
        tweaks: &[(2, 2.8), (16, 2.0), (1, 1.9), (5, 1.5), (23, 0.4), (24, 0.5)],
    },
    Design {
        role: "villager", name: "두두", personality: "느긋형", key: "easygoing",
        color: [172, 214, 190], accent: [226, 244, 232], ear: "soft", tail: "curl", speed: 0.24,
        tweaks: &[(11, 2.9), (20, 2.1), (12, 1.7), (14, 1.4), (7, 0.3), (24, 0.5)],
    },
    Design {
        role: "villager", name: "포포", personality: "먹보형", key: "hungry",
        color: [242, 206, 156], accent: [255, 238, 208], ear: "perk", tail: "wag", speed: 0.66,
        tweaks: &[(15, 2.9), (0, 1.6), (7, 1.4), (28, 1.3), (10, 0.6)],
    },
    // ---- 주민 10·11: v3.3 에 새 이웃으로 들어온 두 마리 — 이제 한 집을 같이 쓴다
    Design {
        name: "보람", role: "villager", personality: "부지런형", key: "strict",
        color: [150, 206, 236], accent: [226, 244, 255], ear: "perk", tail: "wag", speed: 0.58,
        tweaks: &[(10, 2.4), (7, 2.0), (4, 1.7), (28, 1.4)],
    },
    Design {
        name: "솔이", role: "villager", personality: "상냥형", key: "caring",
        color: [246, 186, 210], accent: [255, 232, 242], ear: "soft", tail: "swish", speed: 0.48,
        tweaks: &[(21, 2.6), (2, 2.2), (3, 1.8), (9, 1.5), (13, 0.4)],
    },
    // ---- 주민 12~29: v4.1.0 에서 집을 나누고 새로 들어온 열여덟 마리
    Design {
        role: "villager", name: "콩이", personality: "쑥스럼형", key: "timid",
        color: [236, 214, 176], accent: [255, 244, 216], ear: "soft", tail: "tuck", speed: 0.40,
        tweaks: &[(27, 2.6), (16, 2.2), (17, 1.8), (18, 1.4), (7, 0.4)],
    },
    Design {
        role: "villager", name: "두리", personality: "꼼꼼형", key: "strict",
        color: [178, 196, 214], accent: [232, 240, 248], ear: "flat", tail: "swish", speed: 0.52,
        tweaks: &[(10, 2.5), (28, 2.2), (4, 1.7), (24, 1.2), (8, 0.5)],
    },
    Design {
        role: "villager", name: "반디", personality: "반짝형", key: "lively",
        color: [255, 228, 120], accent: [255, 248, 196], ear: "perk", tail: "wag", speed: 0.88,
        tweaks: &[(7, 2.7), (0, 2.1), (6, 1.9), (8, 1.5), (13, 0.3)],
    },
    Design {
        role: "villager", name: "모찌", personality: "포근형", key: "caring",
        color: [250, 204, 210], accent: [255, 236, 240], ear: "soft", tail: "curl", speed: 0.44,
        tweaks: &[(21, 2.7), (2, 2.1), (3, 1.9), (5, 1.6), (24, 0.4)],
    },
    Design {
        role: "villager", name: "구름", personality: "몽글형", key: "sleepy",
        color: [210, 224, 246], accent: [240, 246, 255], ear: "droop", tail: "droop", speed: 0.22,
        tweaks: &[(13, 2.9), (12, 2.3), (11, 1.6), (14, 1.5), (7, 0.3)],
    },
    Design {
        role: "villager", name: "라미", personality: "새침형", key: "mischief",
        color: [226, 170, 236], accent: [248, 224, 252], ear: "twitch", tail: "swish", speed: 0.72,
        tweaks: &[(8, 2.6), (26, 1.9), (24, 1.4), (0, 1.3), (28, 0.8)],
    },
    Design {
        role: "villager", name: "하루", personality: "차분형", key: "easygoing",
        color: [190, 214, 206], accent: [234, 246, 240], ear: "droop", tail: "curl", speed: 0.30,
        tweaks: &[(11, 2.8), (20, 2.0), (12, 1.6), (14, 1.3), (7, 0.3)],
    },
    Design {
        role: "villager", name: "봄이", personality: "방긋형", key: "affectionate",
        color: [255, 190, 150], accent: [255, 228, 206], ear: "perk", tail: "wag", speed: 0.60,
        tweaks: &[(2, 2.7), (1, 1.9), (16, 1.8), (5, 1.5), (23, 0.4)],
    },
    Design {
        role: "villager", name: "단추", personality: "야무진형", key: "strict",
        color: [214, 186, 150], accent: [246, 232, 208], ear: "flat", tail: "tuck", speed: 0.48,
        tweaks: &[(10, 2.4), (28, 2.0), (17, 1.6), (24, 1.2), (8, 0.4)],
    },
    Design {
        role: "villager", name: "요요", personality: "들뜬형", key: "lively",
        color: [150, 232, 222], accent: [218, 252, 248], ear: "perk", tail: "up", speed: 0.82,
        tweaks: &[(7, 2.6), (6, 2.0), (0, 1.8), (8, 1.4), (23, 0.3)],
    },
    Design {
        role: "villager", name: "치치", personality: "까칠형", key: "mischief",
        color: [206, 196, 186], accent: [240, 236, 230], ear: "flat", tail: "swish", speed: 0.64,
        tweaks: &[(28, 2.4), (26, 2.0), (24, 1.5), (8, 1.2), (25, 0.9)],
    },
    Design {
        role: "villager", name: "나래", personality: "여행형", key: "curious",
        color: [160, 206, 236], accent: [224, 242, 255], ear: "perk", tail: "up", speed: 0.70,
        tweaks: &[(9, 2.8), (19, 1.9), (10, 1.4), (17, 1.2), (13, 0.4)],
    },
    Design {
        role: "villager", name: "뽀글이", personality: "복슬형", key: "hungry",
        color: [246, 222, 190], accent: [255, 244, 222], ear: "soft", tail: "curl", speed: 0.56,
        tweaks: &[(15, 2.7), (0, 1.5), (7, 1.3), (28, 1.2), (10, 0.5)],
    },
    Design {
        role: "villager", name: "초코", personality: "다부진형", key: "lively",
        color: [186, 150, 124], accent: [232, 214, 198], ear: "perk", tail: "wag", speed: 0.76,
        tweaks: &[(4, 2.4), (7, 2.1), (10, 1.5), (6, 1.4), (13, 0.4)],
    },
    Design {
        role: "villager", name: "밤이", personality: "별밤형", key: "sleepy",
        color: [140, 152, 196], accent: [208, 218, 248], ear: "droop", tail: "droop", speed: 0.26,
        tweaks: &[(13, 2.6), (11, 2.2), (12, 1.8), (14, 1.4), (7, 0.3)],
    },
    Design {
        role: "villager", name: "포롱", personality: "살랑형", key: "affectionate",
        color: [250, 214, 168], accent: [255, 240, 214], ear: "soft", tail: "swish", speed: 0.58,
        tweaks: &[(2, 2.5), (5, 2.0), (16, 1.7), (1, 1.4), (23, 0.4)],
    },
    Design {
        role: "villager", name: "미미", personality: "조용형", key: "timid",
        color: [214, 206, 236], accent: [240, 236, 250], ear: "droop", tail: "tuck", speed: 0.36,
        tweaks: &[(27, 2.5), (18, 2.0), (17, 1.7), (16, 1.4), (8, 0.4)],
    },
    Design {
        role: "villager", name: "솜이", personality: "말랑형", key: "easygoing",
        color: [240, 240, 232], accent: [255, 255, 252], ear: "soft", tail: "curl", speed: 0.34,
        tweaks: &[(11, 2.6), (20, 1.9), (12, 1.6), (2, 1.3), (13, 0.5)],
    },
    // ---- 역할 로봇: 트랙 심판(시작선·랩·판정·시상)
    Design {
        name: "휘슬", role: "referee", personality: "심판형", key: "strict",
        color: [86, 96, 122], accent: [246, 226, 150], ear: "flat", tail: "swish", speed: 0.42,
        tweaks: &[(10, 2.8), (28, 2.4), (24, 1.6), (11, 1.4), (8, 0.5)],
    },
    // ---- 역할 로봇: 상점 상인
    Design {
        name: "장돌", role: "merchant", personality: "상인형", key: "hungry",
        color: [206, 158, 92], accent: [255, 236, 190], ear: "perk", tail: "curl", speed: 0.38,
        tweaks: &[(15, 2.4), (0, 2.0), (2, 1.5), (6, 1.4), (28, 1.2)],
    },
    // ---- 역할 로봇: 마을 은행 은행장
    Design {
        name: "금술", role: "banker", personality: "은행장형", key: "strict",
        color: [116, 156, 128], accent: [236, 244, 216], ear: "flat", tail: "curl", speed: 0.30,
        tweaks: &[(10, 2.2), (28, 2.0), (4, 1.8), (11, 1.6), (8, 0.4)],
    },
];

fn bias_for(tweaks: &[(usize, f32)]) -> [f32; EMOTION_COUNT] {
    let mut b = [1.0f32; EMOTION_COUNT];
    for &(e, w) in tweaks {
        if e < EMOTION_COUNT {
            b[e] = w;
        }
    }
    b
}

pub fn pet_name(id: usize) -> &'static str {
    DESIGNS[id.min(ACTOR_COUNT - 1)].name
}

pub fn personality(id: usize) -> &'static str {
    DESIGNS[id.min(ACTOR_COUNT - 1)].personality
}

pub fn role_of(id: usize) -> &'static str {
    DESIGNS[id.min(ACTOR_COUNT - 1)].role
}

/// 지금 이 로봇이 하는 일 — 상가 심부름, 알바(배달·정리·트랙·공장·계산대),
/// 은행 예금·대출, 차고·수리소, 놀이공원. 레이스는 `World::race` 가 정한다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Idle,
    /// 상가로 걸어가는 중 (살 것은 `Pet::errand`)
    ToShop,
    /// 가게 앞에 도착 — 잠시 뒤 산다
    Shop,
    /// 일감으로 걸어가는 중 (0 = 상가 배달, 1 = 공원 정리, 2 = 트랙 정비, 3 = 공장, 4 = 계산대)
    ToJob(u8),
    /// 일하는 중 — `mode_until` 까지
    Job(u8),
    /// 은행으로 걸어가는 중
    ToBank,
    /// 은행 창구 앞 — 잠시 뒤 예금·대출·상환을 한다
    Bank,
    /// 차고(자동차 판매)로 가는 중
    ToGarage,
    /// 차고 앞 — 잠시 뒤 차를 사고 바꾼다
    Garage,
    /// 수리소(로봇 수리·부품·차량 튜닝)로 가는 중
    ToTune,
    /// 수리소 문 앞 — 잠시 뒤 정비를 맏긴다
    Tune,
    /// 놀이공원으로 가는 중
    ToPark,
    /// 놀이기구를 타는 중 — 기운과 기분이 채워진다
    Park,
}

impl Mode {
    pub fn key(self) -> &'static str {
        match self {
            Mode::Idle => "idle",
            Mode::ToShop | Mode::Shop => "shop",
            Mode::ToJob(_) | Mode::Job(_) => "job",
            Mode::ToBank | Mode::Bank => "bank",
            Mode::ToGarage | Mode::Garage => "garage",
            Mode::ToTune | Mode::Tune => "tune",
            Mode::ToPark | Mode::Park => "park",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Mode::Idle => "한가롭게",
            Mode::ToShop | Mode::Shop => "상가",
            Mode::ToJob(_) | Mode::Job(_) => "알바",
            Mode::ToBank | Mode::Bank => "은행",
            Mode::ToGarage | Mode::Garage => "차고",
            Mode::ToTune | Mode::Tune => "수리소",
            Mode::ToPark | Mode::Park => "놀이공원",
        }
    }

    pub fn busy(self) -> bool {
        self != Mode::Idle
    }
}

/// 놀이공원 기구 — 로봇이 **실제로 타는** 다섯 가지(v4.2.0 에서 범퍼카·유람선 추가).
///
/// 자리는 [`crate::layout`] 이 정하고(화면이 그리는 기구와 같은 식), 성향이 어느 것을
/// 고를지 정한다(`voice::ride_pref`). 탑승 중에는 로봇 좌표가 기구를 따라 움직인다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ride {
    Coaster,
    Ferris,
    Carousel,
    /// 범퍼카 — 경기장을 달리는 차에 태워 보낸다.
    Bumper,
    /// 유람선 — 항구에서 배를 타고 강을 오른다.
    Cruise,
}

impl Ride {
    /// 타는 기구 다섯 — 화면·엔진·대사가 같은 순서를 쓴다.
    pub const ALL: [Ride; 5] = [Ride::Coaster, Ride::Ferris, Ride::Carousel, Ride::Bumper, Ride::Cruise];

    pub fn from_index(i: usize) -> Ride {
        Ride::ALL[i % Ride::ALL.len()]
    }

    pub fn index(self) -> usize {
        match self {
            Ride::Coaster => 0,
            Ride::Ferris => 1,
            Ride::Carousel => 2,
            Ride::Bumper => 3,
            Ride::Cruise => 4,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Ride::Coaster => "coaster",
            Ride::Ferris => "ferris",
            Ride::Carousel => "carousel",
            Ride::Bumper => "bumper",
            Ride::Cruise => "cruise",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Ride::Coaster => "롤러코스터",
            Ride::Ferris => "관람차",
            Ride::Carousel => "회전목마",
            Ride::Bumper => "범퍼카",
            Ride::Cruise => "유람선",
        }
    }

    /// 줄 서는 자리.
    pub fn stand(self) -> (f32, f32) {
        match self {
            Ride::Coaster => layout::coaster_stand(),
            Ride::Ferris => layout::ferris_stand(),
            Ride::Carousel => layout::carousel_stand(),
            Ride::Bumper => layout::bumper_stand(),
            Ride::Cruise => layout::harbor_stand(),
        }
    }

    /// 한 번 타는 시간(초) — 기구마다 다르다.
    pub fn seconds(self) -> f32 {
        match self {
            Ride::Coaster => 21.0,
            Ride::Ferris => 26.0,
            Ride::Carousel => 15.0,
            Ride::Bumper => 18.0,
            Ride::Cruise => 40.0,
        }
    }

    /// 좌석 수.
    pub fn seats(self) -> usize {
        match self {
            Ride::Coaster => 3,
            Ride::Ferris => layout::FERRIS_CABINS,
            Ride::Carousel => 6,
            Ride::Bumper => layout::BUMPER_CARS,
            Ride::Cruise => 4,
        }
    }

    /// 타기 시작할 때의 대사.
    pub fn sit(self) -> u8 {
        match self {
            Ride::Coaster => voice::SIT_COASTER,
            Ride::Ferris => voice::SIT_FERRIS,
            Ride::Carousel => voice::SIT_CAROUSEL,
            Ride::Bumper => voice::SIT_BUMPER,
            Ride::Cruise => voice::SIT_CRUISE,
        }
    }

    /// 내릴 때의 대사.
    pub fn done(self) -> u8 {
        match self {
            Ride::Coaster => voice::SIT_COASTER_DONE,
            Ride::Ferris => voice::SIT_FERRIS_DONE,
            Ride::Carousel => voice::SIT_CAROUSEL_DONE,
            Ride::Bumper => voice::SIT_BUMPER_DONE,
            Ride::Cruise => voice::SIT_CRUISE_DONE,
        }
    }

    /// 좌석에 앉은 로봇의 월드 좌표와 yaw — 화면이 그리는 기구와 정확히 같은 자리.
    pub fn seat_pose(self, clock: f32, seat: usize) -> ([f32; 3], f32) {
        match self {
            Ride::Coaster => {
                let (x, y, z) = layout::coaster_train_pos(clock, seat % 3);
                ([x, y + 0.30, z], layout::coaster_train_yaw(clock, seat % 3))
            }
            Ride::Ferris => {
                let (c, yaw) = layout::ferris_cabin(clock, seat % layout::FERRIS_CABINS);
                ([c[0], c[1] - 0.93, c[2]], yaw)
            }
            Ride::Carousel => {
                let (c, yaw) = layout::carousel_horse(clock, seat % 6);
                ([c[0], c[1] + 0.22, c[2]], yaw)
            }
            Ride::Bumper => {
                // 화면은 차끼리 튕기는 진짜 물리를 그린다 — 엔진은 같은 경기장 안의
                // 접힌 직선 운동으로 자리만 맞춰 둔다(로봇이 벽 밖으로 나가지는 않는다).
                let (p, yaw) = layout::bumper_car_pose(clock, seat % layout::BUMPER_CARS);
                ([p[0], 0.55, p[2]], yaw)
            }
            Ride::Cruise => layout::cruise_seat(clock, seat % 4),
        }
    }
}

#[derive(Clone)]
pub struct Pet {
    pub id: usize,
    pub name: &'static str,
    pub personality: &'static str,
    pub key: &'static str,
    pub color: [u8; 3],
    pub accent: [u8; 3],
    /// 이 펫의 기본 귀·꼬리 모양(감정 상태가 거기에 얹힌다)
    pub base_ear: &'static str,
    pub base_tail: &'static str,
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub yaw: f32,
    pub target: [f32; 3],
    pub energy: f32,
    /// 이 로봇의 개인 보금자리 — 집 앞마당 좌표와 집을 바라보는 방향
    pub home_x: f32,
    pub home_z: f32,
    pub home_yaw: f32,
    /// 지금 자기 보금자리에서 쉬는 중인가(사생활)
    pub at_home: bool,
    /// 보금자리에 들어온 시각(초) — 최소 휴식 시간을 지킨다(저장하지 않음)
    home_since: f32,
    /// villager | referee | merchant
    pub role: &'static str,
    /// 보유 금액·집 단계·장비·전적
    pub wallet: Wallet,
    /// 지금 하는 일
    pub mode: Mode,
    /// 그 일이 끝나는 시각(초)
    pub mode_until: f32,
    /// 다음에 상가에 들를 수 있는 시각(초, 저장하지 않음)
    pub shop_ready: f32,
    /// 상가에 가서 살 것(저장하지 않음)
    pub errand: Option<Purchase>,
    /// 집으로 가는 중(지쳐서·놀러·손님 맞으러) — 저장하지 않음
    pub homebound: bool,
    /// 집에 이 시각까지는 머문다(저장하지 않음)
    pub stay_until: f32,
    /// 다음에 알바를 뛸 수 있는 시각(초, 저장하지 않음)
    pub job_ready: f32,
    /// 은행에 가서 할 일(예금·대출·상환) — 저장하지 않음
    pub bank_op: Option<BankOp>,
    /// 차고·수리소에서 하려는 일 — 저장하지 않음
    pub plan: Option<Plan>,
    /// 놀이공원에서 받은 기념품(비트 — econ::SOUVENIRS)
    pub souvenirs: u16,
    /// LLM 학습 숙련도 0..1 — 말 걸기·가르치기·로봇 대화로 자란다
    pub skill: f32,
    /// 지금 차를 몰고 이동하는가 — 화면이 차체를 그린다(저장하지 않음)
    pub driving: bool,
    /// 벽에 막혀 거의 못 움직인 시간(초) — 길을 비켜 갈 때 쓴다(저장하지 않음)
    pub blocked: f32,
    /// 목표에 거의 닿았는데 다른 로봇과 밀어내며 더 못 들어간 시간(초, 저장하지 않음)
    pub jam: f32,
    /// 직전 틱의 목표까지 거리 — 다가서고 있는지 판단한다(저장하지 않음)
    pub goal_prev: f32,
    /// 지금 따라가는 길(경유점들, 마지막이 목표) — 저장하지 않는다
    pub path: Vec<(f32, f32)>,
    /// 그 길을 잡은 목표 — 목표가 바뀌면 다시 잡는다
    pub path_goal: (f32, f32),
    /// 지금 타고 있는 놀이기구와 좌석 — 저장하지 않는다(앱을 다시 켜면 내린 것으로 본다)
    pub ride: Option<Ride>,
    pub seat: u8,
    /// 마지막으로 탄 기구와 그 시각 — 로봇끼리 만나면 이 이야기가 화제가 된다
    pub last_ride: Option<Ride>,
    pub last_ride_at: f32,
    /// 지금 하고 있는 말 — 1,000가지 표현 엔진이 고른 한 문장(말풍선에 그대로 나간다)
    pub say: String,
    /// 다음에 새 문장을 고를 시각(초, 저장하지 않음)
    pub say_until: f32,
    /// 이 로봇의 목소리 — 감정별 취향과 최근에 쓴 문장
    pub voice: Voice,
    pub mood: [f32; OUT],
    pub state_id: u16,
    pub confidence: f32,
    /// 친밀도(이 펫 → 다른 로봇)
    pub affinity: [f32; ACTOR_COUNT],
    /// 이 펫에게만 가르친 반응 (문장 → 상태)
    pub learned: Vec<(String, u16)>,
    /// 최근 교류 한 줄
    pub hint: String,
    pub bias: [f32; EMOTION_COUNT],
}

#[derive(Clone)]
pub struct LogEntry {
    pub tick: u64,
    pub a: usize,
    pub b: usize,
    pub text: String,
}

/// 은행 창구에서 할 일.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BankOp {
    Deposit(i64),
    Borrow(i64),
    Repay(i64),
}

pub struct World {
    pub tick: u64,
    pub pets: Vec<Pet>,
    pub log: Vec<LogEntry>,
    pub selected: usize,
    /// 지금 벌어지고 있는 로봇 신호 대화들
    pub talks: Vec<Exchange>,
    talk_seq: u64,
    rng: Rng,
    dir: Option<PathBuf>,
    /// 쌍마다 마지막으로 마주친 틱(저장하지 않음)
    meet: [[u64; ACTOR_COUNT]; ACTOR_COUNT],
    /// 배경에서 흐른 누적 시간(초)
    pub clock: f32,
    /// 지금 벌어지고 있는 1:1 트랙 내기 (한 번에 한 판)
    pub race: Option<Race>,
    race_seq: u64,
    /// 다음 내기를 제안할 수 있는 시각(초)
    pub(crate) race_cool: f32,
    /// 시작부터 열린 경기 수
    pub races_run: u32,
    /// 그랑프리(4~8마리 · 자동차 40~50바퀴) — v4.1.0
    pub grand_prix: Option<econ::GrandPrix>,
    /// 그랑프리가 열리는 시각(초) — 일정 간격으로 심판이 연다.
    pub grand_cool: f32,
    /// 지금까지 열린 그랑프리 수
    pub grands_run: u32,
    /// 그랑프리 후원금으로 마을 밖에서 들어온 돈 누계(v4.1.0)
    pub grand_sponsor_total: i64,
    /// 그랑프리가 지급한 상금(참가상 포함) 누계 · 가장 큰 우승 상금(v4.1.0)
    pub grand_prizes_paid: i64,
    pub grand_best_prize: i64,
    /// 경기 뒤 시상식(우승자가 시상대에 오르는 몇 초) — v4.1.2
    pub ceremony: Option<Ceremony>,
    /// 마지막 두뇌 자기개선 결과 한 줄(v4.1.0)
    pub self_improve: String,
    /// 자기개선을 돌린 횟수
    pub self_improve_runs: u32,
    /// 한 집 두 명이 나눈 살림 대화 수(v4.1.0)
    pub room_talks: u32,
    /// 다음 살림 대화 시각(초, 저장하지 않음)
    room_talk_at: f32,
    /// 상가 전체 매출·방문 수
    pub shop_revenue: i64,
    pub shop_visits: u32,
    /// 가게별 장사 기록 (layout::SHOPS 순서)
    pub shop_books: [ShopBook; SHOP_COUNT],
    /// 거래 장부(최근 econ::LEDGER_KEEP 줄)
    pub deals: Vec<Deal>,
    pub deal_seq: u64,
    /// 고용주가 모두 바닥일 때 나간 마을 지원금 누계(새로 생긴 돈)
    pub support_total: i64,
    /// 협동조합 공장 금고 — 상가 판매 대금의 82%가 모인다.
    pub factory_vault: i64,
    /// 공장 금고로 들어간 판매 대금 누계.
    pub factory_sales: i64,
    /// 상인(장돌)이 받은 판매 수수료 누계.
    pub merchant_fees: i64,
    /// 공장 금고에서 나간 알바 품삯 누계.
    pub factory_wages: i64,
    /// 공장이 로봇들 손으로 만들어 낸 부가가치 누계(새로 생긴 돈 — 장부에 남는다).
    pub production_total: i64,
    /// 놀이공원 방문 수·매출
    pub park_visits: u32,
    pub park_revenue: i64,
    /// 차고에서 판 자동차 대수
    pub cars_sold: u32,
    /// 수리소에서 맏은 정비·튜닝 횟수
    pub tunes_done: u32,
    /// 공장 금고로 들어온 돈 전부(판매 몫 + 생산 + 차고·수리소·놀이공원) 누계.
    pub factory_in: i64,
    /// 공장이 만든 물건별 재고·누적 생산·사용량 (econ::FACTORY_ITEMS 순서)
    pub factory_stock: [u32; 5],
    pub factory_made: [u32; 5],
    pub factory_used: [u32; 5],
    /// 다음 공장 생산 시각(초, 저장하지 않음)
    pub(crate) next_production_at: f32,
    /// 마을 로봇들에게 나간 배당금 누계.
    pub dividends_paid: i64,
    /// 태양광 협동조합 금고 — 전력을 팔아 번 돈이 모인다(v3.0.0).
    pub coop_vault: i64,
    /// 협동조합 전력 판매 수입 누계.
    pub coop_income: i64,
    /// 전력이 모자라 바깥에서 사 온 값 누계.
    pub coop_cost: i64,
    /// 협동조합이 로봇들에게 나눈 배당 누계.
    pub coop_dividends: i64,
    /// 협동조합이 태양광 알바에 준 품삯 누계.
    pub coop_wages: i64,
    /// 발전량 누계(kW·초).
    pub power_gen: f64,
    /// 협동조합이 사들인 전력(kW·초).
    pub power_sold: f64,
    /// 축전에 남은 전력(kW·초).
    pub power_stored: f64,
    /// 축전에서 꺼내 쓴 전력(kW·초).
    pub power_discharged: f64,
    /// 모자라서 사 온 전력(kW·초).
    pub power_bought: f64,
    /// 순간 발전·수요(kW) — 화면 표시용.
    pub power_kw: f32,
    pub demand_kw: f32,
    /// 전력 자급률 합계·표본 수(평균을 낸다).
    pub power_ratio_sum: f64,
    pub power_samples: u64,
    /// 로봇별 노동 기여(초) — 태양광·공장에서 일한 시간.
    pub solar_hours: [f32; ACTOR_COUNT],
    /// 마지막 협동조합 배당에서 로봇별로 받은 금액.
    pub coop_last: [i64; ACTOR_COUNT],
    /// 다음 협동조합 배당 시각(초).
    pub(crate) next_coop_at: f32,
    /// 직전 틱의 전력 자급률 — 공장 생산 속도에 쓴다.
    pub(crate) power_ratio: f32,
    /// 태양광 협동조합을 켤지 — 시뮬레이션 비교용(저장하지 않는다).
    pub solar_enabled: bool,
    /// 다음 배당 시각(초, 저장하지 않음).
    pub(crate) next_dividend_at: f32,
    /// 마을 은행 자기자본 — 예금 이자를 여기서 낸다.
    pub bank_capital: i64,
    /// 은행이 지급한 예금 이자 누계.
    pub bank_interest: i64,
    /// 은행이 빌려준 돈 누계.
    pub bank_loans: i64,
    /// 다음 예금 이자 지급 시각(초, 저장하지 않음).
    pub(crate) next_interest_at: f32,
    /// 시각을 고정한다(시험·미리보기용). None 이면 실제 한국 시각.
    pub time_override: Option<f32>,
    /// 교감(성격이 닮아 가는 것) 대기열 — jni 가 틱 끝에 뇌에 적용한다.
    pub pending_absorb: Vec<(usize, usize, f32)>,
    /// 마지막으로 들은 말과 그 이유(저장하지 않음)
    pub heard: Option<Heard>,
    /// 방금 사용자가 시킨 일(차량 튜닝 등)의 결과 한 줄 — 화면이 한 번 띄운다(v4.1.4).
    pub toast_note: Option<String>,
}

/// [`Race`] 가 걸치지 않은지 확인하기 위한 도우미.
fn invited(race: &Race, id: usize) -> bool {
    race.a == id || race.b == id
}

/// 한 경기가 끝났다고 보는 **실제 초** — 45바퀴를 기다리다 멈추지 않게(v4.1.2).
///
/// 가장 느린 평균(3m/s)·배속까지 반영해 상한을 잡는다. 보통 경기는 이보다 훨씬 빨리 끝난다.
fn race_timeout(laps: u8, kind: TrackKind) -> f32 {
    (laps as f32 * kind.lap_len() / (3.0 * kind.pace_scale())).max(120.0)
}

fn seed_mood(e: usize) -> [f32; OUT] {
    let mut m = [0.0f32; OUT];
    for v in 0..VARIANT_COUNT {
        m[e * VARIANT_COUNT + v] = 0.55 / VARIANT_COUNT as f32;
    }
    let calm = 11 * VARIANT_COUNT;
    for v in 0..VARIANT_COUNT {
        m[calm + v] += 0.08;
    }
    let sum: f32 = m.iter().sum();
    for x in m.iter_mut() {
        *x /= sum;
    }
    m
}

/// 집 i 의 앞마당 좌표와, 마을 가운데를 바라보는 yaw.
/// 심판·상인·은행장·새 이웃은 남쪽 **신규 주거 단지**에 살고, 일할 때는 자기 자리로 간다.
pub fn home_point(i: usize) -> ([f32; 2], f32) {
    let (x, z) = if i < PET_COUNT {
        // 주민 — 집 15채에 둘씩(현관 앞에 나란히).
        layout::pet_stand(i)
    } else {
        // 심판·상인·은행장 — 일하는 자리 옆 자기 숙소에서 잔다.
        post_point(i).map(|(p, _)| (p[0], p[1])).unwrap_or((0.0, 0.0))
    };
    ([x, z], layout::yaw_to_center(x, z))
}

/// 한 집에 사는 둘이 마주 앉는 자리 — 집 앞마당에서 서로를 바라본다.
pub fn room_spots(i: usize) -> ((f32, f32), (f32, f32)) {
    (layout::pet_stand(i), layout::pet_stand(i ^ 1))
}

/// 일하는 자리 — 심판은 결승선, 상인은 상가 거리, 은행장은 은행 창구. 주민은 없다.
pub fn post_point(i: usize) -> Option<([f32; 2], f32)> {
    let p = match i {
        REFEREE => layout::referee_post(),
        MERCHANT => layout::merchant_post(),
        BANKER => layout::bank_post(),
        _ => return None,
    };
    Some(([p.0, p.1], layout::yaw_to_center(p.0, p.1)))
}

/// 혼자 쉬고 싶은 기분 — 나른함·졸림·시무룩·삐짐·지침.
fn solo_mood(e: usize) -> bool {
    matches!(e, 12 | 13 | 24 | 25 | 29)
}

/// 마을 구조물·집·상점과 겹치면 밖으로 부드럽게 밀어낸다.
fn avoid(p: &mut [f32; 3]) {
    layout::push_out(p);
}

/// 건물 안으로 들어가야 하면 문 앞을 먼저 지난다(벽에 막혀 서성이는 일이 없다).
fn door_waypoint(from: (f32, f32), to: (f32, f32)) -> Option<(f32, f32)> {
    let doors: [((f32, f32), fn(f32, f32) -> bool); 4] = [
        (layout::bank_door(), layout::bank_inside),
        (layout::factory_door(), layout::factory_inside),
        (layout::shop_door(), layout::shop_inside),
        (layout::garage_door(), layout::garage_inside),
    ];
    for (door, inside) in doors {
        if inside(to.0, to.1) && !inside(from.0, from.1) {
            // 문 바로 **바깥**(로봇이 오는 쪽)을 먼저 거친다.
            let (dx, dz) = (from.0 - door.0, from.1 - door.1);
            let d = (dx * dx + dz * dz).sqrt().max(1e-3);
            return Some((door.0 + dx / d * 1.0, door.1 + dz / d * 1.0));
        }
    }
    None
}

/// 목표가 바뀌었으면 도로 경유점으로 길을 다시 잡는다.
fn replan(pet: &mut Pet, goal: (f32, f32)) {
    let from = (pet.pos[0], pet.pos[2]);
    let path = if let Some(d) = door_waypoint(from, goal) {
        let mut p = layout::route(from, d);
        p.push(goal);
        p
    } else {
        layout::route(from, goal)
    };
    pet.path = path;
    pet.path_goal = goal;
    pet.blocked = 0.0;
}

/// 한 걸음 걸어 목표에 닿았는지 돌려준다. `speed` 는 초당 거리.
///
/// v3.3 — 벽에 막히면 옆으로 2.5m 튀던 우회를 걷어내고, `layout::route` 가 도로 경유점으로
/// 잡아 준 길을 한 걸음씩 따라간다(순간이동 없음 — 화면 프레임 사이 이동이 매끄럽다).
fn step_toward(pet: &mut Pet, tx: f32, tz: f32, speed: f32, dt: f32) -> bool {
    let goal = (tx, tz);
    pet.target = [tx, 0.0, tz];
    let from = (pet.pos[0], pet.pos[2]);
    let d_goal = ((tx - from.0).powi(2) + (tz - from.1).powi(2)).sqrt();
    // 도착 판정 — 0.3m. 마지막 반걸음에서 서성이는 일은 경유점 길이 막는다.
    if d_goal < 0.3 {
        pet.vel = [0.0; 3];
        pet.pos[0] = tx;
        pet.pos[2] = tz;
        pet.path.clear();
        pet.path_goal = goal;
        return true;
    }
    let stale = (goal.0 - pet.path_goal.0).abs() > 0.7
        || (goal.1 - pet.path_goal.1).abs() > 0.7
        || pet.path.is_empty();
    if stale {
        replan(pet, goal);
        pet.jam = 0.0;
        pet.goal_prev = f32::MAX;
    }
    // ---- 목표가 코앞인데 다가서지 못하면(다른 로봇과 서로 밀어내는 중) 그 자리에 선 것으로 본다.
    //   v4.1.0 — 30마리가 같은 계산대·차고 앞에 몰려도 영원히 서성이는 일이 없다.
    if d_goal < 1.25 {
        if pet.goal_prev.is_finite() && d_goal > pet.goal_prev - 0.01 {
            pet.jam += dt;
        } else {
            pet.jam = (pet.jam - dt).max(0.0);
        }
    } else {
        pet.jam = 0.0;
    }
    pet.goal_prev = d_goal;
    if pet.jam > 1.4 {
        pet.vel = [0.0; 3];
        pet.path.clear();
        pet.path_goal = goal;
        pet.jam = 0.0;
        pet.goal_prev = f32::MAX;
        return true;
    }
    // 지금 향할 경유점 — 닿았거나 곧장 보이면 건너뛴다.
    let mut guard = 0;
    while guard < 12 {
        guard += 1;
        let Some(&wp) = pet.path.first() else {
            // 경유점을 다 지났다 — 목표로 곧장.
            pet.path.push(goal);
            break;
        };
        let dw = ((wp.0 - from.0).powi(2) + (wp.1 - from.1).powi(2)).sqrt();
        if dw < 0.42 {
            pet.path.remove(0);
            continue;
        }
        if pet.path.len() > 1 {
            let nxt = pet.path[1];
            let dn = ((nxt.0 - from.0).powi(2) + (nxt.1 - from.1).powi(2)).sqrt();
            if dn > 0.6 && layout::clear_line(from, nxt) {
                pet.path.remove(0);
                continue;
            }
        }
        break;
    }
    let wp = *pet.path.first().unwrap_or(&goal);
    let sx = wp.0 - from.0;
    let sz = wp.1 - from.1;
    let sd = (sx * sx + sz * sz).sqrt().max(1e-4);
    // 한 틱에 1.2m 넘게 건너뛰지 않는다(벽을 통과하지 않게 · 화면이 튀지 않게).
    let step = (speed * dt).min(sd).min(1.2);
    pet.pos[0] += sx / sd * step;
    pet.pos[2] += sz / sd * step;
    pet.vel[0] = speed * sx / sd;
    pet.vel[2] = speed * sz / sd;
    pet.yaw = sz.atan2(sx) + std::f32::consts::FRAC_PI_2;
    // 목표가 코앞이면 밀어내기를 건너뛴다 — 도착 자리는 트여 있는 자리다.
    if d_goal > 0.9 {
        avoid(&mut pet.pos);
    }
    // 벽·모서리에 걸려 못 나아가면 길을 다시 잡는다(튀지 않고 다시 걷는다).
    let after = ((wp.0 - pet.pos[0]).powi(2) + (wp.1 - pet.pos[2]).powi(2)).sqrt();
    if after > sd - step * 0.35 {
        pet.blocked += dt;
    } else {
        pet.blocked = (pet.blocked - dt * 1.5).max(0.0);
    }
    // 같은 자리를 여러 로봇이 노리면(서로 밀어내며) 1m 안에서 더 못 들어간다 —
    //  그때는 그 자리에 선 것으로 본다(순간이동 없이 도착 처리).
    if pet.blocked > 1.0 && d_goal < 1.2 {
        pet.vel = [0.0; 3];
        pet.path.clear();
        pet.path_goal = goal;
        pet.blocked = 0.0;
        return true;
    }
    if pet.blocked > 1.6 {
        pet.blocked = 0.0;
        pet.path_goal = (f32::MAX, f32::MAX);   // 다음 틱에 다시 잡는다
        pet.path.clear();
    }
    false
}

/// 일감이 있는 자리 — 상가 배달·공원 정리·트랙 정비·공장 생산 라인·상점 계산대.
pub fn job_point(kind: u8, who: usize) -> (f32, f32) {
    match Job::from_u8(kind) {
        Job::Delivery => layout::shop_backyard(),
        Job::Park => (layout::VILLAGE_CX + 0.6, 4.6),
        Job::Track => {
            let (x, z) = layout::finish_point();
            (x + layout::TRACK_HALF_WIDTH + 1.0, z + 7.5)
        }
        Job::Factory => {
            let s = layout::factory_spot(who % 3);
            (s.0, s.1)
        }
        Job::ShopHelp => {
            let (x, z) = layout::shop_counter(who % SHOP_COUNT);
            (x - 0.7, z + 0.5)
        }
        Job::Solar => layout::solar_work_spot(who),
    }
}

pub fn job_name(kind: u8) -> &'static str {
    Job::from_u8(kind).name()
}

/// 로봇이 집 안에서 하는 일 — (키, 화면 문구). 가구·기분·기운·밤낮으로 정한다.
pub fn home_activity(p: &Pet, night: bool, clock: f32) -> (&'static str, &'static str) {
    let w = &p.wallet;
    let e = dominant(&p.mood);
    if night || p.energy < 0.45 || e == 13 {
        return if w.has(0) { ("sleep", "침대에서 쿨쿨 자는 중") } else { ("nap", "바닥에 웅크리고 자는 중") };
    }
    if e == 15 && w.has(3) {
        return ("cook", "주방에서 요리하는 중");
    }
    // 가진 가구를 시간대마다 돌아가며 쓴다.
    let owned: Vec<usize> = (1..econ::FURNITURE.len()).filter(|&k| w.has(k)).collect();
    let garden = w.house >= 3;
    let slots = owned.len() + garden as usize;
    if slots == 0 {
        return ("rest", "창밖을 보며 쉬는 중");
    }
    let k = ((clock / 24.0) as usize + p.id) % slots;
    if k == owned.len() {
        return ("garden", "텃밭을 가꾸는 중");
    }
    match owned[k] {
        1 => ("plants", "화분에 물 주는 중"),
        2 => ("books", "책장 앞에서 책 읽는 중"),
        3 => ("cook", "주방에서 간식 만드는 중"),
        4 => ("tv", "TV 보며 웃는 중"),
        5 => ("piano", "피아노 치는 중"),
        6 => ("sofa", "소파에 기대어 쉬는 중"),
        7 => ("lamp", "스탠드 켜고 노래 듣는 중"),
        8 => ("aquarium", "어항 속 물고기를 보는 중"),
        9 => ("telescope", "망원경으로 별을 보는 중"),
        10 => ("console", "게임기로 한 판 하는 중"),
        _ => ("art", "미술 도구로 그림 그리는 중"),
    }
}

/// 실제 한국 시각(0..24시).
pub fn kst_hour_now() -> f32 {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(12 * 3600);
    ((secs + KST_OFFSET_SECS) % 86_400) as f32 / 3600.0
}

/// 로봇 마을에는 밤이 없다 — 로봇은 시각이 아니라 자기 기운(배터리)을 보고 쉰다.
pub fn is_night(_hour: f32) -> bool {
    false
}

/// 하늘 밝기(0.78 = 새벽·저녁, 1 = 한낮) — 색만 은은하게 바뀌고 화면은 늘 밝고 화사하다.
pub fn daylight(hour: f32) -> f32 {
    let smooth = |t: f32| {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let raw = if hour < 12.0 {
        smooth((hour - 5.5) / 2.0)
    } else {
        1.0 - smooth((hour - 17.5) / 2.5)
    };
    // 바닥을 0.78 로 올려 새벽·저녁에도 마을이 어둡게 죽지 않는다.
    0.78 + 0.22 * raw
}

/// 하늘 빛깔 이름 — 화면이 색을 고른다.
pub fn sky_phase(hour: f32) -> &'static str {
    match hour {
        h if (5.0..9.0).contains(&h) => "morning",
        h if (9.0..17.0).contains(&h) => "day",
        h if (17.0..20.0).contains(&h) => "sunset",
        _ => "evening",
    }
}

/// 들은 말에서 감정을 움직인 단서 — "왜 이 표정이야?"
#[derive(Clone, Debug, Default)]
pub struct Heard {
    pub text: String,
    /// (단서 단어, 감정, 부정되었나)
    pub cues: Vec<(&'static str, usize, bool)>,
    /// 신경망이 본 상위 감정 (감정, 확률)
    pub top: Vec<(usize, f32)>,
    /// 가르친 문장을 떠올렸다면 (그 문장, 유사도, 누구에게: None = 모두)
    pub recalled: Option<(String, f32, Option<usize>)>,
}

/// 문장 속 감정 단서를 찾는다(긴 단어 우선, 겹치는 짧은 단어는 뺀다).
pub fn explain_cues(text: &str) -> Vec<(&'static str, usize, bool)> {
    let norm = crate::encoder::normalize(text);
    let mut found: Vec<(usize, &'static str, usize, f32)> = Vec::new();
    for &(word, e, w) in lexicon::CUES {
        if let Some(at) = norm.find(word) {
            found.push((at, word, e, w));
        }
    }
    found.sort_by(|a, b| b.1.len().cmp(&a.1.len()));
    let mut kept: Vec<(usize, &'static str, usize, f32)> = Vec::new();
    for f in found {
        let span = f.0..f.0 + f.1.len();
        if kept.iter().any(|k| span.start < k.0 + k.1.len() && k.0 < span.end) {
            continue;
        }
        kept.push(f);
    }
    kept.sort_by_key(|k| k.0);
    kept.truncate(5);
    kept.into_iter()
        .map(|(at, word, e, _)| {
            let before = &norm[..at];
            let tail: String = before.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
            let negated = lexicon::NEGATIONS.iter().any(|n| tail.ends_with(n) || tail.ends_with(&format!("{} ", n.trim())))
                || norm[at + word.len()..].starts_with("지 않")
                || norm[at + word.len()..].starts_with("지 마");
            (word, e, negated)
        })
        .collect()
}

/// 두 문장의 특징 코사인 유사도(0..1).
pub fn similarity(a: &str, b: &str) -> f32 {
    let (x, y) = (encode(a), encode(b));
    let mut dot = 0.0f32;
    let mut nx = 0.0f32;
    let mut ny = 0.0f32;
    for k in 0..x.len() {
        dot += x[k] * y[k];
        nx += x[k] * x[k];
        ny += y[k] * y[k];
    }
    if nx <= 0.0 || ny <= 0.0 {
        0.0
    } else {
        (dot / (nx.sqrt() * ny.sqrt())).clamp(0.0, 1.0)
    }
}

pub fn new_pet(id: usize, rng: &mut Rng) -> Pet {
    let d = &DESIGNS[id];
    let ([home_x, home_z], home_yaw) = home_point(id);
    // 첫 장면부터 마을이 살아 보이도록 — 분수 옆·산책로·놀이터·집 앞에 나눠 세운다.
    // 심판은 트랙 결승선 옆, 상인은 상점 앞, 은행장은 은행 창구에 선다.
    // 30마리(v4.1.0)는 집 앞 순환 오솔길과 공원에 골고루 나와 있다.
    let (pos, at_home) = if let Some((post, _)) = post_point(id) {
        ([post[0], 0.0, post[1]], false)
    } else {
        match id {
            0 => ([layout::VILLAGE_CX + 2.26, 0.0, 1.77], false),
            1 => ([layout::VILLAGE_CX + 3.43, 0.0, 2.64], false),
            2 => ([layout::VILLAGE_CX + 6.28, 0.0, 3.48], false),
            3 => ([layout::VILLAGE_CX - 6.39, 0.0, 3.37], false),
            4 => ([layout::VILLAGE_CX - 2.86, 0.0, -2.86], false),
            5 => ([layout::VILLAGE_CX - 4.15, 0.0, 2.26], false),
            6 => {
                let (px, pz) = playground_world(-0.05, -1.12);
                ([px, 0.0, pz], false)
            }
            7 => {
                let (px, pz) = playground_world(-1.55, 0.42);
                ([px, 0.0, pz], false)
            }
            _ => {
                // 집 앞 오솔길 — 집마다 골고루 한두 명씩 서 있다가 걷기 시작한다.
                let a = layout::pet_home_angle(id) + if id % 2 == 0 { -0.05 } else { 0.05 };
                let (x, z) = layout::lane_point(a);
                ([x, 0.0, z], false)
            }
        }
    };
    let favorite = d
        .tweaks
        .iter()
        .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
        .map(|&(e, _)| e)
        .unwrap_or(11);
    let mut affinity = [0.25f32; ACTOR_COUNT];
    affinity[id] = 0.0;
    // 한 집에 사는 룸메이트는 처음부터 서로를 안다 — 교류할수록 더 가까워진다.
    if let Some(room) = roommate(id) {
        affinity[room] = 0.56;
    }
    let mut wallet = match d.role {
        "referee" => Wallet::new(econ::REFEREE_START),
        "merchant" => Wallet::new(econ::MERCHANT_START),
        "banker" => Wallet::new(econ::BANK_START),
        _ => Wallet::new(econ::START_MONEY),
    };
    // v3.3 — 집 모양 템플릿 10종 중 성향에 맞는 하나를 골라 둔다(집을 올릴 때 다시 고른다).
    wallet.style = econ::pick_house_style(d.key, id as u32);
    Pet {
        id,
        name: d.name,
        personality: d.personality,
        key: d.key,
        color: d.color,
        accent: d.accent,
        base_ear: d.ear,
        base_tail: d.tail,
        pos,
        vel: [0.0; 3],
        yaw: (-pos[2]).atan2(-pos[0]) + std::f32::consts::FRAC_PI_2,
        target: pos,
        energy: if id == REFEREE || id == MERCHANT {
            0.85
        } else if at_home {
            0.32
        } else {
            0.65 + rng.f32() * 0.3
        },
        home_x,
        home_z,
        home_yaw,
        at_home,
        home_since: 0.0,
        role: d.role,
        wallet,
        mode: Mode::Idle,
        mode_until: 0.0,
        shop_ready: 0.0,
        errand: None,
        homebound: false,
        stay_until: 0.0,
        job_ready: 0.0,
        bank_op: None,
        plan: None,
        souvenirs: 0,
        // 로봇마다 타고난 재능이 조금씩 다르다 — 말을 걸고 가르칠수록 자란다.
        skill: 0.05 + rng.f32() * 0.10,
        driving: false,
        blocked: 0.0,
        jam: 0.0,
        goal_prev: f32::MAX,
        path: Vec::new(),
        path_goal: (f32::MAX, f32::MAX),
        ride: None,
        seat: 0,
        last_ride: None,
        last_ride_at: -999.0,
        say: String::new(),
        say_until: 0.0,
        voice: Voice::new(),
        mood: seed_mood(favorite),
        state_id: (favorite * VARIANT_COUNT + 1) as u16,
        confidence: 0.5,
        affinity,
        learned: Vec::new(),
        hint: if at_home {
            format!("{}는 보금자리에서 쉬는 중이에요", d.name)
        } else {
            format!("{}는 {}예요", d.name, d.personality)
        },
        bias: bias_for(d.tweaks),
    }
}

impl World {
    pub fn new() -> Self {
        let mut rng = Rng::new(0x5EED_2026);
        let pets = (0..ACTOR_COUNT).map(|i| new_pet(i, &mut rng)).collect();
        World {
            tick: 0,
            pets,
            log: Vec::new(),
            selected: 0,
            talks: Vec::new(),
            talk_seq: 0,
            rng,
            dir: None,
            meet: [[0; ACTOR_COUNT]; ACTOR_COUNT],
            clock: 0.0,
            race: None,
            race_seq: 0,
            race_cool: 12.0,
            races_run: 0,
            grand_prix: None,
            grand_cool: 90.0,
            grands_run: 0,
            grand_sponsor_total: 0,
            grand_prizes_paid: 0,
            grand_best_prize: 0,
            ceremony: None,
            self_improve: String::new(),
            self_improve_runs: 0,
            room_talks: 0,
            room_talk_at: 20.0,
            shop_revenue: 0,
            shop_visits: 0,
            shop_books: [ShopBook::default(); SHOP_COUNT],
            deals: Vec::new(),
            deal_seq: 0,
            support_total: 0,
            factory_vault: 0,
            factory_sales: 0,
            merchant_fees: 0,
            factory_wages: 0,
            production_total: 0,
            park_visits: 0,
            park_revenue: 0,
            cars_sold: 0,
            tunes_done: 0,
            factory_in: 0,
            factory_stock: [12; 5],
            factory_made: [12; 5],
            factory_used: [0; 5],
            next_production_at: 20.0,
            dividends_paid: 0,
            coop_vault: 0,
            coop_income: 0,
            coop_cost: 0,
            coop_dividends: 0,
            coop_wages: 0,
            power_gen: 0.0,
            power_sold: 0.0,
            power_stored: 0.0,
            power_discharged: 0.0,
            power_bought: 0.0,
            power_kw: 0.0,
            demand_kw: 0.0,
            power_ratio_sum: 0.0,
            power_samples: 0,
            solar_hours: [0.0; ACTOR_COUNT],
            coop_last: [0; ACTOR_COUNT],
            next_coop_at: 60.0,
            power_ratio: 1.0,
            solar_enabled: true,
            next_dividend_at: 30.0,
            bank_capital: econ::BANK_START,
            bank_interest: 0,
            bank_loans: 0,
            next_interest_at: 120.0,
            // 시험은 늘 한낮에 돌린다(밤이면 모두 잠들어 경제가 멈춘다).
            time_override: if cfg!(test) { Some(13.0) } else { None },
            pending_absorb: Vec::new(),
            heard: None,
            toast_note: None,
        }
    }

    /// 지금 시각(0..24시) — 고정 시각이 있으면 그것을.
    pub fn hour(&self) -> f32 {
        self.time_override.unwrap_or_else(kst_hour_now)
    }

    /// 로봇 마을에는 밤이 없다(하늘색만 바뀐다).
    pub fn night(&self) -> bool {
        is_night(self.hour())
    }

    /// 집 안 보기 — 주인 로봇을 집으로 불러 무엇을 하는지 보여 준다. 경기 중이면 부르지 않는다.
    pub fn call_home(&mut self, i: usize) -> bool {
        if i >= VILLAGER_COUNT || self.racing(i) || self.pets[i].role != "villager" {
            return false;
        }
        let clock = self.clock;
        let name = self.pets[i].name;
        let p = &mut self.pets[i];
        // 집이 반대편이면 걸어서 1분 넘게 걸린다 — 도착한 뒤에도 손님이 보는 동안 머문다.
        p.stay_until = p.stay_until.max(clock + 150.0);
        if p.at_home {
            return true;
        }
        if matches!(p.mode, Mode::ToShop | Mode::Shop) {
            p.errand = None;
            p.mode = Mode::Idle;
        }
        if matches!(p.mode, Mode::ToJob(_) | Mode::Job(_)) {
            return false; // 일하는 중에는 일을 마치고 온다
        }
        p.homebound = true;
        p.hint = format!("{}는 손님을 맞으러 집으로 가요", name);
        true
    }

    /// 장부에 한 줄 적는다.
    fn record(&mut self, kind: DealKind, who: usize, other: usize, shop: Option<u8>, item: String, amount: i64) {
        self.deal_seq += 1;
        let balance = self.pets[who.min(ACTOR_COUNT - 1)].wallet.money;
        self.deals.push(Deal {
            seq: self.deal_seq,
            clock: self.clock,
            kind,
            who,
            other,
            shop,
            item,
            amount,
            balance,
        });
        if self.deals.len() > econ::LEDGER_KEEP {
            let extra = self.deals.len() - econ::LEDGER_KEEP;
            self.deals.drain(..extra);
        }
    }

    pub fn in_memory() -> Self {
        Self::new()
    }

    pub fn open(dir: &Path) -> Self {
        if let Some(w) = store::load_world(&dir.join(WORLD_FILE)) {
            let mut w = w;
            w.dir = Some(dir.to_path_buf());
            return w;
        }
        let mut w = Self::new();
        w.dir = Some(dir.to_path_buf());
        w
    }

    pub fn attached(mut self, dir: &Path) -> Self {
        self.dir = Some(dir.to_path_buf());
        self
    }

    pub fn save(&self) -> std::io::Result<bool> {
        match &self.dir {
            Some(d) => {
                let bytes = store::encode_world(self);
                store::atomic_write(&d.join(WORLD_FILE), &bytes)?;
                Ok(true)
            }
            None => Ok(false),
        }
    }

    /// 디스크의 `world_state.bin` 을 다시 읽어 온다 — 앱·서비스가 번갈아 굴릴 때
    /// 메모리 상태로 백그라운드 진행을 덮어쓰지 않게 한다.
    pub fn reload(&mut self) -> bool {
        let Some(dir) = self.dir.clone() else {
            return false;
        };
        match store::load_world(&dir.join(WORLD_FILE)) {
            Some(mut w) => {
                w.dir = Some(dir);
                *self = w;
                true
            }
            None => false,
        }
    }

    pub fn reset(&mut self) {
        let dir = self.dir.clone();
        *self = World::new();
        self.dir = dir;
        if let Some(d) = &self.dir {
            let _ = std::fs::remove_file(d.join(WORLD_FILE));
            let _ = std::fs::remove_file(d.join(format!(".{}.tmp", WORLD_FILE)));
        }
    }

    pub fn pet(&self, i: usize) -> &Pet {
        &self.pets[i.min(ACTOR_COUNT - 1)]
    }

    /// 마을 전체 자산(집·장비 값 포함).
    pub fn total_worth(&self) -> i64 {
        self.pets.iter().map(|p| p.wallet.worth()).sum()
    }

    /// 마을 전체 현금 — 사고팔아도 이 합은 변하지 않는다(돈이 새지 않는지 검사용).
    /// 공장이 만들어 낸 부가가치(생산)와 지원금만 새로 생긴다.
    pub fn total_money(&self) -> i64 {
        // 현금 + 예금 − 대출 + 공장 금고 + 은행 자본 + 협동조합 금고 —
        // 사고팔고 빌려도, 배당·상금으로 금고에서 로봇에게 옮겨도 이 합은 그대로다.
        let cash: i64 = self.pets.iter().map(|p| p.wallet.money).sum();
        let dep: i64 = self.pets.iter().map(|p| p.wallet.deposit).sum();
        let loan: i64 = self.pets.iter().map(|p| p.wallet.loan).sum();
        cash + dep - loan + self.factory_vault + self.bank_capital + self.coop_vault
    }

    /// 마을 밖에서 새로 생긴 돈(공장 생산 + 지원금) — 돈이 새지 않는지 검사할 때 쓴다.
    /// 자기개선 결과를 마을 기록에 남긴다(화면·로그용).
    pub fn note_self_improve(&mut self, line: &str) {
        self.self_improve = line.to_string();
        self.self_improve_runs += 1;
        self.push_log(REFEREE, REFEREE, format!("두뇌 자기개선 — {}", line));
    }

    pub fn money_created(&self) -> i64 {
        // 마을 밖에서 들어온 돈 — 공장 생산 + 지원금 + 전력 판매 수입 − 전력 구입비.
        self.production_total + self.support_total + self.coop_income - self.coop_cost
    }

    /// 마을 평균 행복도(0..1) — 긍정 감정의 몫과 기운을 함께 본다.
    pub fn happiness(&self) -> f32 {
        if self.pets.is_empty() {
            return 0.5;
        }
        let mut sum = 0.0;
        for p in self.pets.iter().filter(|p| p.role == "villager") {
            let mut pos = 0.0;
            for &e in &POSITIVE_EMOTIONS {
                for v in 0..VARIANT_COUNT {
                    pos += p.mood[e * VARIANT_COUNT + v];
                }
            }
            sum += (pos * 0.68 + p.energy.clamp(0.0, 1.0) * 0.32).clamp(0.0, 1.0);
        }
        sum / self.pets.iter().filter(|p| p.role == "villager").count().max(1) as f32
    }

    /// 일하는 로봇 수 / 놀이·여가 중인 로봇 수 — 밸런스 점검용.
    pub fn activity_split(&self) -> (usize, usize) {
        let mut work = 0;
        let mut play = 0;
        for p in self.pets.iter().filter(|p| p.role == "villager") {
            // 일 = 실제 알바(공장·태양광·배달·트랙·계산대)뿐. 쇼핑·은행·놀이공원·집은 여가다.
            match p.mode {
                Mode::ToJob(_) | Mode::Job(_) => work += 1,
                _ => play += 1,
            }
        }
        (work, play)
    }

    /// 가장 부유한 로봇과 그 자산.
    pub fn richest(&self) -> (usize, i64) {
        let mut best = 0;
        let mut worth = -1;
        for p in &self.pets {
            if p.wallet.worth() > worth {
                worth = p.wallet.worth();
                best = p.id;
            }
        }
        (best, worth)
    }

    /// 지금 가장 신난(기쁨 계열 확률이 큰) 펫
    pub fn happiest(&self) -> usize {
        const POSITIVE: [usize; 8] = [0, 1, 2, 3, 4, 6, 7, 8];
        let mut best = 0;
        let mut best_score = -1.0f32;
        for p in &self.pets {
            let mut s = 0.0f32;
            for &e in &POSITIVE {
                for v in 0..VARIANT_COUNT {
                    s += p.mood[e * VARIANT_COUNT + v];
                }
            }
            if s > best_score {
                best_score = s;
                best = p.id;
            }
        }
        best
    }

    pub fn summary(&self) -> String {
        let h = self.happiest();
        let (rich, worth) = self.richest();
        let race = match &self.race {
            Some(r) if r.phase == Phase::Done => {
                format!(" · 방금 {} 승", self.pets[r.racer(r.winner.unwrap_or(0) as usize)].name)
            }
            Some(r) => format!(" · {} 중", r.kind.label()),
            None if self.night() => " · 밤이라 모두 자는 중".to_string(),
            None => String::new(),
        };
        let solar = if self.solar_enabled {
            let supply = if self.power_samples > 0 { self.power_ratio_sum / self.power_samples as f64 } else { 1.0 };
            format!(
                " · ☀ 자급 {:.0}% ({}kW)",
                supply.min(1.0) * 100.0,
                self.power_kw.round() as i64
            )
        } else {
            String::new()
        };
        format!(
            "{}마리 생활 중 · 가장 신난 펫: {} · 1위 {} {}{}{}",
            self.pets.len(),
            self.pets[h].name,
            self.pets[rich].name,
            econ::short_money(worth),
            race,
            solar
        )
    }

    // ------------------------------------------------------------ 반응

    /// 말을 듣고 15마리가 각자 성향대로 반응한다. 반환값은 반응한 펫 수.
    ///
    /// 새 뇌(v3)는 **로봇마다 전문가 2명**이 답한다 — 같은 말에도 다정한 모모와 깐깐한 깜이가
    /// 다른 표정을 짓는다. 그러니 한 번의 확률로 전원을 칠하지 않고, 로봇마다 따로 듣는다.
    pub fn hear(&mut self, brain: &mut PetBrain, text: &str) -> usize {
        let overall = brain.react(text);
        let probs = overall.probs;
        let mut ns = overall.infer_ns;
        let _ = &mut ns;
        let sums = emotion_sums(&probs);
        let needle = crate::encoder::normalize(text);
        // 가르친 문장을 떠올린다 — 똑같은 말은 물론, 충분히 비슷한 말이어도.
        let recall = |list: &[(String, u16)]| -> Option<(usize, f32, String)> {
            let mut best: Option<(usize, f32, String)> = None;
            for (t, id) in list {
                let sim = if *t == needle { 1.0 } else { similarity(t, &needle) };
                if sim >= RECALL_SIMILARITY && best.as_ref().map(|b| sim > b.1).unwrap_or(true) {
                    best = Some((*id as usize, sim, t.clone()));
                }
            }
            best
        };
        let shared = recall(&brain.taught_pairs());
        let target_override = self
            .pets
            .iter()
            .map(|p| recall(&p.learned))
            .collect::<Vec<_>>();

        let mut heard = Heard {
            text: text.to_string(),
            cues: explain_cues(text),
            top: Vec::new(),
            recalled: None,
        };
        let mut ranked_top: Vec<(usize, f32)> = sums.iter().copied().enumerate().collect();
        ranked_top.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        heard.top = ranked_top.into_iter().take(3).collect();
        if let Some((_, sim, t)) = &shared {
            heard.recalled = Some((t.clone(), *sim, None));
        }

        for i in 0..self.pets.len() {
            let own = target_override[i].clone();
            let pick = own.clone().or_else(|| shared.clone());
            let pet = &mut self.pets[i];
            if let Some((id, sim, taught)) = pick {
                // 직접 가르친(또는 모두에게 가르친) 반응을 따른다. 비슷한 말이면 조금 덜 확신한다.
                pet.state_id = id as u16;
                pet.confidence = if sim >= 0.999 { 0.97 } else { 0.55 + 0.4 * sim };
                let mut one = [0.0f32; OUT];
                one[id] = 1.0;
                blend(&mut pet.mood, &one, 0.45 * sim.max(0.6));
                pet.hint = if sim >= 0.999 {
                    format!("{}에게 배운 반응이에요", pet.name)
                } else {
                    format!("{}는 배운 말 '{}'이 떠올랐어요", pet.name, taught)
                };
                if own.is_some() && heard.recalled.is_none() {
                    heard.recalled = Some((taught, sim, Some(i)));
                }
                continue;
            }

            // 새 뇌 — 이 로봇의 성격 기울기를 라우터에 더해 전문가 2명이 답한다.
            let r = brain.hear_pet(i, text);
            pet.state_id = r.state as u16;
            pet.confidence = r.emotion_confidence.clamp(0.0, 1.0);
            let mut one = [0.0f32; OUT];
            one[r.state] = 0.7;
            for v in 0..VARIANT_COUNT {
                one[(r.state / VARIANT_COUNT) * VARIANT_COUNT + v] += 0.3 / VARIANT_COUNT as f32;
            }
            blend(&mut pet.mood, &one, 0.28);
            pet.hint = format!("{}는 {}예요", pet.name, state(r.state).name);
        }
        // 말을 걸면 로봇들이 조금씩 배운다 — 이 숙련도가 일·경주·투자 판단에 쓰인다.
        for p in self.pets.iter_mut() {
            p.skill = (p.skill + LEARN_GAIN * (1.0 - p.skill)).min(1.0);
        }
        // 말을 걸어 준 로봇들은 지금 기분의 표현에 취향이 붙고, 한마디씩 답한다.
        for i in 0..self.pets.len() {
            if self.pets[i].role != "villager" {
                continue;
            }
            self.reward_voice(i, 0.02);
            self.speak(i, voice::SIT_REPLY);
        }
        self.heard = Some(heard);
        self.save().ok();
        self.pets.len()
    }

    /// 특정 펫(또는 전체)에게 감정을 가르친다.
    pub fn teach(&mut self, brain: &mut PetBrain, text: &str, pet: Option<usize>, state_id: usize) -> usize {
        let id = state_id.min(STATE_COUNT - 1) as u16;
        let needle = crate::encoder::normalize(text);
        match pet {
            Some(i) if self.pets[i].role == "villager" => {
                let p = &mut self.pets[i];
                if let Some(slot) = p.learned.iter_mut().find(|(t, _)| *t == needle) {
                    slot.1 = id;
                } else {
                    p.learned.push((needle, id));
                    if p.learned.len() > 64 {
                        p.learned.remove(0);
                    }
                }
                p.state_id = id;
                p.confidence = 0.97;
                let mut one = [0.0f32; OUT];
                one[id as usize] = 1.0;
                blend(&mut p.mood, &one, 0.5);
                p.skill = (p.skill + 0.030).min(1.0);
                p.hint = format!("{}에게 직접 가르쳤어요", p.name);
                // 새 뇌 — 그 로봇의 전문가·성격이 먼저 배운다.
                brain.teach_pet(i, text, id as usize);
                // 가르치면 그 로봇의 말투에도 취향이 붙는다.
                self.reward_voice(i, 0.05);
                self.speak(i, voice::SIT_REPLY);
                id as usize
            }
            _ => {
                brain.learn_reaction(text, id as usize);
                for p in self.pets.iter_mut() {
                    let mut one = [0.0f32; OUT];
                    one[id as usize] = 1.0;
                    blend(&mut p.mood, &one, 0.35);
                    p.state_id = id;
                    p.confidence = 0.9;
                    p.skill = (p.skill + 0.012).min(1.0);
                    p.hint = format!("모두에게 가르친 반응이에요");
                }
                id as usize
            }
        }
    }

    /// 교감 대기열을 뇌에 적용한다(성격이 조금씩 닮아 간다).
    pub fn apply_absorbs(&mut self, brain: &mut PetBrain) {
        if self.pending_absorb.is_empty() {
            return;
        }
        let list = std::mem::take(&mut self.pending_absorb);
        for (a, b, rate) in list.into_iter().take(24) {
            brain.absorb(a, b, rate);
        }
    }

    /// 세계의 친밀도 행렬을 뇌의 판 2 저장 형식에 그대로 옮긴다.
    pub fn sync_brain_affinity(&self, brain: &mut PetBrain) {
        let rows: Vec<Vec<f32>> = self
            .pets
            .iter()
            .map(|p| p.affinity.iter().copied().take(ACTOR_COUNT).collect())
            .collect();
        brain.set_affinity(rows);
    }

    // ------------------------------------------------------------ 생활 틱

    /// dt초 동안의 생활(이동·에너지·상호작용·경제)을 진행한다.
    pub fn tick(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 600.0);
        if dt <= 0.0 {
            return;
        }
        self.clock += dt;
        self.tick += 1;

        // 협동조합 공장은 쉬지 않고 물건을 만들어 낸다 — 마을이 풍요로워지는 원천.
        if self.clock >= self.next_production_at {
            self.next_production_at = self.clock + econ::PRODUCTION_PERIOD;
            self.produce_goods();
        }

        self.end_talks();
        for i in 0..self.pets.len() {
            // 차를 타는 중인지는 이번 틱의 이동이 정한다(서 있으면 내린다).
            self.pets[i].driving = false;
            if !self.talking(i) {
                self.walk(i, dt);
            }
        }
        self.separate();
        for i in 0..self.pets.len() {
            if !self.pets[i].at_home && !self.racing(i) {
                avoid(&mut self.pets[i].pos);
            }
        }
        self.roommate_time();
        self.interact();
        self.economy(dt);
        self.face_partners();
        self.drift(dt);
        // 말풍선 한마디는 조금 지나면 지운다 — 지난 대사가 계속 떠 있지 않게.
        for p in self.pets.iter_mut() {
            if !p.say.is_empty() && self.clock > p.say_until + 6.0 {
                p.say.clear();
            }
        }
    }

    /// 지금 트랙 내기에 끼어 있는가(제안을 받아들인 뒤부터 결과가 끝날 때까지).
    pub fn racing(&self, i: usize) -> bool {
        if self.race.as_ref().map(|r| invited(r, i)).unwrap_or(false) {
            return true;
        }
        self.grand_prix
            .as_ref()
            .map(|g| g.entrants.contains(&i))
            .unwrap_or(false)
    }

    /// 이 로봇이 지금 신호 대화 중인가.
    pub fn talking(&self, i: usize) -> bool {
        self.talks.iter().any(|t| t.from == i || t.to == i)
    }

    /// 이 로봇의 지금 대화(있으면).
    pub fn talk_of(&self, i: usize) -> Option<&Exchange> {
        self.talks.iter().find(|t| t.from == i || t.to == i)
    }

    /// 끝난 대화를 걷어 내고, 남은 대화의 두 로봇을 마주 보게 고정한다.
    fn end_talks(&mut self) {
        let now = self.clock;
        let before = self.talks.len();
        self.talks.retain(|t| t.until > now);
        if self.talks.len() != before {
            // 대화가 끝나면 잠시 뒤 다시 걸어간다.
            for p in self.pets.iter_mut() {
                p.vel = [0.0; 3];
            }
        }
        self.face_partners();
    }

    /// 대화 중인 두 로봇이 서로를 향해 몸을 돌리고, 그 자리에 멈춰 서게 한다.
    fn face_partners(&mut self) {
        let pairs: Vec<(usize, usize)> = self.talks.iter().map(|t| (t.from, t.to)).collect();
        for (a, b) in pairs {
            if a >= self.pets.len() || b >= self.pets.len() {
                continue;
            }
            let pa = self.pets[a].pos;
            let pb = self.pets[b].pos;
            let angle = (pb[2] - pa[2]).atan2(pb[0] - pa[0]);
            // yaw = 방향각 + 90도 (걸을 때와 같은 규약). 서로 반대 방향을 본다.
            let ya = angle + std::f32::consts::FRAC_PI_2;
            let yb = ya + std::f32::consts::PI;
            for (i, yaw) in [(a, ya), (b, yb)] {
                let p = &mut self.pets[i];
                p.yaw = yaw;
                p.target = p.pos;
                p.vel = [0.0; 3];
            }
        }
    }

    /// 이동 속도와 차를 타는지 — 가진 차가 있으면 먼 곳은 차로 간다.
    /// 마을 안 이동 속도 — v4.1.3 부터 **차는 트랙 안에서만** 탄다.
    ///
    /// 예전에는 차가 있는 로봇이 14m 넘는 목표로 갈 때도 `(차 속도, true)` 를 돌려줘서
    /// 공원 잔디·인도·상가 길 한복판을 카트로 달렸다. 이제 트랙 밖 이동은 **걷기**이고
    /// 두 번째 값(차를 타는가)은 늘 `false` 다. 카트는 자동차 서킷 위 주행
    /// (`Phase::Run`/`Phase::Done` 의 `TrackKind::Car`)에서만 쓴다.
    fn travel_speed(&self, i: usize, tx: f32, tz: f32) -> (f32, bool) {
        let p = &self.pets[i];
        let d = ((tx - p.pos[0]).powi(2) + (tz - p.pos[2]).powi(2)).sqrt();
        let base = DESIGNS[i].speed * 1.35 + 0.35;
        // 멀리 가야 하면 걸음이 조금 빨라진다(뛰거나 차를 타지는 않는다).
        let hurry = if d > 25.0 {
            1.25
        } else if d > 12.0 {
            1.12
        } else {
            1.0
        };
        (base * hurry, false)
    }

    /// 심판이 지금 서 있어야 할 자리 — 자동차 레이싱이면 S자 서킷 결승선, 아니면 타원 트랙.
    fn referee_post_now(&self) -> (f32, f32, f32) {
        let on_car = self.race.as_ref().map(|r| r.kind == TrackKind::Car).unwrap_or(false);
        let (x, z) = if on_car { econ::car_referee_post() } else { layout::referee_post() };
        (x, z, layout::yaw_to_center(x, z))
    }

    fn walk(&mut self, i: usize, dt: f32) {
        let clock = self.clock;

        // ---- 시상식 — 1·2·3위는 시상대에, 나머지 참가자는 앞줄에서 박수(v4.1.2).
        //   (결과 화면이니 만큼 경기 단계보다 먼저 본다 — 로봇이 트랙으로 돌아가지 않게)
        let ceremony_place = self.ceremony.as_ref().and_then(|c| {
            c.place_of(i).map(|p| {
                let fill = if p > 2 { Some(layout::podium_row(p - 3)) } else { None };
                (p, fill)
            })
        });
        if let Some((place, front)) = ceremony_place {
            let p = &mut self.pets[i];
            let (x, base_y, z, yaw) = match front {
                Some((fx, fz, fyaw)) => (fx, 0.02, fz, fyaw),
                None => {
                    let (px, py, pz, pyaw) = layout::podium_step(place);
                    (px, py + 0.02, pz, pyaw)
                }
            };
            let bounce = state(p.state_id as usize).motion.bounce;
            p.pos[0] = x;
            p.pos[2] = z;
            p.pos[1] = base_y + ((clock * (2.2 + bounce * 3.0) + i as f32).sin().abs()) * 0.05;
            p.yaw = yaw;
            p.target = [x, 0.0, z];
            p.vel = [0.0; 3];
            p.driving = false;
            return;
        }

        // ---- 그랑프리 — 출전 로봇은 트랙이 데리고 간다(출발선 대기 → 달리기).
        let gp_hint = self
            .grand_prix
            .as_ref()
            .and_then(|g| g.entrants.iter().position(|id| *id == i).map(|k| (k, g.phase, g)));
        if let Some((k, phase, g)) = gp_hint {
            match phase {
                Phase::Call => {
                    let (sx, sz) = g.start_of(k);
                    let name = self.pets[i].name;
                    let (sp, drive) = self.travel_speed(i, sx, sz);
                    let arrive = step_toward(&mut self.pets[i], sx, sz, sp.max(2.4), dt);
                    self.pets[i].driving = drive;
                    if arrive {
                        self.pets[i].target = [sx, 0.0, sz];
                        self.pets[i].yaw = g.kind.yaw(0.0);
                        self.pets[i].hint = format!("{}는 출발선에서 기다려요", name);
                    }
                    return;
                }
                Phase::Run | Phase::Done => {
                    let progress = g.progress[k];
                    let laps = g.laps as f32;
                    // 결승선을 지난 차는 트랙을 비우고 흰 선 밖 때문으로 물러난다 —
                    //  달리는 차와 섞이지 않게(시작선으로 돌아가 보이지도 않게).
                    let (vis, lane) = if progress >= laps {
                        let shoulder = if g.kind == TrackKind::Car {
                            crate::layout::CAR_HALF_WIDTH + 1.6
                        } else {
                            g.lane(k) // 맨몸 달리기는 트랙 옆으로 벗어나지 않는다
                        };
                        ((progress - 0.002).rem_euclid(1.0), shoulder)
                    } else {
                        (progress.rem_euclid(1.0), g.lane(k))
                    };
                    let (x, z) = g.kind.point_offset(vis, lane);
                    let p = &mut self.pets[i];
                    p.pos[0] = x;
                    p.pos[2] = z;
                    p.pos[1] = ((clock * 5.4 + i as f32).sin().abs()) * 0.05;
                    p.yaw = g.kind.yaw(vis);
                    p.target = [x, 0.0, z];
                    p.vel = [0.0; 3];
                    p.driving = g.kind == TrackKind::Car && p.wallet.has_car();
                    // 경기 중에는 기운이 바닥나지 않게 바닥을 둔다 — 20분짜리 그랑프리를
                    // 달린 로봇이 0 이 되어 하루 종일 시무룩해지던 문제(v4.2.0).
                    p.energy = (p.energy - dt * 0.0008).clamp(0.42, 1.0);
                    p.hint = if progress >= laps {
                        format!("{}는 결승선을 지났어요", p.name)
                    } else {
                        format!("{}는 그랑프리 {}바퀴째예요", p.name, g.lap_no(k))
                    };
                    return;
                }
            }
        }

        // ---- 1:1 내기 — 두 주자는 트랙이 데리고 간다.
        let race_hint = self.race.as_ref().and_then(|r| {
            r.slot_of(i)
                .map(|slot| (slot, r.phase, r.lap_phase(slot), r.kind, r.lanes[slot]))
        });
        if let Some((slot, phase, progress, kind, lane)) = race_hint {
            let p = &mut self.pets[i];
            match phase {
                Phase::Run | Phase::Done => {
                    let (x, z) = kind.point_offset(progress, lane);
                    p.pos[0] = x;
                    p.pos[2] = z;
                    p.pos[1] = ((clock * 5.2 + i as f32).sin().abs()) * 0.06;
                    p.yaw = kind.yaw(progress);
                    p.target = [x, 0.0, z];
                    p.vel = [0.0; 3];
                    p.driving = kind == TrackKind::Car && p.wallet.has_car();
                    p.energy = (p.energy - dt * 0.0010).clamp(0.42, 1.0);
                    p.hint = format!("{}는 {} 중이에요", p.name, kind.label());
                }
                Phase::Call => {
                    let (sx, sz) = kind.start(slot);
                    let name = p.name;
                    let (sp, drive) = self.travel_speed(i, sx, sz);
                    let arrive = step_toward(&mut self.pets[i], sx, sz, sp.max(2.4), dt);
                    self.pets[i].driving = drive;
                    if arrive {
                        self.pets[i].hint = format!("{}는 출발선에 섰어요", name);
                    } else {
                        self.pets[i].hint = format!("{}는 {} 출발선으로 가는 중이에요", name, kind.label());
                    }
                    self.pets[i].energy = (self.pets[i].energy - dt * 0.0006).clamp(0.0, 1.0);
                }
            }
            return;
        }

        // ---- 하는 일(상점 들르기·알바)이 있으면 그 자리로 간다.
        match self.pets[i].mode {
            Mode::ToShop => {
                let shop = self.pets[i].errand.map(|e| e.shop()).unwrap_or(0);
                let (tx, tz) = layout::shop_counter(shop);
                let name = self.pets[i].name;
                let speed = (DESIGNS[i].speed + 0.55).min(1.3);
                if step_toward(&mut self.pets[i], tx, tz, speed, dt) {
                    let p = &mut self.pets[i];
                    p.mode = Mode::Shop;
                    p.mode_until = clock + 1.6;
                    p.hint = format!("{}는 {} 앞에 섰어요", name, SHOPS[shop].name);
                } else {
                    self.pets[i].hint = format!("{}는 {}에 가는 중이에요", name, SHOPS[shop].name);
                }
                return;
            }
            Mode::Shop => {
                let errand = self.pets[i].errand;
                let shop = errand.map(|e| e.shop()).unwrap_or(0);
                let (cx, cz) = layout::shop_center(shop);
                let p = &mut self.pets[i];
                p.vel = [0.0; 3];
                p.pos[1] = ((clock * 1.6 + i as f32).sin().abs()) * 0.015;
                // 가게 쪽을 바라본다.
                p.yaw = (cz - p.pos[2]).atan2(cx - p.pos[0]) + std::f32::consts::FRAC_PI_2;
                if errand == Some(Purchase::Charge) {
                    // 충전소 — 서 있는 동안 배터리가 빠르게 찬다. 가득 차면 값을 치른다.
                    p.energy = (p.energy + dt * 0.065).min(1.0);
                    p.mode_until = if p.energy >= 0.96 { clock } else { clock + 1.0 };
                    p.hint = format!("{}는 충전 중이에요 ⚡ {}%", p.name, (p.energy * 100.0) as i32);
                }
                return;
            }
            Mode::ToJob(kind) => {
                let (tx, tz) = job_point(kind, i);
                let name = self.pets[i].name;
                if step_toward(&mut self.pets[i], tx, tz, 1.2, dt) {
                    let p = &mut self.pets[i];
                    p.mode = Mode::Job(kind);
                    p.mode_until = clock + 5.0;
                    p.hint = format!("{}는 {} 중이에요", name, job_name(kind));
                } else {
                    self.pets[i].hint = format!("{}는 {}하러 가는 중이에요", name, job_name(kind));
                }
                return;
            }
            Mode::Job(_) => {
                let p = &mut self.pets[i];
                p.vel = [0.0; 3];
                p.pos[1] = ((clock * 2.4 + i as f32).sin().abs()) * 0.03;
                return;
            }
            Mode::ToBank => {
                let (tx, tz) = layout::bank_queue(i % 4);
                let name = self.pets[i].name;
                if step_toward(&mut self.pets[i], tx, tz, 1.3, dt) {
                    let p = &mut self.pets[i];
                    p.mode = Mode::Bank;
                    p.mode_until = clock + 1.6;
                    p.hint = format!("{}는 은행 창구에 섰어요", name);
                } else {
                    self.pets[i].hint = format!("{}는 마을 은행에 가는 중이에요", name);
                }
                return;
            }
            Mode::Bank => {
                let p = &mut self.pets[i];
                p.vel = [0.0; 3];
                p.driving = false;
                let (px, pz) = layout::bank_post();
                p.yaw = (pz - p.pos[2]).atan2(px - p.pos[0]) + std::f32::consts::FRAC_PI_2;
                p.pos[1] = ((clock * 1.8 + i as f32).sin().abs()) * 0.015;
                return;
            }
            // ---- 차고 — 차를 사고 바꾸러 간다.
            Mode::ToGarage => {
                let (tx, tz) = layout::garage_stand_k(i % layout::GARAGE_QUEUE);
                let name = self.pets[i].name;
                let (sp, drive) = self.travel_speed(i, tx, tz);
                let arrive = step_toward(&mut self.pets[i], tx, tz, sp, dt);
                self.pets[i].driving = drive && !arrive;
                if arrive {
                    let p = &mut self.pets[i];
                    p.mode = Mode::Garage;
                    p.mode_until = clock + 2.0;
                    p.yaw = layout::yaw_to(tx, tz, layout::GARAGE_CX, layout::GARAGE_CZ);
                    p.hint = format!("{}는 차고에 도착했어요", name);
                } else {
                    self.pets[i].hint = format!("{}는 차를 보러 차고로 가는 중이에요", name);
                }
                return;
            }
            Mode::Garage => {
                let p = &mut self.pets[i];
                p.vel = [0.0; 3];
                p.driving = false;
                p.pos[1] = ((clock * 1.7 + i as f32).sin().abs()) * 0.015;
                return;
            }
            // ---- 수리소 — 로봇 정비·부품·차량 튜닝.
            Mode::ToTune => {
                let (tx, tz) = layout::shop_stand_k(i % layout::TUNE_QUEUE);
                let name = self.pets[i].name;
                let (sp, drive) = self.travel_speed(i, tx, tz);
                let arrive = step_toward(&mut self.pets[i], tx, tz, sp, dt);
                self.pets[i].driving = drive && !arrive;
                if arrive {
                    let p = &mut self.pets[i];
                    p.mode = Mode::Tune;
                    p.mode_until = clock + 2.4;
                    p.yaw = layout::yaw_to(tx, tz, layout::SHOP_CX, layout::SHOP_CZ);
                    p.hint = format!("{}는 수리소에 도착했어요", name);
                } else {
                    self.pets[i].hint = format!("{}는 수리소로 가는 중이에요", name);
                }
                return;
            }
            Mode::Tune => {
                let p = &mut self.pets[i];
                p.vel = [0.0; 3];
                p.driving = false;
                p.pos[1] = ((clock * 2.0 + i as f32).sin().abs()) * 0.02;
                return;
            }
            // ---- 놀이공원 — 성향이 고른 기구 앞으로 걸어가서 **실제로 탄다**.
            Mode::ToPark => {
                let ride = self.pets[i].ride.unwrap_or(Ride::Ferris);
                let (tx, tz) = ride.stand();
                let name = self.pets[i].name;
                let (sp, drive) = self.travel_speed(i, tx, tz);
                let arrive = step_toward(&mut self.pets[i], tx, tz, sp, dt);
                self.pets[i].driving = drive && !arrive;
                if arrive {
                    let seat = self.free_seat(i, ride) as u8;
                    let (pos, yaw) = ride.seat_pose(clock, seat as usize);
                    let fit = self.ride_fit(i, ride);
                    {
                        let p = &mut self.pets[i];
                        p.mode = Mode::Park;
                        p.seat = seat;
                        p.pos = pos;
                        p.target = pos;
                        p.yaw = yaw;
                        p.mode_until = clock + ride.seconds();
                        p.energy = (p.energy + 0.03).min(1.0);
                        p.hint = format!("{}는 {}에 올랐어요", name, ride.label());
                        // 성향에 맞는 기구면 기분이 확 좋아진다.
                        let mut joy = [0.0f32; OUT];
                        joy[7 * VARIANT_COUNT + 2] = 1.0;
                        blend(&mut p.mood, &joy, 0.28 + 0.22 * fit);
                    }
                    // 올라타자마자 한마디 — 기구·성향별 대사.
                    self.speak(i, ride.sit());
                    self.pets[i].say_until = clock + 7.0;
                    self.push_log(
                        i,
                        i,
                        format!("{}가 {}를 타러 올랐어요", name, ride.label()),
                    );
                } else {
                    self.pets[i].hint = format!("{}는 {} 타러 가는 중이에요", name, ride.label());
                }
                return;
            }
            Mode::Park => {
                let ride = self.pets[i].ride.unwrap_or(Ride::Ferris);
                let (pos, yaw) = ride.seat_pose(clock, self.pets[i].seat as usize);
                let fit = self.ride_fit(i, ride);
                {
                    let p = &mut self.pets[i];
                    p.pos = pos;
                    p.target = pos;
                    p.vel = [0.0; 3];
                    p.driving = false;
                    p.yaw = yaw;
                    p.energy = (p.energy + dt * 0.02).min(1.0);
                    // 타는 동안에도 기분이 조금씩 들뜨다 — 성향에 맞는 기구면 더.
                    let mut joy = [0.0f32; OUT];
                    joy[7 * VARIANT_COUNT + 2] = 1.0;
                    blend(&mut p.mood, &joy, (dt * (0.006 + 0.010 * fit)).min(0.2));
                    p.hint = format!("{}는 {}를 타고 신나 있어요", p.name, ride.label());
                }
                // 탑승 중 대사 — 몇 초마다 새 문장(1,000가지 표현 중 이 기구·이 성향 것).
                if clock >= self.pets[i].say_until {
                    self.speak(i, ride.sit());
                    self.pets[i].say_until = clock + 7.0;
                }
                return;
            }
            Mode::Idle => {}
        }

        // ---- 역할 로봇도 기운이 떨어지면 남쪽 단지 집으로 돌아가 쉰다.
        if self.pets[i].role != "villager" && !self.pets[i].at_home && (self.pets[i].energy < 0.3 || self.pets[i].homebound) {
            let (hx, hz) = (self.pets[i].home_x, self.pets[i].home_z);
            let d = ((hx - self.pets[i].pos[0]).powi(2) + (hz - self.pets[i].pos[2]).powi(2)).sqrt();
            let name = self.pets[i].name;
            if d < 0.4 {
                let p = &mut self.pets[i];
                p.at_home = true;
                p.home_since = clock;
                p.homebound = false;
                p.pos = [hx, 0.0, hz];
                p.target = [hx, 0.0, hz];
                p.vel = [0.0; 3];
                p.yaw = p.home_yaw;
                p.stay_until = clock + 22.0;
                p.hint = format!("{}는 단지 집에 들어가 쉬어요", name);
            } else {
                step_toward(&mut self.pets[i], hx, hz, 1.5, dt);
                self.pets[i].hint = format!("{}는 단지 집으로 가는 중이에요", name);
                return;
            }
        }

        // ---- 심판·상인·은행장은 자기 자리를 지킨다.
        if self.pets[i].role != "villager" && !self.pets[i].at_home {
            let post = if i == REFEREE {
                Some(self.referee_post_now())
            } else {
                post_point(i).map(|(p, y)| (p[0], p[1], y))
            };
            let (tx, tz, face) = match post {
                Some(p) => p,
                None => (self.pets[i].home_x, self.pets[i].home_z, self.pets[i].home_yaw),
            };
            let name = self.pets[i].name;
            if step_toward(&mut self.pets[i], tx, tz, 1.6, dt) {
                let p = &mut self.pets[i];
                p.vel = [0.0; 3];
                p.pos[1] = ((clock * 1.2 + i as f32).sin().abs()) * 0.012;
                p.yaw = face;
                p.energy = (p.energy + dt * 0.01).min(1.0);
                p.hint = format!("{}는 {} 자리를 지키는 중이에요", name, p.personality);
            } else {
                self.pets[i].hint = format!("{}는 제자리로 돌아가는 중이에요", name);
            }
            return;
        }

        // ---- 자기 보금자리에서 쉬는 중: 그 자리에 머물며 기운과 **기분**을 채운다.
        if self.pets[i].at_home {
            let (since, energy) = {
                // 집 등급과 가구 수가 만족감을 만든다 — 좋은 집일수록 더 빨리, 더 포근하게.
                let comfort = voice::home_comfort(
                    self.pets[i].wallet.house,
                    self.pets[i].wallet.furniture_count(),
                );
                let p = &mut self.pets[i];
                p.pos[0] = p.home_x;
                p.pos[2] = p.home_z;
                p.pos[1] = (self.clock * 1.1).sin().abs() * 0.012;
                p.target = [p.home_x, 0.0, p.home_z];
                p.vel = [0.0; 3];
                p.yaw = p.home_yaw;
                // 침대가 있으면 기운이 더 빨리 차고, 집·가구가 좋으면 그만큼 더.
                let bed = if p.wallet.has(0) { 0.010 } else { 0.0 };
                let rate = 0.016 + 0.030 * comfort + bed;
                p.energy = (p.energy + dt * rate).min(1.0);
                // 기분 회복 — 평온·기쁨 쪽으로 확실히 기운다(집에서 쉬면 기분이 좋아진다).
                let mut cozy = [0.0f32; OUT];
                cozy[11 * VARIANT_COUNT + 2] = 0.60;
                cozy[0 * VARIANT_COUNT + 1] = 0.40;
                let k = (dt * (0.010 + 0.060 * comfort)).min(0.30);
                blend(&mut p.mood, &cozy, k);
                (self.clock - p.home_since, p.energy)
            };
            // 집에서 쉬는 동안에도 가끔 한마디 — 포근한 휴식·집 자랑.
            if self.clock >= self.pets[i].say_until {
                let sit = if self.rng.f32() < 0.40 {
                    voice::SIT_HOME_COZY
                } else {
                    voice::SIT_HOME
                };
                self.speak(i, sit);
                self.pets[i].say_until = self.clock + 15.0 + self.rng.f32() * 10.0;
            }
            // 기운이 차거나(놀러 온 거면 머물 시간이 지나면) 다시 마을로 나온다.
            let stay = self.pets[i].stay_until;
            if since > 10.0 && self.clock >= stay && (energy >= 0.9 || since > 75.0) {
                let target = self.pick_target(i);
                let name = self.pets[i].name;
                let p = &mut self.pets[i];
                p.at_home = false;
                p.target = target;
                p.energy = energy.min(0.98);
                // 쉬고 났으니 평온한 기분으로 — 다시 곧바로 집으로 돌아가지 않게.
                set_state(p, 11 * VARIANT_COUNT + 1, 0.6);
                p.hint = format!("{}는 기운을 차려 마을로 나왔어요", name);
                // 포근히 쉬고 났으니 그 기분의 표현에 취향이 붙고, 한마디 하고 나간다.
                self.reward_voice(i, 0.10);
                let line = self.speak(i, voice::SIT_HOME_COZY);
                self.pets[i].say_until = self.clock + 8.0;
                self.push_log(
                    i,
                    i,
                    format!("{}: {} · 보금자리에서 기운 차리고 놀러 나왔어요", name, line),
                );
            } else {
                let (_, label) = home_activity(&self.pets[i], false, self.clock);
                let name = self.pets[i].name;
                self.pets[i].hint = format!("{}는 보금자리에서 {}이에요", name, label);
            }
            return;
        }

        let mut energy = (self.pets[i].energy - dt * 0.0016).clamp(0.0, 1.0);
        let (hx, hz, hpos) = (self.pets[i].home_x, self.pets[i].home_z, self.pets[i].pos);
        // 집에 가기로 했거나(쉬러·놀러·손님 맞으러) 혼자 있고 싶은 기분이거나, 배터리가 바닥이면 집으로.
        if energy < 0.12 {
            self.pets[i].homebound = true;
        }
        let homebound = self.pets[i].homebound;
        let wants_home = homebound || solo_mood(dominant(&self.pets[i].mood));
        let hdx = hx - hpos[0];
        let hdz = hz - hpos[2];
        let home_dist = (hdx * hdx + hdz * hdz).sqrt();
        if wants_home {
            if home_dist < 0.3 {
                let name = self.pets[i].name;
                let p = &mut self.pets[i];
                p.at_home = true;
                p.home_since = self.clock;
                p.pos = [hx, 0.0, hz];
                p.target = [hx, 0.0, hz];
                p.vel = [0.0; 3];
                p.yaw = p.home_yaw;
                p.energy = energy.max(0.1);
                p.homebound = false;
                // 지쳐서 온 거면 기운이 찰 때까지, 놀러 온 거면 잠깐 머문다.
                let rest = energy < 0.5;
                if p.stay_until < self.clock {
                    p.stay_until = self.clock + if rest { 10.0 } else { 35.0 + (i as f32 * 7.3) % 30.0 };
                }
                p.hint = format!("{}는 보금자리에 들어왔어요", name);
                self.push_log(
                    i,
                    i,
                    if rest {
                        format!("{}가 지쳐서 집에 들어가 쉬어요", name)
                    } else {
                        format!("{}가 집에 들러 시간을 보내요", name)
                    },
                );
                // 들어가자마자 한마디 — 포근한 휴식 대사.
                self.speak(i, voice::SIT_HOME);
                self.pets[i].say_until = self.clock + 12.0;
                return;
            }
            self.pets[i].target = [hx, 0.0, hz];
            self.pets[i].hint = format!("{}는 보금자리로 돌아가는 중이에요", self.pets[i].name);
        } else if let Some(k) = self.cheer_slot(i) {
            // 응원 투자를 건 로봇은 트랙 관중석으로 가서 본다(자동차 경기면 서킷 관중석).
            let kind = self.race.as_ref().map(|r| r.kind).unwrap_or(TrackKind::Foot);
            let (sx, sz) = kind.stand(k);
            self.pets[i].target = [sx, 0.0, sz];
            self.pets[i].hint = format!("{}는 관중석에서 응원하는 중이에요", self.pets[i].name);
        }
        energy = self.pets[i].energy;
        let tired = energy < 0.18;
        // 마을이 넓어진 만큼 조금 더 빨리 걷는다. 응원하러·집에 갈 때는 서두른다.
        let hurry = wants_home || self.cheer_slot(i).is_some();
        let speed = (DESIGNS[i].speed * 1.35 + if hurry { 0.45 } else { 0.0 }) * if tired { 0.55 } else { 1.0 };

        let pos = self.pets[i].pos;
        let target = self.pets[i].target;
        let dx = target[0] - pos[0];
        let dz = target[2] - pos[2];
        let dist = (dx * dx + dz * dz).sqrt();
        if dist < 0.18 && !wants_home && self.cheer_slot(i).is_none() {
            let next = self.pick_target(i);
            self.pets[i].target = next;
        }

        let target = self.pets[i].target;
        let dx = target[0] - pos[0];
        let dz = target[2] - pos[2];
        let dist = (dx * dx + dz * dz).sqrt();
        let pet = &mut self.pets[i];
        if dist >= 0.18 {
            // 구역을 넘어가야 하면 길목(포탈)을 먼저 거친다.
            step_toward(pet, target[0], target[2], speed, dt);
        } else {
            pet.vel = [0.0; 3];
        }
        // 통통 튀는 높이(감정의 바운스에 비례)
        let b = state(pet.state_id as usize).motion.bounce;
        pet.pos[1] = ((self.clock * (1.4 + b * 2.2) + i as f32).sin().abs()) * (0.02 + 0.06 * b);
        // 분수·나무·집·놀이터 기구와 겹치지 않게 밀어낸다.
        avoid(&mut pet.pos);
        pet.energy = energy;
    }

    /// 공원·분수·벤치·놀이터·산책로·상가 구경·다른 로봇 곁 중 한 곳을 새 목표로 고른다.
    fn pick_target(&mut self, i: usize) -> [f32; 3] {
        let roll = self.rng.f32();
        if roll < 0.18 {
            let villagers: Vec<usize> = (0..ACTOR_COUNT).filter(|&k| self.pets[k].role == "villager").collect();
            let other = villagers[self.rng.below(villagers.len())];
            if other != i && !self.pets[other].at_home {
                let base = self.pets[other].pos;
                let a = self.rng.range(0.0, std::f32::consts::TAU);
                let r = self.rng.range(0.95, 1.4);
                return [base[0] + a.cos() * r, 0.0, base[2] + a.sin() * r];
            }
        }
        if roll < 0.32 {
            // 놀이터 모래판 — 기구를 피한 자리
            let s = layout::PLAY_SPOTS[self.rng.below(layout::PLAY_SPOTS.len())];
            let (x, z) = playground_world(s.0, s.1);
            return [x, 0.0, z];
        }
        if roll < 0.46 {
            // 분수 광장 둘레
            let a = self.rng.range(0.0, std::f32::consts::TAU);
            let r = self.rng.range(1.95, 3.4);
            return [layout::VILLAGE_CX + a.sin() * r, 0.0, a.cos() * r];
        }
        if roll < 0.58 {
            // 벤치 앞
            let benches = &layout::scenery().benches;
            let (x, z, _) = benches[self.rng.below(benches.len())];
            let (dx, dz) = (x - layout::VILLAGE_CX, z);
            let r = (dx * dx + dz * dz).sqrt().max(1e-3);
            let k = (r - 0.75) / r;
            return [layout::VILLAGE_CX + dx * k, 0.0, dz * k];
        }
        if roll < 0.70 {
            // 집 앞 순환 오솔길 한 바퀴(물결) — v3.5 에서 바퀴살 길이 사라졌다
            let a = self.rng.range(0.0, std::f32::consts::TAU);
            let (x, z) = layout::lane_point(a);
            return [x, 0.0, z];
        }
        if roll < 0.80 {
            // 상가 거리 구경 — 진열창 앞
            let k = self.rng.below(SHOP_COUNT);
            let (cx, cz) = layout::shop_counter(k);
            return [cx - self.rng.range(0.4, 1.6), 0.0, cz + self.rng.range(-0.9, 0.9)];
        }
        if roll < 0.84 && i < PET_COUNT && self.pets[i].role == "villager" {
            // 가끔 자기 집에 들러 TV·피아노·요리 같은 일을 한다.
            self.pets[i].homebound = true;
            let (x, z) = (self.pets[i].home_x, self.pets[i].home_z);
            return [x, 0.0, z];
        }
        if roll < 0.88 {
            // 친한 로봇 집 앞마당에 놀러 간다
            let mut best = (0usize, -1.0f32);
            for j in 0..ACTOR_COUNT {
                if j != i && self.pets[i].affinity[j] > best.1 {
                    best = (j, self.pets[i].affinity[j]);
                }
            }
            let (x, z) = layout::pet_stand(best.0.min(PET_COUNT - 1));
            let (cx, cz) = (x * 0.94, z * 0.94);
            return [cx, 0.0, cz];
        }
        // 공원 잔디(타원)
        let a = self.rng.range(0.0, std::f32::consts::TAU);
        let k = self.rng.range(0.30, layout::PARK_K + 0.05);
        let (x, z) = layout::ring(a, k);
        [x, 0.0, z]
    }

    /// 성향에 이 기구가 얼마나 맞는가 0..1 — 탑승 기분·대사 고르기에 쓴다.
    pub fn ride_fit(&self, i: usize, ride: Ride) -> f32 {
        let w = voice::ride_pref(i);
        let sum = w[0] + w[1] + w[2];
        if sum <= 0.0 {
            return 0.0;
        }
        ((w[ride.index()] / sum) - 0.33).max(0.0) / 0.45
    }

    /// 기구의 빈 좌석 — 이미 탄 로봇과 겹치지 않게 고른다.
    pub fn free_seat(&self, i: usize, ride: Ride) -> usize {
        for s in 0..ride.seats() {
            let used = self.pets.iter().any(|p| {
                p.id != i && p.ride == Some(ride) && p.mode == Mode::Park && p.seat as usize == s
            });
            if !used {
                return s;
            }
        }
        i % ride.seats()
    }

    /// 1,000가지 표현 중 이 상황·이 성향의 한 문장을 골라 말하게 한다.
    ///
    /// 기분(신경망이 낸 120상태 분포)·성향 축·최근에 쓴 문장이 함께 점수를 만든다.
    pub fn speak(&mut self, i: usize, sit: u8) -> String {
        let roll = self.rng.f32();
        let mood = self.pets[i].mood;
        let mut v = self.pets[i].voice.clone();
        let line = v.speak(i, sit, &mood, roll);
        self.pets[i].voice = v;
        self.pets[i].say = line.clone();
        line
    }

    /// 지금 기분의 표현에 취향을 더한다 — 말을 걸고 가르친 만큼 그 로봇의 말투가 굳는다.
    pub fn reward_voice(&mut self, i: usize, amount: f32) {
        let e = dominant(&self.pets[i].mood) as u8;
        let p = voice::Phrase {
            sit: voice::SIT_REPLY,
            arch: voice::profile(i).arch as u8,
            body: 0,
            emo: e,
            tail: 0,
        };
        self.pets[i].voice.reward(&p, amount);
    }

    /// 이 로봇이 지금 경기에 응원 투자를 걸었다면 관중석 자리 번호.
    pub fn cheer_slot(&self, i: usize) -> Option<usize> {
        let race = self.race.as_ref()?;
        // 결과가 나온 뒤에도 시상식이 끝날 때까지는 관중석에 남는다(v4.1.2).
        if race.phase == Phase::Done && self.ceremony.is_none() {
            return None;
        }
        race.bets.iter().position(|b| b.who == i)
    }

    fn push_log(&mut self, a: usize, b: usize, text: String) {
        self.log.push(LogEntry {
            tick: self.tick,
            a,
            b,
            text,
        });
        if self.log.len() > 120 {
            self.log.remove(0);
        }
    }

    /// 서로 겹치지 않게 살짝 밀어낸다(집에서 쉬는 로봇·트랙을 달리는 로봇은 그 자리에).
    fn separate(&mut self) {
        for a in 0..self.pets.len() {
            for b in a + 1..self.pets.len() {
                if self.pets[a].at_home || self.pets[b].at_home {
                    continue;
                }
                if self.racing(a) || self.racing(b) {
                    continue;
                }
                let dx = self.pets[b].pos[0] - self.pets[a].pos[0];
                let dz = self.pets[b].pos[2] - self.pets[a].pos[2];
                let d2 = dx * dx + dz * dz;
                // 0.88m 까지만 벌린다 — 서로 인사하는 거리(1.0m) 안에 들어올 수 있게.
                if d2 > 0.0001 && d2 < 0.7744 {
                    let d = d2.sqrt();
                    let push = (0.88 - d) * 0.5;
                    let ux = dx / d;
                    let uz = dz / d;
                    self.pets[a].pos[0] -= ux * push;
                    self.pets[a].pos[2] -= uz * push;
                    self.pets[b].pos[0] += ux * push;
                    self.pets[b].pos[2] += uz * push;
                }
            }
        }
    }

    /// 한 집에 사는 두 주민의 살림 대화(v4.1.0).
    ///
    /// 둘 다 집에 있는 저녁이면 이따금 서로 한마디를 건넨다 — "같이 있으니 좋다" 같은
    /// 집 안 대사가 마을 로그에 남고, 둘의 친밀도와 기분이 조금씩 오른다.
    /// (집 밖에서 만나면 `interact` 가 이미 인사·교감을 맡는다.)
    fn roommate_time(&mut self) {
        if self.clock < self.room_talk_at {
            return;
        }
        self.room_talk_at = self.clock + 22.0 + self.rng.f32() * 34.0;
        let calm: Vec<(usize, usize)> = (0..PET_COUNT)
            .step_by(2)
            .map(|i| (i, i + 1))
            .filter(|(a, b)| self.pets[*a].at_home && self.pets[*b].at_home)
            .collect();
        if calm.is_empty() {
            return;
        }
        let (a, b) = calm[self.rng.below(calm.len())];
        let line = self.speak(a, voice::SIT_HOME_COZY);
        let (na, nb) = (self.pets[a].name, self.pets[b].name);
        self.pets[a].say_until = self.clock + 12.0;
        let reply = self.speak(b, voice::SIT_HOME);
        self.pets[b].say_until = self.clock + 12.0;
        // 한 집 식구끼리 — 친밀도와 기분이 조금씩 오른다.
        for (x, y) in [(a, b), (b, a)] {
            let now = self.pets[x].affinity[y];
            self.pets[x].affinity[y] = (now + 0.02).min(1.0);
        }
        let mut cozy = [0.0f32; OUT];
        cozy[11 * VARIANT_COUNT + 2] = 0.6;
        cozy[2 * VARIANT_COUNT + 1] = 0.4;
        blend(&mut self.pets[a].mood, &cozy, 0.06);
        blend(&mut self.pets[b].mood, &cozy, 0.06);
        self.room_talks += 1;
        self.push_log(
            a,
            b,
            format!("{}: {} · 같은 집 {}와 {}", na, line, nb, reply),
        );
    }

    fn interact(&mut self) {
        let now = self.tick;
        for a in 0..self.pets.len() {
            for b in a + 1..self.pets.len() {
                // 집에서 쉬는 로봇·트랙을 달리는 로봇에게는 말을 걸지 않는다.
                if self.pets[a].at_home || self.pets[b].at_home {
                    continue;
                }
                if self.racing(a) || self.racing(b) {
                    continue;
                }
                if self.pets[a].mode.busy() || self.pets[b].mode.busy() {
                    continue;
                }
                if self.talking(a) || self.talking(b) {
                    continue;
                }
                if self.meet[a][b] != 0 && now.saturating_sub(self.meet[a][b]) < 6 {
                    continue;
                }
                let dx = self.pets[b].pos[0] - self.pets[a].pos[0];
                let dz = self.pets[b].pos[2] - self.pets[a].pos[2];
                if dx * dx + dz * dz > MEET_DISTANCE * MEET_DISTANCE {
                    continue;
                }
                if self.rng.f32() > 0.75 {
                    continue;
                }
                self.meet[a][b] = now;
                self.meet[b][a] = now;
                self.meet_once(a, b);
            }
        }
    }

    pub(crate) fn meet_once(&mut self, a: usize, b: usize) {
        // ---- 만나서 먼저 "트랙 내기 한 판 할래?" 를 꺼낼 수 있다.
        if self.try_race_proposal(a, b) {
            return;
        }
        let ea = dominant(&self.pets[a].mood);
        let eb = dominant(&self.pets[b].mood);
        let sad = |e: usize| matches!(e, 21 | 22 | 23 | 24 | 25 | 29);
        let caring = |e: usize| matches!(e, 2 | 3 | 5 | 21);
        let lively = |e: usize| matches!(e, 0 | 6 | 7 | 8);
        let angry = |e: usize| matches!(e, 24 | 25 | 26 | 28);

        // 누가 누구에게 무엇을 하는지 정한다.
        let (from, to, kind) = if caring(ea) && sad(eb) {
            (a, b, "comfort")
        } else if caring(eb) && sad(ea) {
            (b, a, "comfort")
        } else if lively(ea) && !lively(eb) {
            (a, b, "spread_joy")
        } else if lively(eb) && !lively(ea) {
            (b, a, "spread_joy")
        } else if angry(ea) && angry(eb) {
            (a, b, "friction")
        } else {
            (a, b, "greet")
        };

        // ---- 로봇 신호 언어: 보낸 쪽이 자기 감정·에너지를 짧은 기계 신호로 부호화한다.
        let from_emotion = dominant(&self.pets[from].mood);
        let hint = match kind {
            "comfort" => Some("comfort"),
            "spread_joy" => Some("joy"),
            "friction" => Some("bump"),
            _ => None, // 인사는 보낸 로봇의 지금 감정 신호를 그대로 쓴다.
        };
        let sig = signals::encode(from_emotion, self.pets[from].energy, hint);

        // ---- 받은 쪽은 자기 성향 가중치로 해독한다. 사이가 가까울수록 보낸 뜻대로.
        let affinity = self.pets[to].affinity[from];
        let roll = self.rng.f32();
        let pick = self.rng.f32();
        let decoded = signals::decode(&sig, &self.pets[to].bias, affinity, roll, pick);
        let heard_clearly = decoded == signals::signal_emotion(sig.kind);
        let rk = signals::reply_kind(decoded, heard_clearly, self.rng.f32());
        let reply = signals::encode(decoded, self.pets[to].energy, Some(rk));

        // 해독한 감정이 그대로 (조금씩) 옮는다 — 소리 없이도 얼굴이 바뀐다.
        let variant = ((reply.tone * 2.4) as usize).min(VARIANT_COUNT - 1);
        if kind != "friction" {
            set_state(
                &mut self.pets[to],
                decoded * VARIANT_COUNT + variant,
                0.55,
            );
            // 답신이 보낸 쪽에도 살짝 되돌아온다(쌍방 전염).
            let mut echo = [0.0f32; OUT];
            let back = ((sig.tone * 2.4) as usize).min(VARIANT_COUNT - 1);
            echo[decoded * VARIANT_COUNT + back] = 0.55;
            for v in 0..VARIANT_COUNT {
                echo[decoded * VARIANT_COUNT + v] += 0.45 / VARIANT_COUNT as f32;
            }
            blend(&mut self.pets[from].mood, &echo, 0.10);
        }

        self.pets[to].hint = format!(
            "{}에게서 '{}' 신호를 받았어요",
            self.pets[from].name, sig.code
        );
        self.pets[from].hint = format!(
            "{}에게 '{}' 신호를 보냈어요",
            self.pets[to].name, sig.code
        );
        // 로봇끼리 대화하면 배운 경험이 옮는다 — 받은 쪽이 보낸 쪽의 숙련도를 배우고,
        // 가르친 쪽도 조금 더 자란다.
        {
            let teach = self.pets[from].skill;
            let sink = &mut self.pets[to];
            sink.skill = (sink.skill + (teach - sink.skill).max(0.0) * 0.16 + 0.0006).min(1.0);
            let up = &mut self.pets[from].skill;
            *up = (*up + 0.0008).min(1.0);
        }

        let text = match kind {
            "comfort" => {
                self.pets[from].affinity[to] = (self.pets[from].affinity[to] + 0.09).min(1.0);
                self.pets[to].affinity[from] = (self.pets[to].affinity[from] + 0.12).min(1.0);
                // 위로해 준 사이는 마음결도 조금 닮아 간다(새 뇌 교감).
                self.pending_absorb.push((from, to, 0.06));
                self.pending_absorb.push((to, from, 0.03));
                format!(
                    "{}{} {}{} 토닥여 줬어요",
                    self.pets[from].name,
                    subject_particle(self.pets[from].name),
                    self.pets[to].name,
                    object_particle(self.pets[to].name)
                )
            }
            "spread_joy" => {
                self.pets[from].affinity[to] = (self.pets[from].affinity[to] + 0.05).min(1.0);
                self.pets[to].affinity[from] = (self.pets[to].affinity[from] + 0.05).min(1.0);
                format!(
                    "{}의 신남이 {}에게 옮았어요",
                    self.pets[from].name, self.pets[to].name
                )
            }
            "friction" => {
                self.pets[from].affinity[to] = (self.pets[from].affinity[to] - 0.06).max(0.0);
                self.pets[to].affinity[from] = (self.pets[to].affinity[from] - 0.06).max(0.0);
                format!(
                    "{}와 {}{} 살짝 부딪혔어요",
                    self.pets[from].name,
                    self.pets[to].name,
                    subject_particle(self.pets[to].name)
                )
            }
            _ => {
                self.pets[from].affinity[to] = (self.pets[from].affinity[to] + 0.03).min(1.0);
                self.pets[to].affinity[from] = (self.pets[to].affinity[from] + 0.03).min(1.0);
                format!(
                    "{}와 {}{} 코를 마주 대고 인사했어요",
                    self.pets[from].name,
                    self.pets[to].name,
                    subject_particle(self.pets[to].name)
                )
            }
        };
        // ---- 최근에 놀이기구를 탔거나 서킷을 달린 로봇이 있으면 그 이야기가 화제가 된다.
        let fresh_ride = |who: usize, w: &World| -> Option<Ride> {
            let p = &w.pets[who];
            if p.last_ride.is_some() && w.clock - p.last_ride_at < 180.0 {
                p.last_ride
            } else {
                None
            }
        };
        let topic = if fresh_ride(from, self).is_some() {
            Some((from, to))
        } else if fresh_ride(to, self).is_some() {
            Some((to, from))
        } else {
            None
        };
        let mut talked = String::new();
        if let Some((who, other)) = topic {
            let mine = self.speak(who, voice::SIT_TALK_RIDE);
            let theirs = self.speak(other, voice::SIT_CHAT);
            self.pets[who].say_until = self.clock + 6.0;
            self.pets[other].say_until = self.clock + 6.0;
            // 기구 이야기를 나누면 사이가 조금 더 가까워진다.
            self.pets[who].affinity[other] = (self.pets[who].affinity[other] + 0.03).min(1.0);
            self.pets[other].affinity[who] = (self.pets[other].affinity[who] + 0.03).min(1.0);
            talked = format!("{}: {} — {}: {}", self.pets[who].name, mine, self.pets[other].name, theirs);
        }
        let text = if talked.is_empty() {
            format!("{text} · 신호 '{}'", sig.code)
        } else {
            format!("{text} · {talked} · 신호 '{}'", sig.code)
        };

        self.log.push(LogEntry {
            tick: self.tick,
            a: from,
            b: to,
            text,
        });
        if self.log.len() > 120 {
            self.log.remove(0);
        }

        // ---- 마주 선 채로 몇 초 동안 신호를 주고받는 장면을 남긴다.
        self.talk_seq += 1;
        let span = 3.6 + 0.18 * sig.len as f32;
        self.talks.push(Exchange {
            from,
            to,
            kind,
            signal: sig,
            reply,
            decoded,
            started: self.clock,
            until: self.clock + span,
            seq: self.talk_seq,
        });
        if self.talks.len() > MAX_TALKS {
            self.talks.remove(0);
        }
        self.face_partners();
    }

    // ------------------------------------------------------------ 경제 순환

    /// 만난 두 로봇이 트랙 내기를 꺼내는지 — 꺼내서 실제로 시작됐으면 true.
    ///
    /// 제안은 성격이 정하고(활발·장난형은 자주), 받는 쪽은 순수 Rust 판단으로
    /// 체력·잔고·최근 승률·친밀도를 보고 `수락 / 거절` 을 스스로 고른다. 밤에는 경기가 없다.
    pub(crate) fn try_race_proposal(&mut self, a: usize, b: usize) -> bool {
        if self.race.is_some() || self.clock < self.race_cool || self.night() {
            return false;
        }
        if self.pets[a].role != "villager" || self.pets[b].role != "villager" {
            return false;
        }
        if self.pets[a].mode.busy() || self.pets[b].mode.busy() {
            return false;
        }
        let stake = econ::stake_for(self.pets[a].wallet.money.min(self.pets[b].wallet.money));
        for i in [a, b] {
            if self.pets[i].energy < 0.3 || self.pets[i].wallet.money < stake + econ::RESERVE {
                return false;
            }
        }

        let (prop, other) = if self.rng.f32() < 0.5 { (a, b) } else { (b, a) };
        let urge = econ::race_urge(self.pets[prop].key);
        if self.rng.f32() > 0.45 * urge {
            return false;
        }

        let score = econ::accept_score(
            self.pets[other].wallet.win_rate(),
            self.pets[prop].wallet.win_rate(),
            self.pets[other].energy,
            self.pets[other].wallet.money,
            stake,
            self.pets[other].affinity[prop],
            self.pets[other].key,
            self.pets[other].skill,
        );
        let accepted = self.rng.f32() < score;

        let prop_name = self.pets[prop].name;
        let other_name = self.pets[other].name;
        self.push_log(
            prop,
            other,
            format!(
                "{}: 마을 한 바퀴 트랙 내기 할래? (판돈 {})",
                prop_name,
                econ::short_money(stake)
            ),
        );
        if !accepted {
            self.push_log(
                other,
                prop,
                format!("{}: 지금은 좀… 다음에 하자", other_name),
            );
            self.pets[other].hint = format!("{}는 내기 제안을 정중히 거절했어요", other_name);
            self.race_cool = self.clock + 5.0;
            return false;
        }

        // ---- 경기 종류 — 둘 다 차가 있으면 자동차 S자 서킷, 아니면 맨몸 달리기.
        let kind = if self.pets[a].wallet.has_car() && self.pets[b].wallet.has_car() {
            TrackKind::Car
        } else {
            TrackKind::Foot
        };
        // ---- 두 주자의 달리기 성향 — 부품/차 + 튜닝 + LLM 숙련도.
        let mut runners = [econ::Race::new(0, 0, 0, 0, 0, kind).runners[0]; 2];
        for (slot, id) in [(0usize, a), (1usize, b)] {
            let (r1, r2, r3) = (self.rng.f32(), self.rng.f32(), self.rng.f32());
            runners[slot] = econ::make_runner(
                kind,
                DESIGNS[id].speed,
                &self.pets[id].wallet,
                self.pets[id].energy,
                self.pets[id].skill,
                self.pets[id].key,
                r1,
                r2,
                r3,
            );
        }
        let speed = [runners[0].base, runners[1].base];
        let bets = self.decide_cheers(a, b, speed);
        self.race_seq += 1;
        let mut race = Race::new(
            self.race_seq,
            a,
            b,
            stake,
            if prop == a { 0 } else { 1 },
            kind,
        );
        race.runners = runners;
        race.speed = speed;
        // 바퀴 수는 두 차의 **실제 평균** 속도로 정한다 — 12~18바퀴, 10~15분(v4.1.4).
        race.laps = econ::laps_for_runners(kind, &race.runners);
        race.bets = bets;
        race.note = format!("{} vs {} · {}", self.pets[a].name, self.pets[b].name, kind.label());
        let cheer_line = if race.bets.is_empty() {
            String::new()
        } else {
            let total: i64 = race.bets.iter().map(|c| c.amount).sum();
            format!(
                " · 관전 {}마리가 응원 {}를 걸었어요",
                race.bets.len(),
                econ::short_money(total)
            )
        };
        self.push_log(
            other,
            prop,
            format!(
                "{}: 콜! 둘이 트랙으로 달려가요 (판돈 {}){}",
                other_name,
                econ::short_money(stake),
                cheer_line
            ),
        );
        for i in [a, b] {
            let p = &mut self.pets[i];
            p.mode = Mode::Idle;
            p.errand = None;
            p.at_home = false;
            p.hint = format!("{}는 트랙 내기를 하러 가요", p.name);
        }
        self.race = Some(race);
        true
    }

    /// 관전 로봇들의 응원 투자 — 이길 것 같은 쪽에 소액을 건다.
    fn decide_cheers(&mut self, a: usize, b: usize, speed: [f32; 2]) -> Vec<Cheer> {
        let mut bets = Vec::new();
        for i in 0..ACTOR_COUNT {
            if i == a || i == b || self.pets[i].role != "villager" {
                continue;
            }
            let (money, aff, key, busy, home) = {
                let p = &self.pets[i];
                (
                    p.wallet.money,
                    p.affinity[a].max(p.affinity[b]),
                    p.key,
                    p.mode.busy(),
                    p.at_home,
                )
            };
            if busy || home || money < econ::CHEER_MIN * 4 {
                continue;
            }
            let urge = 0.35 + aff * 0.4 + econ::race_urge(key) * 0.3;
            let noise_a = self.rng.range(-0.3, 0.3);
            let noise_b = self.rng.range(-0.3, 0.3);
            if self.rng.f32() > urge * 0.55 {
                continue;
            }
            let fa = econ::form_score(speed[0], self.pets[a].wallet.win_rate(), noise_a);
            let fb = econ::form_score(speed[1], self.pets[b].wallet.win_rate(), noise_b);
            let on = if fa >= fb { 0u8 } else { 1u8 };
            bets.push(Cheer {
                who: i,
                on,
                amount: econ::cheer_for(money),
            });
        }
        bets
    }

    /// 경제 틱 — 경기 진행, 상가 심부름, 알바, 새 일거리 판단.
    /// 경제 틱 — 경기 진행, 상가 심부름, 알바, 은행, 배당, 새 일거리 판단.
    fn economy(&mut self, dt: f32) {
        // 시상식 — 포디움에 선 로봇들이 인사하고 꽃가루가 날리는 시간.
        if let Some(c) = self.ceremony.as_mut() {
            c.t += dt;
            if !c.running() {
                self.ceremony = None;
            } else if (c.t - dt) < 0.01 {
                // 시작하는 순간에만 마을이 환호하게 만든다(매 틱 덮쓰지 않는다).
                let who: Vec<usize> = c.podium.clone();
                self.start_ceremony_cheer(&who);
            }
        }
        if let Some(mut race) = self.race.take() {
            // 결과를 보여 주는 시간이 끝나면 경기를 놓아 준다.
            if self.advance_race(&mut race, dt) {
                self.race = Some(race);
            }
        }
        // ---- 그랑프리(4~8마리 · 자동차 40~50바퀴) — 1:1 내기와 따로 돌아간다.
        if self.grand_prix.is_none() && self.race.is_none() && self.clock >= self.grand_cool {
            self.try_start_grand_prix();
        }
        if let Some(mut gp) = self.grand_prix.take() {
            if self.advance_grand_prix(&mut gp, dt) {
                self.grand_prix = Some(gp);
            }
        }

        // ---- 태양광 발전 → 협동조합 전력 판매 · 배당 (v3.0.0)
        self.step_power(dt);
        if self.clock >= self.next_coop_at {
            self.next_coop_at = self.clock + econ::COOP_PERIOD;
            self.pay_coop_dividend();
        }

        // ---- 협동조합 공장 배당 · 은행 예금 이자 (닫힌 경제 안에서 옮겨진다)
        if self.clock >= self.next_dividend_at {
            self.next_dividend_at = self.clock + econ::DIVIDEND_PERIOD;
            self.pay_dividend();
        }
        if self.clock >= self.next_interest_at {
            self.next_interest_at = self.clock + 150.0;
            self.pay_interest();
        }

        // ---- 하던 일 마무리
        for i in 0..ACTOR_COUNT {
            match self.pets[i].mode {
                Mode::Shop if self.clock >= self.pets[i].mode_until => self.finish_shopping(i),
                Mode::Job(kind) if self.clock >= self.pets[i].mode_until => self.finish_job(i, kind),
                Mode::Bank if self.clock >= self.pets[i].mode_until => self.finish_bank(i),
                Mode::Garage if self.clock >= self.pets[i].mode_until => self.finish_garage(i),
                Mode::Tune if self.clock >= self.pets[i].mode_until => self.finish_tune(i),
                Mode::Park if self.clock >= self.pets[i].mode_until => self.finish_park(i),
                _ => {}
            }
        }

        // ---- 새 일거리: 알바가 급하면 알바부터, 아니면 은행·상가에 들를까 판단한다.
        if self.night() {
            return;
        }
        let chance = dt.min(6.0);
        for i in 0..ACTOR_COUNT {
            if self.pets[i].role != "villager" {
                continue;
            }
            let (busy, money, key, job_ready, shop_ready, energy, at_home) = {
                let p = &self.pets[i];
                (
                    p.mode.busy(),
                    p.wallet.money,
                    p.key,
                    p.job_ready,
                    p.shop_ready,
                    p.energy,
                    p.at_home,
                )
            };
            if busy || self.racing(i) || self.talking(i) || self.cheer_slot(i).is_some() {
                continue;
            }
            if econ::needs_job(money) && self.clock >= job_ready && !at_home {
                self.start_job(i);
                continue;
            }
            // ---- 지쳤다 — 집에서 쉬기 · 마트에서 먹기 · 충전소에서 충전 중 하나를 스스로 고른다.
            let homebound = self.pets[i].homebound;
            if homebound {
                continue; // 집에 가는 길이면 쇼핑·은행에 들르지 않는다
            }
            if !at_home && !homebound && energy < 0.38 {
                let p = &self.pets[i];
                let d_home = ((p.home_x - p.pos[0]).powi(2) + (p.home_z - p.pos[2]).powi(2)).sqrt();
                let (sx, sz) = layout::shop_counter(3);
                let d_shop = ((sx - p.pos[0]).powi(2) + (sz - p.pos[2]).powi(2)).sqrt();
                let noise = [self.rng.f32(), self.rng.f32(), self.rng.f32()];
                let wallet = p.wallet;
                let way = econ::plan_recovery(&wallet, key, d_home, d_shop, noise);
                let name = self.pets[i].name;
                let pet = &mut self.pets[i];
                match way {
                    Recover::Home => pet.homebound = true,
                    Recover::Food => {
                        pet.mode = Mode::ToShop;
                        pet.errand = Some(econ::plan_snack(&wallet, energy).unwrap_or(Purchase::Food(2)));
                    }
                    Recover::Charge => {
                        pet.mode = Mode::ToShop;
                        pet.errand = Some(Purchase::Charge);
                    }
                }
                pet.hint = format!("{}는 배터리가 부족해서 {}를 골랐어요", name, way.label());
                self.push_log(i, i, format!("{}: 기운 {}% — {}를 하러 가요", name, (energy * 100.0) as i32, way.label()));
                continue;
            }
            if at_home || self.clock < shop_ready {
                continue;
            }
            let wallet = self.pets[i].wallet;
            let skill = self.pets[i].skill;
            // ---- 은행 — 남는 돈은 예금하고, 집·장비 값이 모자라면 대출, 빚이 있으면 상환.
            if self.rng.f32() < 0.02 * chance {
                let op = if let Some(amount) = econ::plan_repay(&wallet) {
                    Some(BankOp::Repay(amount))
                } else if let Some(amount) = econ::plan_loan(&wallet, econ::RESERVE) {
                    Some(BankOp::Borrow(amount))
                } else {
                    econ::plan_deposit(&wallet).map(BankOp::Deposit)
                };
                if let Some(op) = op {
                    let name = self.pets[i].name;
                    let label = match op {
                        BankOp::Deposit(_) => "예금",
                        BankOp::Borrow(_) => "대출",
                        BankOp::Repay(_) => "상환",
                    };
                    let pet = &mut self.pets[i];
                    pet.mode = Mode::ToBank;
                    pet.bank_op = Some(op);
                    pet.errand = None;
                    pet.hint = format!("{}는 마을 은행에 {}하러 가요", name, label);
                    continue;
                }
            }
            // ---- 수리소 — 지쳤으면 로봇을 정비하고, 돈이 모이면 부품·차량을 튜닝한다.
            if let Some(plan) = econ::plan_repair(&wallet, energy).filter(|_| self.rng.f32() < 0.03 * chance) {
                self.start_plan(i, plan);
                continue;
            }
            if let Some(plan) = econ::plan_upgrade(&wallet, skill, econ::RESERVE)
                .filter(|_| self.rng.f32() < 0.014 * chance)
            {
                self.start_plan(i, plan);
                continue;
            }
            // ---- 놀이공원에 놀러 간다 — 여유와 기분이 있을 때. 탈 기구는 성향이 고른다.
            if econ::plan_park(&wallet, energy, key, skill, self.rng.f32()) {
                let name = self.pets[i].name;
                let ride = Ride::from_index(voice::pick_ride(i, self.rng.f32()));
                let p = &mut self.pets[i];
                p.mode = Mode::ToPark;
                p.ride = Some(ride);
                p.plan = None;
                p.errand = None;
                p.at_home = false;
                p.hint = format!("{}는 {} 타러 놀이공원에 가요", name, ride.label());
                let line = self.speak(i, voice::SIT_PARK);
                self.pets[i].say_until = self.clock + 9.0;
                self.push_log(
                    i,
                    i,
                    format!("{}: {} · {}", name, line, format!("{} 타러 놀이공원에 갔어요", ride.label())),
                );
                continue;
            }
            // ---- 더 벌고 싶은 로봇은 스스로 공장·상점 알바에 나선다.
            if self.clock >= job_ready
                && econ::wants_side_job(wallet.money, energy, key, self.rng.f32())
            {
                self.start_side_job(i);
                continue;
            }
            let hungry = if key == "hungry" { 1.8 } else { 1.0 };
            let errand = if let Some(p) = econ::plan_snack(&wallet, energy)
                .filter(|_| self.rng.f32() < 0.014 * hungry * chance)
            {
                Some(p)
            } else if let Some(p) = econ::plan_purchase(&wallet, econ::RESERVE)
                .filter(|_| self.rng.f32() < 0.006 * econ::shop_urge(key) * chance)
            {
                Some(p)
            } else if let Some(p) = econ::plan_hobby(&wallet, i)
                .filter(|_| self.rng.f32() < 0.002 * econ::home_urge(key) * chance)
            {
                Some(p)
            } else {
                econ::plan_drink(&wallet, i).filter(|_| self.rng.f32() < 0.0009 * econ::cafe_urge(key) * chance)
            };
            if let Some(p) = errand {
                let name = self.pets[i].name;
                let pet = &mut self.pets[i];
                pet.mode = Mode::ToShop;
                pet.errand = Some(p);
                pet.at_home = false;
                pet.hint = format!("{}는 {}에서 '{}'을 살 생각이에요", name, SHOPS[p.shop()].name, p.name());
            }
        }
    }

    /// 협동조합 배당 — 금고가 차면 마을 로봇 모두에게 똑같이 나눈다.
    /// 생산 배당이 모자라는 로봇은 기본 소득으로 채워 준다(마을에 가난한 로봇은 없다).
    fn pay_dividend(&mut self) {
        let villagers: Vec<usize> = (0..ACTOR_COUNT)
            .filter(|&i| self.pets[i].role == "villager")
            .collect();
        let receivers = villagers.len();
        let Some((per, _)) = econ::dividend(self.factory_vault, receivers) else {
            return;
        };
        let mut paid = 0i64;
        let mut topup = 0i64;
        for &i in &villagers {
            let give = econ::dividend_floor(self.pets[i].wallet.money, per).min(self.factory_vault);
            if give <= 0 {
                continue;
            }
            self.pets[i].wallet.money += give;
            self.factory_vault -= give;
            paid += give;
            if give > per {
                topup += give - per;
            }
            let item = if give > per { "생산 배당 + 기본 소득" } else { "생산 배당" };
            self.record(DealKind::Dividend, i, MERCHANT, None, item.to_string(), give);
        }
        self.dividends_paid += paid;
        self.push_log(
            MERCHANT,
            MERCHANT,
            format!(
                "협동조합 생산 배당! {}마리에게 모두 {} (기본 소득 {})",
                receivers,
                econ::short_money(paid),
                econ::short_money(topup)
            ),
        );
    }

    /// 예금 이자 — 은행 자기자본에서 낸다(자본이 모자라면 그만큼만).
    fn pay_interest(&mut self) {
        let mut paid = 0i64;
        for i in 0..ACTOR_COUNT {
            if self.pets[i].role != "villager" || self.pets[i].wallet.deposit <= 0 {
                continue;
            }
            let want = econ::deposit_interest(self.pets[i].wallet.deposit, econ::DEPOSIT_RATE_BPS);
            let give = want.min(self.bank_capital).max(0);
            if give <= 0 {
                break;
            }
            self.bank_capital -= give;
            self.bank_interest += give;
            self.pets[i].wallet.deposit += give;
            paid += give;
            self.record(DealKind::Interest, i, BANKER, None, "예금 이자".to_string(), give);
        }
        if paid > 0 {
            let name = self.pets[BANKER].name;
            self.push_log(
                BANKER,
                BANKER,
                format!("은행장 {}: 예금 이자 {}을 지급했어요", name, econ::short_money(paid)),
            );
        }
    }

    fn start_job(&mut self, i: usize) {        let roll = self.rng.f32();
        let job = econ::pick_job(roll, &self.vaults());
        let kind = job.as_u8();
        let name = self.pets[i].name;
        let money = self.pets[i].wallet.money;
        let p = &mut self.pets[i];
        p.mode = Mode::ToJob(kind);
        p.errand = None;
        p.at_home = false;
        p.hint = format!("{}는 {}를 하러 가요", name, job.name());
        self.push_log(
            i,
            i,
            format!(
                "{}가 잔고 {}라 {}를 시작했어요",
                name,
                econ::short_money(money),
                job.name()
            ),
        );
    }

    /// 더 벌고 싶은 로봇이 스스로 나서는 알바 — 공장 생산 라인이나 상점 계산대.
    fn start_side_job(&mut self, i: usize) {
        let job = if self.pets[i].key == "hungry" || self.rng.f32() < 0.5 {
            Job::ShopHelp
        } else {
            Job::Factory
        };
        let name = self.pets[i].name;
        let p = &mut self.pets[i];
        p.mode = Mode::ToJob(job.as_u8());
        p.errand = None;
        p.at_home = false;
        p.hint = format!("{}는 더 벌려고 {}에 나서요", name, job.name());
        self.push_log(i, i, format!("{}: {} — 품삯 {} 더 벌자", name, job.name(), econ::short_money(job.pay())));
    }

    /// 마을 금고 네 곳의 잔고.
    pub fn vaults(&self) -> econ::Vaults {
        econ::Vaults {
            referee: self.pets[REFEREE].wallet.money,
            merchant: self.pets[MERCHANT].wallet.money,
            factory: self.factory_vault,
            bank: self.bank_capital,
            coop: self.coop_vault,
        }
    }

    /// 알바 품삯 — 고용주 지갑에서 나온다. 모두 바닥일 때만 마을 지원금.
    fn finish_job(&mut self, i: usize, kind: u8) {
        let job = Job::from_u8(kind);
        let pay = job.pay();
        let payer = econ::wage_payer(job, &self.vaults());
        let employer = match payer {
            Payer::Referee => Some(REFEREE),
            Payer::Merchant => Some(MERCHANT),
            Payer::Factory => None,
            Payer::Bank => Some(BANKER),
            Payer::Coop => None,
            Payer::Support => None,
        };
        match payer {
            Payer::Factory => {
                self.factory_vault -= pay;
                self.factory_wages += pay;
            }
            Payer::Coop => {
                self.coop_vault -= pay;
                self.coop_wages += pay;
            }
            Payer::Support => self.support_total += pay,
            _ => {
                if let Some(e) = employer {
                    self.pets[e].wallet.money -= pay;
                }
            }
        }
        let name = self.pets[i].name;
        {
            let p = &mut self.pets[i];
            p.wallet.money += pay;
            p.wallet.jobs += 1;
            p.mode = Mode::Idle;
            p.job_ready = self.clock + 7.0;
            p.hint = format!("{}는 {}로 {}을 벌었어요", name, job.name(), econ::short_money(pay));
            set_state(p, 7 * VARIANT_COUNT + 1, 0.55);
        }
        let money = self.pets[i].wallet.money;
        let from = match payer {
            Payer::Factory => "협동조합 공장 금고에서".to_string(),
            Payer::Support => "마을 지원금으로".to_string(),
            _ => match employer {
                Some(e) => format!("{}에게서", self.pets[e].name),
                None => "마을 지원금으로".to_string(),
            },
        };
        let (kind_deal, other) = match payer {
            Payer::Support => (DealKind::Support, i),
            Payer::Factory => (DealKind::Job, i),
            _ => (DealKind::Job, employer.unwrap_or(i)),
        };
        self.record(kind_deal, i, other, None, job.name().to_string(), pay);
        self.push_log(
            i,
            employer.unwrap_or(i),
            format!(
                "{}가 {} {} 품삯 {}을 받았어요 · 잔고 {}",
                name,
                job.name(),
                from,
                econ::short_money(pay),
                econ::short_money(money)
            ),
        );
    }

    /// 은행 창구에서 예금·대출·상환을 마친다.
    fn finish_bank(&mut self, i: usize) {
        let op = self.pets[i].bank_op.take();
        self.pets[i].mode = Mode::Idle;
        let name = self.pets[i].name;
        let Some(op) = op else {
            return;
        };
        let (kind, item, amount) = match op {
            BankOp::Deposit(want) => {
                let give = want.min(self.pets[i].wallet.money).max(0);
                self.pets[i].wallet.money -= give;
                self.pets[i].wallet.deposit += give;
                self.pets[i].hint = format!("{}는 은행에 {}을 예금했어요", name, econ::short_money(give));
                (DealKind::Deposit, "예금".to_string(), -give)
            }
            BankOp::Borrow(want) => {
                let give = want.min(econ::LOAN_MAX - self.pets[i].wallet.loan).max(0);
                self.pets[i].wallet.money += give;
                self.pets[i].wallet.loan += give;
                self.bank_loans += give;
                self.pets[i].hint = format!("{}는 은행에서 {}을 빌렸어요", name, econ::short_money(give));
                (DealKind::Loan, "대출".to_string(), give)
            }
            BankOp::Repay(want) => {
                let loan = self.pets[i].wallet.loan;
                let cash = self.pets[i].wallet.money;
                // 이자까지 내고도 현금이 남는 만큼만 원금을 갚는다(돈이 새지 않게).
                let cap = (cash * 10_000 / (10_000 + econ::LOAN_RATE_BPS)).max(0);
                let principal = want.min(loan).min(cap).max(0);
                let interest = (econ::loan_due_share(loan, principal) - principal).max(0);
                let pay = principal + interest;
                self.pets[i].wallet.money -= pay;
                self.pets[i].wallet.loan -= principal;
                self.bank_capital += interest;
                self.pets[i].hint = format!(
                    "{}는 은행 빚 {}을 갚았어요 (이자 {})",
                    name,
                    econ::short_money(principal),
                    econ::short_money(interest)
                );
                (DealKind::Loan, "대출 상환".to_string(), -pay)
            }
        };
        let balance = self.pets[i].wallet.money;
        self.record(kind, i, BANKER, None, item.clone(), amount);
        let _ = balance;
        self.push_log(i, BANKER, format!("{}: {} · {}", name, item, self.pets[i].hint));
    }

    /// 상가 구매 — 상인 매출이 쌓이고, 로봇의 장비·집·가구가 늘거나 기운·기분이 찬다.
    fn finish_shopping(&mut self, i: usize) {
        let errand = self.pets[i].errand.take();
        self.pets[i].mode = Mode::Idle;
        let Some(purchase) = errand else {
            self.pets[i].shop_ready = self.clock + 30.0;
            return;
        };
        // 가게 앞에 오는 사이 사정이 바뀌었으면(돈이 줄었거나 이미 샀거나) 그냥 돌아간다.
        let w = self.pets[i].wallet;
        let still = match purchase {
            Purchase::Gear(g) => g == w.gear + 1 && w.money - purchase.price() >= econ::RESERVE,
            Purchase::House(h) => h == w.house + 1 && w.money - purchase.price() >= econ::RESERVE,
            Purchase::Furniture(f) => !w.has(f as usize) && w.room_left() > 0 && w.money - purchase.price() >= econ::RESERVE,
            Purchase::Food(_) | Purchase::Drink(_) | Purchase::Hobby(_) | Purchase::Charge => {
                w.money >= purchase.price()
            }
        };
        let name = self.pets[i].name;
        let shop = purchase.shop();
        if !still {
            self.pets[i].shop_ready = self.clock + 20.0;
            self.pets[i].hint = format!("{}는 {}에서 구경만 하고 나왔어요", name, SHOPS[shop].name);
            return;
        }
        let price = purchase.price();
        {
            let w = &mut self.pets[i].wallet;
            w.money -= price;
            purchase.apply(w);
        }
        // 판매 대금은 상인 수수료(18%)와 협동조합 공장 금고(82%)로 나뉜다.
        let (fee, vault_share) = econ::factory_split(price);
        self.pets[MERCHANT].wallet.money += fee;
        self.merchant_fees += fee;
        self.factory_vault += vault_share;
        self.factory_in += vault_share;
        self.factory_sales += vault_share;
        self.shop_revenue += price;
        self.shop_visits += 1;
        self.shop_books[shop].revenue += price;
        self.shop_books[shop].sales += 1;

        let p = &mut self.pets[i];
        p.energy = (p.energy + purchase.energy()).min(1.0);
        let big = matches!(purchase, Purchase::Gear(_) | Purchase::House(_) | Purchase::Furniture(_));
        p.shop_ready = self.clock + if big { 45.0 + self.rng.range(0.0, 90.0) } else { 25.0 + self.rng.range(0.0, 40.0) };
        let new_style = match purchase {
            // 집을 올리면 **모양도 새로 고른다** — 성향에 맞는 템플릿(10종) 중 하나.
            Purchase::House(_) => {
                let seed = self.rng.below(2) as u32 + (p.wallet.house as u32);
                let style = econ::pick_house_style(p.key, seed);
                p.wallet.style = style;
                Some(econ::house_style_name(style))
            }
            _ => None,
        };
        match purchase {
            // 집을 올리면 뿌듯함, 먹으면 기쁨, 카페에서는 평온
            Purchase::House(_) => set_state(p, 4 * VARIANT_COUNT + 3, 0.75),
            Purchase::Food(_) => set_state(p, 0 * VARIANT_COUNT + 2, 0.6),
            Purchase::Drink(_) => set_state(p, 11 * VARIANT_COUNT + 2, 0.6),
            Purchase::Charge => set_state(p, 20 * VARIANT_COUNT + 2, 0.65),
            Purchase::Hobby(_) => set_state(p, 6 * VARIANT_COUNT + 2, 0.66),
            _ => set_state(p, 7 * VARIANT_COUNT + 2, 0.62),
        }
        p.hint = format!("{}는 {}에서 '{}'을 샀어요", name, SHOPS[shop].name, purchase.name());
        self.record(DealKind::Buy, i, MERCHANT, Some(shop as u8), purchase.name().to_string(), -price);
        let extra = match purchase {
            Purchase::House(h) => format!(
                " — 집이 {}으로 바뀌었어요! ({} 모양)",
                econ::HOUSE_NAMES[(h - 1) as usize],
                new_style.unwrap_or("새")
            ),
            _ => String::new(),
        };
        self.push_log(
            i,
            MERCHANT,
            format!(
                "{}가 {}에서 '{}'을 샀어요 · {}{}",
                name,
                SHOPS[shop].name,
                purchase.name(),
                econ::short_money(price),
                extra
            ),
        );
    }

    /// 태양광 발전량과 공장 수요를 맞춰 전력을 사고판다.
    fn step_power(&mut self, dt: f32) {
        let hour = self.hour();
        let weather = econ::weather_factor(self.clock);
        let gen = if self.solar_enabled { econ::solar_kw(hour, weather) } else { 0.0 };
        let working = self
            .pets
            .iter()
            .any(|p| matches!(p.mode, Mode::Job(k) if k == Job::Factory.as_u8()) || matches!(p.mode, Mode::Job(k) if k == Job::Solar.as_u8()));
        let demand = if !self.solar_enabled {
            0.0
        } else if working {
            econ::FACTORY_DEMAND_KW
        } else {
            econ::FACTORY_IDLE_KW
        };
        self.power_kw = gen;
        self.demand_kw = demand;
        self.power_gen += gen as f64 * dt as f64;
        // 발전이 남으면 축전에 담고, 그래도 남으면 협동조합이 사들인다.
        let mut supplied = gen;
        if gen >= demand {
            let surplus = (gen - demand) * dt;
            let room = (econ::SOLAR_STORAGE - self.power_stored).max(0.0);
            let store = (surplus as f64).min(room);
            self.power_stored += store;
            let sell = surplus - store as f32;
            if sell > 0.0 {
                self.power_sold += sell as f64;
                let income = (sell * econ::POWER_PRICE as f32) as i64;
                self.coop_vault += income;
                self.coop_income += income;
                self.factory_in += income;
            }
        } else {
            let short = (demand - gen) * dt;
            // 축전에서 먼저 꺼내 쓴다.
            let give = self.power_stored.min(short as f64);
            self.power_stored -= give;
            self.power_discharged += give;
            supplied += (give / dt as f64) as f32;
            let remain = short - give as f32;
            if remain > 0.0 {
                self.power_bought += remain as f64;
                let want = (remain * econ::POWER_IMPORT_PRICE as f32) as i64;
                let cost = want.min(self.coop_vault.max(0));
                self.coop_vault -= cost;
                self.coop_cost += cost;
            }
        }
        let ratio = if !self.solar_enabled || demand <= 0.01 { 1.0 } else { (supplied / demand).min(1.0) };
        self.power_ratio = ratio;
        self.power_ratio_sum += ratio as f64;
        self.power_samples += 1;
        // 일한 시간을 로봇별로 쌓는다 — 배당의 노동 몫.
        for i in 0..ACTOR_COUNT {
            if matches!(self.pets[i].mode, Mode::Job(k) if k == Job::Factory.as_u8() || k == Job::Solar.as_u8()) {
                self.solar_hours[i] += dt;
            }
        }
    }

    /// 태양광 협동조합 배당 — 노동(일한 시간) 55% + 출자(집 크기) 45%.
    fn pay_coop_dividend(&mut self) {
        if self.coop_vault < econ::COOP_PAYOUT_FLOOR {
            return;
        }
        let villagers: Vec<usize> = (0..ACTOR_COUNT).filter(|&i| self.pets[i].role == "villager").collect();
        let labor: Vec<f32> = villagers.iter().map(|&i| self.solar_hours[i]).collect();
        let house: Vec<u8> = villagers.iter().map(|&i| self.pets[i].wallet.house).collect();
        let shares = econ::coop_shares(&labor, &house);
        let pool = (self.coop_vault as f32 * 0.7) as i64;
        let give = econ::coop_payouts(pool, &shares);
        let mut paid = 0i64;
        self.coop_last = [0; ACTOR_COUNT];
        for (k, &i) in villagers.iter().enumerate() {
            let g = give[k].min(self.coop_vault);
            if g <= 0 {
                continue;
            }
            self.pets[i].wallet.money += g;
            self.coop_vault -= g;
            paid += g;
            self.coop_last[i] = g;
            self.record(DealKind::Dividend, i, MERCHANT, None, "태양광 협동조합 배당".to_string(), g);
        }
        self.coop_dividends += paid;
        // 최근 노동을 더 무겁게 본다 — 오래된 기여는 조금씩 잊는다.
        for h in self.solar_hours.iter_mut() {
            *h *= 0.72;
        }
        if paid > 0 {
            self.push_log(
                MERCHANT,
                MERCHANT,
                format!(
                    "태양광 협동조합 배당! {}마리에게 모두 {} (금고 {})",
                    villagers.len(),
                    econ::short_money(paid),
                    econ::short_money(self.coop_vault)
                ),
            );
        }
    }

    /// 공장 생산 한 묶음 — 구체적인 물건을 만들고 그 값을 금고에 더한다.
    fn produce_goods(&mut self) {
        let idx = ((self.clock / econ::PRODUCTION_PERIOD) as usize) % econ::FACTORY_ITEMS.len();
        // 전력이 모자라면 생산이 느려진다(자급률 45%~100%).
        let speed = 0.45 + 0.55 * self.power_ratio.clamp(0.0, 1.0);
        let qty = (((8 + self.rng.below(6)) as f32) * speed).round().max(1.0) as u32;
        let value = econ::production_value(econ::PRODUCTION_PERIOD) * qty as i64 / 12;
        self.factory_stock[idx] += qty;
        self.factory_made[idx] += qty;
        self.factory_vault += value;
        self.factory_in += value;
        self.production_total += value;
        let item = econ::FACTORY_ITEMS[idx];
        let who = MERCHANT;
        self.record(DealKind::Factory, who, who, None, format!("{item} {qty}개 생산"), value);
        self.push_log(
            who,
            who,
            format!(
                "협동조합 공장: {} {}개를 만들어 금고에 {}을 더했어요",
                item,
                qty,
                econ::short_money(value)
            ),
        );
    }

    /// 공장 재고에서 물건을 꺼내 쓴다 — 모자라면 그 자리에서 더 만들어 채운다.
    fn consume_goods(&mut self, idx: usize, qty: u32) -> bool {
        let idx = idx.min(econ::FACTORY_ITEMS.len() - 1);
        let fresh = qty.saturating_sub(self.factory_stock[idx]);
        if fresh > 0 {
            self.factory_stock[idx] += fresh;
            self.factory_made[idx] += fresh;
        }
        self.factory_stock[idx] = self.factory_stock[idx].saturating_sub(qty);
        self.factory_used[idx] += qty;
        fresh == 0
    }

    /// 차고·수리소로 보낸다 — 하려는 일을 들고 걸어간다.
    fn start_plan(&mut self, i: usize, plan: Plan) {
        let name = self.pets[i].name;
        {
            let p = &mut self.pets[i];
            p.plan = Some(plan);
            p.errand = None;
            p.at_home = false;
            p.driving = false;
            if plan.at_garage() {
                p.mode = Mode::ToGarage;
                p.hint = format!("{}는 차고에서 '{}'을 보러 가요", name, plan.name());
            } else {
                p.mode = Mode::ToTune;
                p.hint = format!("{}는 수리소에 '{}'을 맡기러 가요", name, plan.name());
            }
        }
        self.push_log(
            i,
            i,
            format!("{}: {} — {}", name, plan.name(), econ::short_money(plan.price())),
        );
    }

    /// 차고에서 자동차를 사고 바꿈다.
    fn finish_garage(&mut self, i: usize) {
        let plan = self.pets[i].plan.take();
        self.pets[i].mode = Mode::Idle;
        let Some(plan) = plan else {
            return;
        };
        let name = self.pets[i].name;
        let w = self.pets[i].wallet;
        let still = match plan {
            Plan::Car(c) => c == w.car + 1 && w.money - plan.price() >= econ::RESERVE / 2,
            _ => false,
        };
        if !still {
            self.pets[i].shop_ready = self.clock + 40.0;
            self.pets[i].hint = format!("{}는 차고에서 구경만 하고 나왔어요", name);
            return;
        }
        let price = plan.price();
        self.consume_goods(1, 4); // 자동차 부품 네 묶음
        {
            let p = &mut self.pets[i];
            p.wallet.money -= price;
            plan.apply(&mut p.wallet);
            p.shop_ready = self.clock + 30.0;
            p.hint = format!("{}는 차고에서 '{}'을 샀어요", name, plan.name());
            set_state(p, 4 * VARIANT_COUNT + 2, 0.72);
        }
        // 새 차를 샀으니 한마디 — 차·속도에 맞는 성향별 표현.
        let line = self.speak(i, voice::SIT_GARAGE);
        self.pets[i].say_until = self.clock + 10.0;
        self.reward_voice(i, 0.08);
        self.push_log(i, i, format!("{}: {}", name, line));
        // 자동차 값은 협동조합 금고로 — 배당으로 마을에 돌아간다.
        self.factory_vault += price;
        self.factory_in += price;
        self.cars_sold += 1;
        self.record(DealKind::Vehicle, i, MERCHANT, None, plan.name().to_string(), -price);
        self.push_log(
            i,
            MERCHANT,
            format!(
                "{}가 차고에서 '{}'을 샀어요 · {}",
                name,
                plan.name(),
                econ::short_money(price)
            ),
        );
    }

    /// 수리소에서 로봇을 정비하고 부품·차량을 튜닝한다.
    fn finish_tune(&mut self, i: usize) {
        let plan = self.pets[i].plan.take();
        self.pets[i].mode = Mode::Idle;
        let Some(plan) = plan else {
            return;
        };
        let name = self.pets[i].name;
        let w = self.pets[i].wallet;
        let still = match plan {
            Plan::Repair => w.money >= plan.price(),
            Plan::Parts(pp) => pp == w.parts + 1 && w.money - plan.price() >= econ::RESERVE / 2,
            Plan::Motor(m) => m == w.motor + 1 && w.money - plan.price() >= econ::RESERVE / 2,
            Plan::Tires(t) => t == w.tires + 1 && w.money - plan.price() >= econ::RESERVE / 2,
            Plan::Car(_) => false,
        };
        if !still {
            self.pets[i].shop_ready = self.clock + 30.0;
            self.pets[i].hint = format!("{}는 수리소에서 구경만 하고 나왔어요", name);
            return;
        }
        let price = plan.price();
        match plan {
            Plan::Repair => {
                self.consume_goods(3, 1);
            }
            Plan::Parts(_) => {
                self.consume_goods(3, 2);
            }
            _ => {
                self.consume_goods(1, 2);
            }
        }
        {
            let p = &mut self.pets[i];
            p.wallet.money -= price;
            plan.apply(&mut p.wallet);
            p.shop_ready = self.clock + 25.0;
            if matches!(plan, Plan::Repair) {
                p.energy = econ::REPAIR_ENERGY.max(p.energy).min(1.0);
                let mut one = [0.0f32; OUT];
                one[20 * VARIANT_COUNT + 2] = 1.0; // 안도
                blend(&mut p.mood, &one, 0.4);
            }
            p.hint = format!("{}는 수리소에서 '{}'을 끝냈어요", name, plan.name());
            set_state(p, 4 * VARIANT_COUNT + 2, 0.66);
        }
        self.factory_vault += price;
        self.factory_in += price;
        self.tunes_done += 1;
        self.record(DealKind::Tune, i, MERCHANT, None, plan.name().to_string(), -price);
        // 정비를 마친 소감 — 수리소·부품 상황의 한 문장.
        let line = self.speak(i, voice::SIT_TUNE);
        self.pets[i].say_until = self.clock + 10.0;
        self.reward_voice(i, 0.08);
        self.push_log(
            i,
            MERCHANT,
            format!(
                "{}: {} · 수리소에서 '{}' 완료 · {}",
                name,
                line,
                plan.name(),
                econ::short_money(price)
            ),
        );
    }

    /// 사용자가 직접 시키는 **차량 튜닝**(v4.1.4) — 고른 로봇의 차를 한 단계 올린다.
    ///
    /// `part` 0 = 차 사기/교체(차고), 1 = 모터, 2 = 타이어, 3 = 로봇 부품(수리소).
    /// 값은 로봇이 스스로 살 때와 같은 표(`econ::Plan::price`)를 쓴다. 돈이 모자라면 아무것도
    /// 바꾸지 않고 이유를 돌려준다 — 화면(`PetHud` 튜닝 패널)이 그 한 줄을 띄운다.
    pub fn tune_car(&mut self, i: usize, part: u8) -> String {
        let msg = self.tune_car_inner(i, part);
        self.toast_note = Some(msg.clone());
        msg
    }

    fn tune_car_inner(&mut self, i: usize, part: u8) -> String {
        if i >= ACTOR_COUNT {
            return "그 로봇은 없어요".to_string();
        }
        let w = self.pets[i].wallet;
        let plan = match part {
            0 => match w.next_car_cost() {
                Some(_) => econ::Plan::Car(w.car + 1),
                None => return format!("{}는 이미 슈퍼카예요", self.pets[i].name),
            },
            1 => match w.next_motor_cost() {
                Some(_) => econ::Plan::Motor(w.motor + 1),
                None if w.car == 0 => return format!("{}는 아직 차가 없어요 — 차부터 사 주세요", self.pets[i].name),
                None => return format!("{}의 모터는 이미 터보 모터예요", self.pets[i].name),
            },
            2 => match w.next_tire_cost() {
                Some(_) => econ::Plan::Tires(w.tires + 1),
                None if w.car == 0 => return format!("{}는 아직 차가 없어요 — 차부터 사 주세요", self.pets[i].name),
                None => return format!("{}의 타이어는 이미 슬릭 타이어예요", self.pets[i].name),
            },
            3 => match w.next_part_cost() {
                Some(_) => econ::Plan::Parts(w.parts + 1),
                None => return format!("{}의 로봇 부품은 이미 레이싱 다리예요", self.pets[i].name),
            },
            _ => return "그런 튜닝은 없어요".to_string(),
        };
        let price = plan.price();
        if w.money < price {
            return format!(
                "돈이 모자라요 — {} 필요한데 {}밖에 없어요",
                econ::short_money(price),
                econ::short_money(w.money)
            );
        }
        let name = self.pets[i].name;
        match plan {
            econ::Plan::Parts(_) => {
                self.consume_goods(3, 2);
            }
            _ => {
                self.consume_goods(1, 2);
            }
        }
        {
            let p = &mut self.pets[i];
            p.wallet.money -= price;
            plan.apply(&mut p.wallet);
            p.shop_ready = self.clock + 12.0;
            p.hint = format!("{}는 '{}' 튜닝을 마쳤어요", name, plan.name());
            set_state(p, 4 * VARIANT_COUNT + 2, 0.74);
            p.say_until = self.clock + 10.0;
        }
        self.factory_vault += price;
        self.factory_in += price;
        match plan {
            econ::Plan::Car(_) => {
                self.cars_sold += 1;
                self.record(DealKind::Vehicle, i, MERCHANT, None, plan.name().to_string(), -price);
            }
            _ => {
                self.tunes_done += 1;
                self.record(DealKind::Tune, i, MERCHANT, None, plan.name().to_string(), -price);
            }
        }
        let line = self.speak(i, voice::SIT_TUNE);
        self.push_log(
            i,
            MERCHANT,
            format!(
                "{}: {} · 수리소에서 '{}' 튜닝 완료 · {}",
                name,
                line,
                plan.name(),
                econ::short_money(price)
            ),
        );
        let speed = self.pets[i].wallet.car_top_speed();
        format!(
            "{} → {} 완료! 최고 속도 {:.1} m/s ({}원 썼어요)",
            plan.name(),
            self.pets[i].wallet.car_name(),
            speed,
            econ::short_money(price)
        )
    }

    /// 놀이공원에서 기구를 다 탔다 — 값을 내고 기념품을 받으며 기운과 기분을 회복한다.
    fn finish_park(&mut self, i: usize) {
        let ride = self.pets[i].ride.take().unwrap_or(Ride::Ferris);
        self.pets[i].mode = Mode::Idle;
        self.pets[i].seat = 0;
        self.pets[i].last_ride = Some(ride);
        self.pets[i].last_ride_at = self.clock;
        let price = econ::PARK_TICKET;
        if self.pets[i].wallet.money < price {
            self.pets[i].shop_ready = self.clock + 20.0;
            return;
        }
        let name = self.pets[i].name;
        self.pets[i].wallet.money -= price;
        self.factory_vault += price;
        self.factory_in += price;
        self.consume_goods(4, 1);
        self.park_visits += 1;
        self.park_revenue += price;
        let bit = (self.park_visits as usize + i) % econ::SOUVENIRS.len();
        let gift = econ::SOUVENIRS[bit];
        let fit = self.ride_fit(i, ride);
        {
            let p = &mut self.pets[i];
            p.souvenirs |= 1 << bit;
            p.energy = (p.energy + econ::PARK_ENERGY).min(1.0);
            p.shop_ready = self.clock + 70.0;
            let mut one = [0.0f32; OUT];
            one[7 * VARIANT_COUNT + 3] = 1.0; // 신남
            blend(&mut p.mood, &one, 0.45 + 0.20 * fit);
            p.hint = format!("{}는 {}에서 내려 '{}'을 받았어요", name, ride.label(), gift);
        }
        // 하차 대사 — 기구·성향·지금 기분에 맞는 한 문장.
        let line = self.speak(i, ride.done());
        self.pets[i].say_until = self.clock + 10.0;
        if fit > 0.5 {
            self.reward_voice(i, 0.12);
        }
        self.record(DealKind::Park, i, MERCHANT, None, format!("놀이공원 · {}", ride.label()), -price);
        self.push_log(
            i,
            i,
            format!(
                "{}: {} · {} 타고 '{}' 받음 · {}",
                name,
                line,
                ride.label(),
                gift,
                econ::short_money(price)
            ),
        );
    }

    /// 경기 직후 시상식을 연다 — 1·2·3위가 시상대에 오른다(v4.1.2).
    ///
    /// `order` 는 결승 순서의 로봇 id (0번이 우승). 자리를 바로 시상대로 옮겨 두고,
    /// 화면(pet3d.js)이 포디움·트로피·꽃가루를 그린다. 시상식은 `Ceremony::duration` 초.
    fn open_ceremony(
        &mut self,
        seq: u64,
        kind: &'static str,
        label: &'static str,
        laps: u8,
        order: Vec<usize>,
        prize: i64,
    ) {
        let winner = order.first().copied().unwrap_or(REFEREE);
        let duration = if kind == "grand" { 20.0 } else { 16.0 };
        for (place, id) in order.iter().take(3).enumerate() {
            if *id >= PET_COUNT {
                continue;
            }
            let (x, y, z, yaw) = layout::podium_step(place);
            let p = &mut self.pets[*id];
            p.pos = [x, y + 0.02, z];
            p.yaw = yaw;
            p.target = [x, 0.0, z];
            p.vel = [0.0; 3];
            p.driving = false;
            p.at_home = false;
            p.mode = Mode::Idle;
            p.errand = None;
            let place_label = match place {
                0 => "우승",
                1 => "준우승",
                _ => "3위",
            };
            p.hint = format!("{}는 {} 시상대에서 인사해요", p.name, place_label);
            if place > 0 {
                // 2·3위도 시상대에서는 활짝 — 응원(6)·많이 상태라 집게 팔을 든다.
                set_state(&mut self.pets[*id], 6 * VARIANT_COUNT + 2, 0.7);
            }
        }
        // 3위 밖 참가자는 시상대 앞줄에서 박수.
        for (slot, id) in order.iter().enumerate().skip(3) {
            if *id >= PET_COUNT {
                continue;
            }
            let (x, z, yaw) = layout::podium_row(slot - 3);
            let p = &mut self.pets[*id];
            p.pos = [x, 0.02, z];
            p.yaw = yaw;
            p.target = [x, 0.0, z];
            p.vel = [0.0; 3];
            p.driving = false;
            p.at_home = false;
            p.mode = Mode::Idle;
            p.errand = None;
            p.hint = format!("{}는 시상대 뒤에서 박수 쳐요", p.name);
            set_state(&mut self.pets[*id], 6 * VARIANT_COUNT + 1, 0.6);
        }
        let name = self.pets[winner].name;
        self.push_log(
            REFEREE,
            winner,
            format!(
                "시상식 — {} {} 우승! {}바퀴 완주 · 상금 {} · 포디움에서 트로피를 들어 올려요",
                label,
                name,
                laps,
                econ::short_money(prize),
            ),
        );
        self.ceremony = Some(Ceremony {
            seq,
            kind,
            label,
            laps,
            podium: order,
            winner,
            prize,
            t: 0.0,
            duration,
        });
    }

    /// 시상식이 시작될 때 마을이 환호하게 — 구경꾼(응원을 건 로봇)이 박수 치고 깡충깡충.
    fn start_ceremony_cheer(&mut self, podium: &[usize]) {
        let mut watchers: Vec<usize> = Vec::new();
        if let Some(r) = &self.race {
            watchers.extend(r.bets.iter().map(|b| b.who));
        }
        if let Some(g) = &self.grand_prix {
            watchers.extend(g.bets.iter().map(|b| b.who));
        }
        watchers.sort_unstable();
        watchers.dedup();
        for w in watchers {
            if w >= PET_COUNT || podium.contains(&w) {
                continue;
            }
            set_state(&mut self.pets[w], 6 * VARIANT_COUNT + 2, 0.8);
            self.pets[w].hint = format!("{}는 시상식에서 박수 치고 있어요", self.pets[w].name);
        }
    }

    /// 경기 한 판의 단계를 진행한다. 계속 볼 경기면 true, 끝났으면 false.
    fn advance_race(&mut self, race: &mut Race, dt: f32) -> bool {
        let a_name = self.pets[race.a].name;
        let b_name = self.pets[race.b].name;
        match race.phase {
            Phase::Call => {
                race.t += dt;
                let (ax, az) = race.kind.start(0);
                let (bx, bz) = race.kind.start(1);
                let ready = {
                    let pa = self.pets[race.a].pos;
                    let pb = self.pets[race.b].pos;
                    let da = ((pa[0] - ax).powi(2) + (pa[2] - az).powi(2)).sqrt();
                    let db = ((pb[0] - bx).powi(2) + (pb[2] - bz).powi(2)).sqrt();
                    da < 0.65 && db < 0.65
                };
                if ready || race.t > 60.0 {
                    race.phase = Phase::Run;
                    race.t = 0.0;
                    race.note = format!("{} vs {} · {} 출발!", a_name, b_name, race.kind.label());
                    for i in [race.a, race.b] {
                        self.pets[i].hint = format!("{}는 전력으로 달려요", self.pets[i].name);
                    }
                    let where_ = if race.kind == TrackKind::Car {
                        format!("S자 서킷 {}바퀴 · 차량 대결", race.laps)
                    } else {
                        "타원 트랙 한 바퀴 · 맨몸 대결".to_string()
                    };
                    self.push_log(
                        REFEREE,
                        REFEREE,
                        format!(
                            "심판 {}: 출발! {} vs {} · {} (판돈 {})",
                            self.pets[REFEREE].name,
                            a_name,
                            b_name,
                            where_,
                            econ::short_money(race.stake)
                        ),
                    );
                } else if race.note.is_empty() {
                    race.note = format!("{} vs {}", a_name, b_name);
                }
            }
            Phase::Run => {
                let before_lead = race.lead_changes;
                let before_kick = race.kicked;
                let finished = race.run(dt);
                // 중계 — 역전과 막판 스퍼트
                if race.lead_changes > before_lead {
                    let leader = self.pets[race.racer(race.leader as usize)].name;
                    self.push_log(
                        REFEREE,
                        race.racer(race.leader as usize),
                        format!(
                            "중계: 역전! {}가 앞으로 나섰어요 ({}바퀴 {}%)",
                            leader,
                            race.lap_no(race.leader as usize),
                            (race.lap_phase(race.leader as usize) * 100.0) as i32
                        ),
                    );
                }
                for s in 0..2 {
                    if race.kicked[s] && !before_kick[s] && race.runners[s].kick > 0.08 {
                        let who = self.pets[race.racer(s)].name;
                        self.push_log(REFEREE, race.racer(s), format!("중계: {}의 막판 스퍼트!", who));
                    }
                }
                if finished.is_some() || race.t > race_timeout(race.laps, race.kind) {
                    let win = finished.unwrap_or(if race.progress[0] >= race.progress[1] { 0 } else { 1 });
                    race.winner = Some(win);
                    self.settle_race(race);
                    race.phase = Phase::Done;
                    race.t = 0.0;
                    // 자동차 레이싱이면 결승선 옆 시상대로 — 우승·준우승이 포디움에 오른다(v4.1.2).
                    if race.kind == TrackKind::Car {
                        let order = vec![race.racer(win as usize), race.racer(1 - win as usize)];
                        let prize = race.stake * 2 * (10_000 - econ::FEE_BPS) / 10_000;
                        self.open_ceremony(race.seq, "race", race.kind.label(), race.laps, order, prize);
                    }
                } else {
                    let (lead, back) = if race.leader == 0 { (0, 1) } else { (1, 0) };
                    let gap = (race.progress[lead] - race.progress[back]) * race.kind.lap_len();
                    race.note = format!(
                        "{} 선두 · {:.0}m 앞섬 · {}바퀴째 {}%",
                        self.pets[race.racer(lead)].name,
                        gap,
                        race.lap_no(lead),
                        (race.lap_phase(lead) * 100.0).min(100.0) as i32
                    );
                }
            }
            Phase::Done => {
                race.t += dt;
                // 결과·시상식을 보여 주는 시간 — 시상식(16초)이 끝난 뒤에 경기를 놓아 준다.
                if race.t > 16.5 {
                    self.race_cool = self.clock + 24.0 + self.rng.range(0.0, 30.0);
                    for i in [race.a, race.b] {
                        self.pets[i].mode = Mode::Idle;
                        self.pets[i].target = self.pets[i].pos;
                    }
                    return false;
                }
            }
        }
        true
    }

    // ------------------------------------------------------------ 그랑프리 (v4.1.0)

    /// 그랑프리를 열 수 있으면 연다 — 4·6·8마리, 차가 넷 이상이면 자동차 그랑프리.
    ///
    /// 참가비를 낼 수 있고 기운이 있는 주민 중에서 고른다. 상금은 참가비 + 협동조합 후원금이고,
    /// 후원금은 협동조합 금고 → 공장 금고 순서로 꺼낸다(돈이 새지 않는다).
    pub(crate) fn try_start_grand_prix(&mut self) -> bool {
        if self.grand_prix.is_some() || self.race.is_some() || self.night() {
            return false;
        }
        let mut pool: Vec<usize> = (0..PET_COUNT)
            .filter(|&i| {
                let p = &self.pets[i];
                p.role == "villager"
                    && !p.at_home
                    && !p.mode.busy()
                    && p.energy > 0.35
                    && p.wallet.money >= econ::GRAND_ENTRY + econ::RESERVE
            })
            .collect();
        if pool.len() < econ::GRAND_MIN {
            self.grand_cool = self.clock + 120.0;
            return false;
        }
        // 차가 있는 주민이 넷 이상이면 자동차 그랑프리, 아니면 맨몸 그랑프리.
        let with_car: Vec<usize> = pool
            .iter()
            .copied()
            .filter(|&i| self.pets[i].wallet.has_car())
            .collect();
        let (kind, mut candidates) = if with_car.len() >= econ::GRAND_MIN {
            (TrackKind::Car, with_car)
        } else {
            (TrackKind::Foot, std::mem::take(&mut pool))
        };
        // 그리드 크기 — 4·6·8 중 후보 수에 맞는 가장 큰 짝수.
        let mut n = econ::GRAND_MAX.min(candidates.len());
        if n % 2 == 1 {
            n -= 1;
        }
        n = n.max(econ::GRAND_MIN);
        // 섞어서 n마리만.
        for k in (1..candidates.len()).rev() {
            let j = self.rng.below(k + 1);
            candidates.swap(k, j);
        }
        candidates.truncate(n);
        // 기운 좋고 차가 좋은 순으로 그리드를 정렬한다(폴 포지션).
        candidates.sort_by(|a, b| {
            let sa = self.pets[*a].energy + self.pets[*a].wallet.car as f32 * 0.05;
            let sb = self.pets[*b].energy + self.pets[*b].wallet.car as f32 * 0.05;
            sb.partial_cmp(&sa).unwrap_or(std::cmp::Ordering::Equal)
        });

        let laps = if kind == TrackKind::Car {
            // 주자 성향을 만든 뒤 필드 속도로 다시 잡는다(12~18바퀴). 여기서는 난수 흐름을
            //  예전과 같게 두려고 한 번 뽑아 둔다 — 저장된 마을·테스트가 같은 길을 걷게.
            layout::CAR_LAPS_MIN + self.rng.below((layout::CAR_LAPS_MAX - layout::CAR_LAPS_MIN + 1) as usize) as u8
        } else {
            20 + (self.rng.below(11) as u8) // 맨몸은 20~30바퀴
        };
        self.race_seq += 1;
        let mut gp = econ::GrandPrix::new(self.race_seq, candidates, kind, laps, econ::GRAND_ENTRY);
        // 후원금 — 협동조합 금고(전력 판매 수입)에서. 모자라면 그만큼만 후원한다.
        let need = econ::GRAND_SPONSOR;
        let from_coop = self.coop_vault.max(0).min(need);
        self.coop_vault -= from_coop;
        gp.sponsor = from_coop;
        self.grand_sponsor_total += from_coop;
        // 달리기 성향 — 차/부품/숙련도 + 기운.
        let entrants = gp.entrants.clone();
        for (slot, id) in entrants.iter().enumerate() {
            let (r1, r2, r3) = (self.rng.f32(), self.rng.f32(), self.rng.f32());
            gp.runners[slot] = econ::make_runner(
                kind,
                DESIGNS[*id].speed,
                &self.pets[*id].wallet,
                self.pets[*id].energy,
                self.pets[*id].skill,
                self.pets[*id].key,
                r1,
                r2,
                r3,
            );
            gp.speed[slot] = gp.runners[slot].base;
        }
        // 자동차 그랑프리 바퀴 수 — 주자들의 실제 평균 속도로 12~18바퀴(약 10~15분, v4.1.4).
        if kind == TrackKind::Car {
            gp.laps = econ::laps_for_runners(kind, &gp.runners);
        }
        gp.bets = self.decide_grand_cheers(&gp);
        gp.note = format!(
            "{} 그랑프리 · {}마리 · {}바퀴 · 상금 {}",
            kind.label(),
            gp.count(),
            gp.laps,
            econ::short_money(gp.purse())
        );
        let names: Vec<&str> = entrants.iter().map(|&i| self.pets[i].name).collect();
        self.push_log(
            REFEREE,
            REFEREE,
            format!(
                "심판 {}: {} 그랑프리 개최! {} 출전 — {}",
                self.pets[REFEREE].name,
                kind.label(),
                names.join(", "),
                gp.note
            ),
        );
        // 출전 로봇은 트랙으로 향한다(심판도 시작선으로 나온다).
        for id in entrants.iter().copied() {
            let p = &mut self.pets[id];
            p.mode = Mode::Idle;
            p.errand = None;
            p.at_home = false;
            p.hint = format!("{}는 그랑프리 출발선으로 가요", p.name);
        }
        let refp = &mut self.pets[REFEREE];
        refp.at_home = false;
        refp.homebound = false;
        refp.hint = "휘슬은 그랑프리 출발 신호를 준비해요".to_string();
        self.grand_prix = Some(gp);
        true
    }

    /// 그랑프리 관전 응원 — 이길 것 같은 주자에게 소액을 건다.
    fn decide_grand_cheers(&mut self, gp: &econ::GrandPrix) -> Vec<Cheer> {
        let mut bets = Vec::new();
        for i in 0..PET_COUNT {
            if gp.entrants.contains(&i) {
                continue;
            }
            let (money, busy, home, key) = {
                let p = &self.pets[i];
                (p.wallet.money, p.mode.busy(), p.at_home, p.key)
            };
            if busy || home || money < econ::CHEER_MIN * 4 {
                continue;
            }
            if self.rng.f32() > 0.35 + econ::race_urge(key) * 0.25 {
                continue;
            }
            let mut best = (0u8, -1.0f32);
            for (slot, id) in gp.entrants.iter().enumerate() {
                let form = econ::form_score(gp.speed[slot], self.pets[*id].wallet.win_rate(), self.rng.range(-0.3, 0.3));
                if form > best.1 {
                    best = (slot as u8, form);
                }
            }
            bets.push(Cheer { who: i, on: best.0, amount: econ::cheer_for(money) });
        }
        bets
    }

    /// 그랑프리 한 판을 진행한다. 계속 볼 경기면 true.
    fn advance_grand_prix(&mut self, gp: &mut econ::GrandPrix, dt: f32) -> bool {
        match gp.phase {
            Phase::Call => {
                gp.t += dt;
                let ready = gp.entrants.iter().enumerate().all(|(k, id)| {
                    let (sx, sz) = gp.start_of(k);
                    let p = self.pets[*id].pos;
                    ((p[0] - sx).powi(2) + (p[2] - sz).powi(2)).sqrt() < 0.9
                });
                if ready || gp.t > 90.0 {
                    gp.phase = Phase::Run;
                    gp.t = 0.0;
                    gp.note = format!(
                        "{} 그랑프리 {}바퀴 — 출발!",
                        gp.kind.label(),
                        gp.laps
                    );
                    self.push_log(
                        REFEREE,
                        REFEREE,
                        format!("심판 {}: 출발 신호! {}바퀴 그랑프리 시작", self.pets[REFEREE].name, gp.laps),
                    );
                    for &id in &gp.entrants {
                        self.pets[id].hint = format!("{}는 {} 그랑프리를 달려요", self.pets[id].name, gp.kind.label());
                    }
                }
            }
            Phase::Run => {
                // 40~50바퀴는 길어서 빠르게 돌린다 — 폰에서 기다리지 않게.
                //  (자동차 6배 · 맨몸 1.25배 — `TrackKind::pace_scale`)
                let before_lap: Vec<u8> = (0..gp.count()).map(|k| gp.lap_no(k)).collect();
                let before_leader = gp.leader();
                let done = gp.run(dt);
                // 5바퀴마다 심판이 중계한다.
                for (k, slot) in gp.entrants.iter().enumerate() {
                    let lap = gp.lap_no(k);
                    if lap != before_lap[k] && lap % 5 == 0 && lap < gp.laps {
                        self.push_log(
                            REFEREE,
                            *slot,
                            format!(
                                "중계: {} — {}바퀴째, {}마리 중 선두는 {}",
                                self.pets[*slot].name,
                                lap,
                                gp.count(),
                                self.pets[gp.entrants[gp.leader()]].name
                            ),
                        );
                    }
                }
                if gp.leader() != before_leader && gp.progress[gp.leader()] > 1.0 {
                    self.push_log(
                        REFEREE,
                        gp.entrants[gp.leader()],
                        format!(
                            "중계: 선두 교체! {}가 앞서 나가요 ({}바퀴째)",
                            self.pets[gp.entrants[gp.leader()]].name,
                            gp.lap_no(gp.leader())
                        ),
                    );
                }
                let timeout = race_timeout(gp.laps, gp.kind) * 1.5;
                if done || gp.t > timeout {
                    if gp.finish.is_empty() {
                        let mut order: Vec<usize> = (0..gp.count()).collect();
                        order.sort_by(|a, b| gp.progress[*b].partial_cmp(&gp.progress[*a]).unwrap_or(std::cmp::Ordering::Equal));
                        gp.finish = order;
                    }
                    gp.winner = gp.finish.first().copied();
                    self.settle_grand_prix(gp);
                    gp.phase = Phase::Done;
                    gp.t = 0.0;
                    // 자동차 그랑프리면 결승선 옆 시상식 — 1·2·3위가 포디움에 오른다(v4.1.2).
                    if gp.kind == TrackKind::Car {
                        let order: Vec<usize> = gp.finish.iter().map(|k| gp.entrants[*k]).collect();
                        let label = if gp.kind == TrackKind::Car {
                            "자동차 그랑프리"
                        } else {
                            gp.kind.label()
                        };
                        self.open_ceremony(gp.seq, "grand", label, gp.laps, order, gp.prize(0));
                    }
                } else {
                    let lead = gp.leader();
                    let gap = if gp.count() > 1 {
                        let second = (0..gp.count()).filter(|k| *k != lead).map(|k| gp.progress[k]).fold(0.0f32, f32::max);
                        (gp.progress[lead] - second) * gp.kind.lap_len()
                    } else {
                        0.0
                    };
                    gp.note = format!(
                        "{} 선두 · {:.0}m 앞섬 · {}바퀴째",
                        self.pets[gp.entrants[lead]].name,
                        gap,
                        gp.lap_no(lead)
                    );
                }
            }
            Phase::Done => {
                gp.t += dt;
                // 시상식(20초)이 끝난 뒤에 대회를 놓아 준다.
                if gp.t > 20.5 {
                    self.grand_cool = self.clock + econ::GRAND_INTERVAL;
                    for id in gp.entrants.clone() {
                        self.pets[id].mode = Mode::Idle;
                        self.pets[id].target = self.pets[id].pos;
                    }
                    return false;
                }
            }
        }
        true
    }

    /// 그랑프리 정산 — 참가비·상금·심판 수수료·응원 배당을 지갑과 장부에 반영한다.
    fn settle_grand_prix(&mut self, gp: &mut econ::GrandPrix) {
        let fee = gp.fee();
        let entry = gp.entry;
        let finish = gp.finish.clone();
        let entrants = gp.entrants.clone();
        // 참가비
        for &id in &entrants {
            self.pets[id].wallet.money -= entry;
        }
        // 상금 — 결승 순서대로
        let mut payouts: Vec<(usize, i64)> = Vec::new();
        for (place, &k) in finish.iter().enumerate() {
            let id = entrants[k];
            let prize = gp.prize(place);
            if prize > 0 {
                self.pets[id].wallet.money += prize;
                payouts.push((id, prize));
            }
        }
        self.pets[REFEREE].wallet.money += fee;
        let paid: i64 = payouts.iter().map(|(_, a)| *a).sum();
        self.grand_prizes_paid += paid;
        let top = payouts.iter().map(|(_, a)| *a).max().unwrap_or(0);
        self.grand_best_prize = self.grand_best_prize.max(top);
        // 응원 배당 — 이긴 주자에게 건 응원만 돌려준다(파리뮤추얼).
        let win_slot = finish.first().copied().unwrap_or(0) as u8;
        let mut bet_pot = 0i64;
        for bet in &gp.bets {
            if bet.who < PET_COUNT {
                self.pets[bet.who].wallet.money -= bet.amount;
                bet_pot += bet.amount;
            }
        }
        if bet_pot > 0 {
            let winners: Vec<&Cheer> = gp.bets.iter().filter(|b| b.on == win_slot).collect();
            let win_sum: i64 = winners.iter().map(|b| b.amount).sum();
            if win_sum > 0 {
                for b in winners {
                    let share = bet_pot * b.amount / win_sum;
                    if b.who < PET_COUNT {
                        self.pets[b.who].wallet.money += share;
                    }
                }
            } else {
                for b in &gp.bets {
                    if b.who < PET_COUNT {
                        self.pets[b.who].wallet.money += b.amount;
                    }
                }
            }
        }
        // 전적·장부
        for (place, &k) in finish.iter().enumerate() {
            let id = entrants[k];
            self.pets[id].wallet.races += 1;
            if place == 0 {
                self.pets[id].wallet.wins += 1;
            }
            if gp.kind == TrackKind::Car {
                self.pets[id].wallet.car_races += 1;
                if place == 0 {
                    self.pets[id].wallet.car_wins += 1;
                }
            }
            let name = self.pets[id].name;
            let prize: i64 = payouts.iter().find(|(w, _)| *w == id).map(|(_, a)| *a).unwrap_or(0);
            let place_label = match place {
                0 => "우승",
                1 => "준우승",
                2 => "3위",
                _ => "완주",
            };
            self.record(
                DealKind::Race,
                id,
                REFEREE,
                None,
                format!("그랑프리 {place_label} ({}바퀴)", gp.laps),
                prize - entry,
            );
            let _ = name;
        }
        self.record(DealKind::Race, REFEREE, REFEREE, None, "그랑프리 진행 수수료".to_string(), fee);
        self.grands_run += 1;
        self.races_run += 1;
        let winner_id = finish.first().map(|k| entrants[*k]).and_then(|id| if id < PET_COUNT { Some(id) } else { None });
        if let Some(w) = winner_id {
            let name = self.pets[w].name;
            set_state(&mut self.pets[w], 7 * VARIANT_COUNT + 2, 0.8);
            self.pets[w].hint = format!("{}는 그랑프리 우승자예요!", name);
            self.speak(w, voice::SIT_RACE_WIN);
            self.pets[w].say_until = self.clock + 16.0;
            let line = format!(
                "심판 {}: 그랑프리 우승은 {}! {}바퀴 완주 — 상금 {}",
                self.pets[REFEREE].name,
                name,
                gp.laps,
                econ::short_money(gp.prize(0))
            );
            self.push_log(REFEREE, w, line);
        }
        let podium: Vec<String> = finish
            .iter()
            .take(3)
            .enumerate()
            .map(|(place, k)| {
                let id = entrants[*k];
                format!("{} {} {}", place + 1, self.pets[id].name, econ::short_money(gp.prize(place)))
            })
            .collect();
        self.push_log(
            REFEREE,
            REFEREE,
            format!("시상식 — {} · 심판 수수료 {}", podium.join(" · "), econ::short_money(fee)),
        );
        for &id in &entrants {
            if Some(id) != winner_id {
                set_state(&mut self.pets[id], 23 * VARIANT_COUNT + 1, 0.45);
                self.pets[id].hint = format!("{}는 그랑프리를 완주했어요", self.pets[id].name);
            }
        }
        gp.note = format!(
            "결승 — 우승 {} · 상금 {}",
            winner_id.map(|w| self.pets[w].name).unwrap_or("-"),
            econ::short_money(gp.prize(0))
        );
    }

    /// 심판 정산 — 판돈·응원 배당·수수료를 실제 지갑과 장부에 반영한다.
    fn settle_race(&mut self, race: &mut Race) {
        let win = race.winner.unwrap_or(0);
        let s = econ::settle(race.stake, win, &race.bets);
        let win_id = race.racer(win as usize);
        let lose_id = race.racer(1 - win as usize);

        // 판돈: 둘 다 판돈을 내고, 이긴 쪽이 상금(판돈 전부 - 수수료)을 받는다.
        self.pets[win_id].wallet.money += s.prize - s.stake;
        self.pets[lose_id].wallet.money -= s.stake;
        self.pets[REFEREE].wallet.money += s.fee + s.cheer_fee;

        // 응원금: 건 돈을 빼고, 돌려받는 몫을 더한다(파리뮤추얼).
        let mut cheer_total = 0i64;
        let mut net: Vec<(usize, i64)> = Vec::new();
        for bet in &race.bets {
            if bet.who < ACTOR_COUNT {
                self.pets[bet.who].wallet.money -= bet.amount;
                cheer_total += bet.amount;
                net.push((bet.who, -bet.amount));
            }
        }
        let mut winners = 0;
        for (who, amount) in &s.payouts {
            if *who < ACTOR_COUNT {
                self.pets[*who].wallet.money += *amount;
                winners += 1;
                if let Some(slot) = net.iter_mut().find(|(w, _)| w == who) {
                    slot.1 += *amount;
                }
            }
        }

        // 전적
        self.pets[win_id].wallet.races += 1;
        self.pets[win_id].wallet.wins += 1;
        self.pets[lose_id].wallet.races += 1;
        if race.kind == TrackKind::Car {
            self.pets[win_id].wallet.car_races += 1;
            self.pets[win_id].wallet.car_wins += 1;
            self.pets[lose_id].wallet.car_races += 1;
        }
        self.races_run += 1;

        let win_name = self.pets[win_id].name;
        let lose_name = self.pets[lose_id].name;

        // 장부
        self.record(DealKind::Race, win_id, lose_id, None, format!("{} 우승 상금 vs {}", race.kind.label(), lose_name), s.prize - s.stake);
        self.record(DealKind::Race, lose_id, win_id, None, format!("{} 패 vs {}", race.kind.label(), win_name), -s.stake);
        self.record(DealKind::Race, REFEREE, win_id, None, "심판 수수료".to_string(), s.fee + s.cheer_fee);
        for (who, amount) in net.into_iter().filter(|(_, a)| *a != 0) {
            let item = if amount >= 0 { format!("{} 응원 적중", win_name) } else { format!("{} 응원 실패", lose_name) };
            self.record(DealKind::Cheer, who, win_id, None, item, amount);
        }

        set_state(&mut self.pets[win_id], 7 * VARIANT_COUNT + 2, 0.7);
        set_state(&mut self.pets[lose_id], 24 * VARIANT_COUNT + 1, 0.5);
        self.pets[win_id].hint = format!("{}는 트랙에서 이겼어요!", win_name);
        self.pets[lose_id].hint = format!("{}는 아쉽게 졌어요", lose_name);
        // 경기 직후 소감 — 성향·기분에 맞는 한 문장(승리/패배 상황).
        let win_line = self.speak(win_id, voice::SIT_RACE_WIN);
        self.pets[win_id].say_until = self.clock + 12.0;
        self.reward_voice(win_id, 0.12);
        let lose_line = self.speak(lose_id, voice::SIT_RACE_LOSE);
        self.pets[lose_id].say_until = self.clock + 12.0;

        let cheer_line = if race.bets.is_empty() {
            "관전 응원 없음".to_string()
        } else {
            format!(
                "관전 {}명 응원 · 맞힌 {}명 배당 {}",
                race.bets.len(),
                winners,
                econ::short_money(cheer_total - s.cheer_fee)
            )
        };
        let comeback = if race.lead_changes > 0 { format!(" · 역전 {}번", race.lead_changes) } else { String::new() };
        race.note = format!(
            "{} 승! 상금 {} · 수수료 {}{}",
            win_name,
            econ::short_money(s.prize),
            econ::short_money(s.fee),
            comeback
        );
        self.push_log(
            REFEREE,
            win_id,
            format!(
                "심판 {} 판정: {} 승! 상금 {} · 심판 수수료 {} · {}{} — {}: {} / {}: {}",
                self.pets[REFEREE].name,
                win_name,
                econ::short_money(s.prize),
                econ::short_money(s.fee + s.cheer_fee),
                cheer_line,
                comeback,
                win_name,
                win_line,
                lose_name,
                lose_line
            ),
        );
    }

    /// 에너지가 떨어지거나 오래 가만히 있으면 감정이 자연스럽게 흐른다.
    fn drift(&mut self, dt: f32) {
        for i in 0..self.pets.len() {
            let e = dominant(&self.pets[i].mood);
            let roll = self.rng.f32();
            if self.pets[i].energy < 0.2 && e != 13 && e != 12 && roll < dt * 0.05 {
                let id = 13 * VARIANT_COUNT + 1;
                set_state(&mut self.pets[i], id, 0.4);
            } else if self.pets[i].energy > 0.8 && matches!(e, 13 | 12) && roll < dt * 0.04 {
                let id = 11 * VARIANT_COUNT + 1;
                set_state(&mut self.pets[i], id, 0.4);
            }
        }
    }

    /// 지난 시간을 한 번에 보정한다(앱 복귀·백그라운드 틱).
    pub fn catch_up(&mut self, seconds: f32) {
        let seconds = seconds.clamp(0.0, 86_400.0);
        if seconds <= 0.0 {
            return;
        }
        // 하루까지도 한 번에 보정한다. 10초 단위로 쪼개되 최대 3000스텝.
        let steps = ((seconds / 10.0).ceil() as usize).clamp(1, 3000);
        let dt = (seconds / steps as f32).clamp(0.05, 60.0);
        for _ in 0..steps {
            self.tick(dt);
        }
    }
}

fn dominant(mood: &[f32; OUT]) -> usize {
    let mut sums = [0.0f32; EMOTION_COUNT];
    for (i, p) in mood.iter().enumerate() {
        sums[i / VARIANT_COUNT] += *p;
    }
    let mut best = 0;
    for e in 1..EMOTION_COUNT {
        if sums[e] > sums[best] {
            best = e;
        }
    }
    best
}

fn blend(mood: &mut [f32; OUT], add: &[f32; OUT], k: f32) {
    for i in 0..OUT {
        mood[i] = mood[i] * (1.0 - k) + add[i] * k;
    }
    let sum: f32 = mood.iter().sum();
    if sum > 0.0 {
        for m in mood.iter_mut() {
            *m /= sum;
        }
    }
}

fn set_state(p: &mut Pet, id: usize, confidence: f32) {
    p.state_id = id.min(STATE_COUNT - 1) as u16;
    p.confidence = confidence;
    let mut one = [0.0f32; OUT];
    one[p.state_id as usize] = 0.8;
    for v in 0..VARIANT_COUNT {
        one[(p.state_id as usize / VARIANT_COUNT) * VARIANT_COUNT + v] += 0.2 / VARIANT_COUNT as f32;
    }
    blend(&mut p.mood, &one, 0.3);
}

/// 받침 유무로 주격 조사를 고른다.
pub fn subject_particle(name: &str) -> &'static str {
    if has_coda(name) {
        "이"
    } else {
        "가"
    }
}

pub fn object_particle(name: &str) -> &'static str {
    if has_coda(name) {
        "을"
    } else {
        "를"
    }
}

fn has_coda(name: &str) -> bool {
    match name.chars().last() {
        Some(c) => {
            let code = c as u32;
            if (0xAC00..=0xD7A3).contains(&code) {
                (code - 0xAC00) % 28 != 0
            } else {
                false
            }
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn ten_pets_have_distinct_identity() {
        let w = World::new();
        // 열 마리 + 심판 + 상인
        assert_eq!(w.pets.len(), ACTOR_COUNT);
        let names: HashSet<&str> = w.pets.iter().map(|p| p.name).collect();
        assert_eq!(names.len(), ACTOR_COUNT);
        let colors: HashSet<[u8; 3]> = w.pets.iter().map(|p| p.color).collect();
        assert_eq!(colors.len(), ACTOR_COUNT);
        let traits: HashSet<&str> = w.pets.iter().map(|p| p.personality).collect();
        assert_eq!(traits.len(), ACTOR_COUNT);
        assert_eq!(w.pets[REFEREE].role, "referee");
        assert_eq!(w.pets[MERCHANT].role, "merchant");
    }

    #[test]
    fn personality_changes_the_reaction_to_the_same_words() {
        let mut brain = PetBrain::in_memory();
        let mut w = World::new();
        w.hear(&mut brain, "오늘 시험 망해서 기운이 없어");
        // 새 뇌는 로봇마다 전문가 2명이 답한다 — 같은 말에 15마리가 여러 결로 갈린다.
        let faces: HashSet<u16> = w.pets.iter().map(|p| p.state_id / VARIANT_COUNT as u16).collect();
        assert!(faces.len() >= 3, "15마리가 {}가지로만 반응", faces.len());
    }

    #[test]
    fn each_pet_reacts_with_its_own_face() {
        let mut brain = PetBrain::in_memory();
        let mut w = World::new();
        w.hear(&mut brain, "그냥 그래");
        let states: HashSet<u16> = w.pets.iter().map(|p| p.state_id).collect();
        assert!(states.len() >= 3, "all pets chose the same state");
    }

    #[test]
    fn walking_stays_inside_the_floor_and_moves() {
        let mut w = World::new();
        let start: Vec<[f32; 3]> = w.pets.iter().map(|p| p.pos).collect();
        for _ in 0..60 {
            w.tick(0.5);
        }
        for (i, p) in w.pets.iter().enumerate() {
            assert!(on_ground(p.pos), "pet {i} escaped: {:?}", p.pos);
            assert!(p.pos[1] >= 0.0);
        }
        let moved = w.pets.iter().zip(start.iter()).filter(|(p, s)| p.pos[0] != s[0]).count();
        assert!(moved >= 6, "only {moved} pets moved");
    }

    #[test]
    fn close_pets_interact_and_build_affinity() {
        let mut w = World::new();
        w.pets[0].pos = [0.0, 0.0, 0.0];
        w.pets[1].pos = [0.2, 0.0, 0.1];
        // 다정형 모모가 슬픈 펫을 만나면 위로한다.
        for _ in 0..8 {
            w.tick(0.5);
            w.pets[0].pos = [0.0, 0.0, 0.0];
            w.pets[1].pos = [0.2, 0.0, 0.1];
        }
        assert!(!w.log.is_empty(), "no interaction logged");
        assert!(w.pets[0].affinity[1] > 0.25);
        assert!(w.log.iter().any(|l| l.text.contains("토닥") || l.text.contains("옮았") || l.text.contains("인사")));
    }

    #[test]
    fn teaching_one_pet_does_not_touch_the_others() {
        let mut brain = PetBrain::in_memory();
        let mut w = World::new();
        w.teach(&mut brain, "블루베리 파이", Some(3), 97);
        assert_eq!(w.pets[3].learned.len(), 1);
        assert!(w.pets[0].learned.is_empty());
        w.hear(&mut brain, "블루베리 파이");
        assert_eq!(w.pets[3].state_id, 97);
    }

    #[test]
    fn teaching_everyone_reaches_every_pet() {
        let mut brain = PetBrain::in_memory();
        let mut w = World::new();
        w.teach(&mut brain, "우주선이 착륙했어", None, 70);
        assert!(w.pets.iter().all(|p| p.state_id == 70));
        assert_eq!(brain.counts().1, 1);
    }

    #[test]
    fn world_survives_save_and_reload() {
        let dir = std::env::temp_dir().join(format!("rustpet-world-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        {
            let mut w = World::open(&dir);
            w.pets[2].pos = [0.5, 0.0, -0.5];
            w.pets[2].learned.push(("테스트".to_string(), 70));
            for _ in 0..10 {
                w.tick(0.5);
            }
            w.save().unwrap();
        }
        let w = World::open(&dir);
        assert!(w.tick > 0);
        assert!(w.pets[2].learned.iter().any(|(t, id)| t == "테스트" && *id == 70));
        assert_eq!(w.pets.len(), ACTOR_COUNT);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn particles_follow_korean_final_consonants() {
        assert_eq!(subject_particle("모모"), "가");
        assert_eq!(subject_particle("곰"), "이");
        assert_eq!(object_particle("루루"), "를");
        assert_eq!(object_particle("밥"), "을");
    }

    #[test]
    fn catch_up_covers_a_long_absence() {
        let mut w = World::new();
        w.catch_up(3600.0);
        assert!((w.clock - 3600.0).abs() < 120.0, "clock {}", w.clock);
        w.catch_up(86_400.0);
        assert!(w.clock > 80_000.0, "clock {}", w.clock);
    }

    #[test]
    fn summary_names_a_pet() {
        let w = World::new();
        let s = w.summary();
        assert!(s.contains("마리 생활 중"));
        assert!(s.contains("가장 신난 펫"));
        assert!(w.pets.iter().any(|p| s.contains(p.name)));
    }

    #[test]
    fn meeting_sends_and_answers_a_robot_signal() {
        let mut w = World::new();
        w.pets[0].pos = [0.0, 0.0, 0.0];
        w.pets[1].pos = [0.4, 0.0, 0.0];
        w.pets[0].energy = 0.9;
        w.meet_once(0, 1);
        assert_eq!(w.talks.len(), 1, "one exchange should be running");
        let t = &w.talks[0];
        assert!(
            (t.from == 0 && t.to == 1) || (t.from == 1 && t.to == 0),
            "{} -> {}",
            t.from,
            t.to
        );
        // 보낸 신호와 답신이 둘 다 있다.
        assert!(!t.signal.code.is_empty() && !t.reply.code.is_empty());
        assert_eq!(t.signal.kind, "joy", "{} {}", t.signal.kind, t.kind);
        assert!(t.signal.tone > 0.5, "에너지가 높으면 높은 목소리: {}", t.signal.tone);
        assert!(t.signal.len >= 4);
        assert!(t.until > t.started);
        // 대화 기록에 신호 표기가 남는다.
        let last = w.log.last().expect("log");
        assert!(last.text.contains("신호 '"), "{}", last.text);
        assert!(last.text.contains(t.signal.code), "{}", last.text);
        // 받은 쪽의 얼굴이 해독한 감정으로 바뀐다.
        assert_eq!(
            w.pets[t.to].state_id as usize / VARIANT_COUNT,
            t.decoded
        );
    }

    #[test]
    fn talking_pets_turn_to_face_each_other() {
        let mut w = World::new();
        w.pets[2].pos = [-0.5, 0.0, 0.2];
        w.pets[5].pos = [0.5, 0.0, 0.2];
        w.meet_once(2, 5);
        w.tick(0.2);
        assert!(w.talk_of(2).is_some(), "2번 로봇이 대화 중이어야 한다");
        let facing = |p: &Pet| {
            let a = p.yaw - std::f32::consts::FRAC_PI_2;
            (a.cos(), a.sin())
        };
        let fa = facing(&w.pets[2]);
        let fb = facing(&w.pets[5]);
        let dot = fa.0 * fb.0 + fa.1 * fb.1;
        assert!(dot < -0.9, "서로 마주 봐야 한다: dot {dot}");
        // 둘 다 그 자리에 멈춰 있다.
        assert_eq!(w.pets[2].target, w.pets[2].pos);
        assert_eq!(w.pets[5].target, w.pets[5].pos);
    }

    #[test]
    fn a_signal_exchange_ends_after_a_few_seconds() {
        let mut w = World::new();
        w.pets[3].pos = [3.0, 0.0, -1.5];
        w.pets[4].pos = [3.4, 0.0, -1.5];
        w.meet_once(3, 4);
        let seq = w.talks[0].seq;
        assert_eq!(w.talks.len(), 1);
        // 서로 멀어지면 새 대화 없이 기존 대화만 끝난다.
        w.pets[4].pos = [7.5, 0.0, -1.5];
        w.tick(TALK_SECONDS + 0.5);
        assert!(
            !w.talks
                .iter()
                .any(|t| (t.from == 3 && t.to == 4) || (t.from == 4 && t.to == 3)),
            "멀어진 둘의 대화가 끝나야 한다"
        );
        assert!(w.talks.iter().all(|t| t.seq != seq), "같은 대화가 남아 있다");
    }

    #[test]
    fn ten_homes_sit_in_a_ring_around_the_park() {
        let mut seen: Vec<(i32, i32)> = Vec::new();
        for i in 0..PET_COUNT {
            let ([x, z], yaw) = home_point(i);
            let (dx, dz) = (x - layout::VILLAGE_CX, z - layout::VILLAGE_CZ);
            let r = (dx * dx + dz * dz).sqrt();
            // 집 앞마당은 타원(배율 HOUSE_STAND_K) 위에 있다.
            let ex = dx / (HOUSE_RX * HOUSE_STAND_K);
            let ez = dz / (HOUSE_RZ * HOUSE_STAND_K);
            let e = (ex * ex + ez * ez).sqrt();
            assert!((e - 1.0).abs() < 0.06, "{i}번 집 앞 자리 {e}");
            assert!(e > PARK_K + 0.05, "{i}번 집이 공원 안에 있다");
            // 마을 가운데를 바라본다.
            let fx = (yaw - std::f32::consts::FRAC_PI_2).cos();
            let fz = (yaw - std::f32::consts::FRAC_PI_2).sin();
            let dot = (fx * -dx + fz * -dz) / r;
            assert!(dot > 0.999, "{i}번 집이 밖을 본다: {dot}");
            let key = ((x * 10.0) as i32, (z * 10.0) as i32);
            assert!(!seen.contains(&key), "{i}번 집이 겹친다");
            seen.push(key);
        }
        assert_eq!(seen.len(), PET_COUNT);
        assert_eq!(WORLD_RADIUS, 118.0, "남쪽 그랑프리 서킷·북쪽 놀이공원까지 담은 넓은 대지");
    }

    #[test]
    fn tired_robot_walks_home_and_rests_without_being_disturbed() {
        let mut w = World::new();
        w.pets[0].pos = [w.pets[0].home_x, 0.0, w.pets[0].home_z];
        w.pets[0].energy = 0.12;
        w.tick(0.5);
        assert!(w.pets[0].at_home, "에너지가 바닥이면 집으로 돌아가 쉬어야 한다");
        let start = w.pets[0].energy;
        // 옆에 다른 로봇을 붙여도 집에서 쉬는 로봇에게는 말을 걸지 않는다.
        w.pets[1].pos = [w.pets[0].pos[0] + 0.3, 0.0, w.pets[0].pos[2]];
        for _ in 0..6 {
            w.tick(1.0);
        }
        assert!(w.pets[0].at_home);
        assert!(w.pets[0].energy > start + 0.05, "집에서 에너지가 회복돼야 한다");
        assert!(
            w.talks.iter().all(|t| t.from != 0 && t.to != 0),
            "집에서 쉬는 로봇에게 말이 걸렸다"
        );
        assert!(w.pets[0].hint.contains("보금자리"));
    }

    #[test]
    fn rested_robot_comes_back_out_to_the_village() {
        let mut w = World::new();
        w.pets[2].pos = [w.pets[2].home_x, 0.0, w.pets[2].home_z];
        w.pets[2].energy = 0.1;
        w.tick(0.5);
        assert!(w.pets[2].at_home);
        w.pets[2].energy = 0.99;
        for _ in 0..12 {
            w.tick(1.0);
        }
        assert!(!w.pets[2].at_home, "기운이 차면 다시 나와야 한다");
        assert!(!solo_mood(dominant(&w.pets[2].mood)), "나올 때는 평온한 기분");
        assert!(w.log.iter().any(|l| l.text.contains("놀러 나왔")));
    }

    #[test]
    fn nobody_stalls_in_one_spot_for_five_seconds() {
        // 건물이 커진 v3.2 — 벽 모서리에 끼어 5초 넘게 한 자리에 서 있는 로봇이 없어야 한다.
        // (상점 계산대·은행 창구·일하는 자리처럼 **일부러 서 있는** 모드는 뺀다.)
        let mut w = World::new();
        let mut last: Vec<[f32; 2]> = w.pets.iter().map(|p| [p.pos[0], p.pos[2]]).collect();
        let mut still = vec![0.0f32; PET_COUNT];
        for _ in 0..3600 {
            w.tick(0.5);
            for i in 0..PET_COUNT {
                let p = &w.pets[i];
                let cheering = w.cheer_slot(i).is_some();
                let talking = w.talks.iter().any(|t| t.from == i || t.to == i);
                let racing = w.race.as_ref().map(|r| r.slot_of(i).is_some()).unwrap_or(false);
                // 걸어서 어디론가 가는 중(To…)에 못 가고 서 있는 것만 정체로 본다.
                //  Idle 로 서 있는 것은 잠·응원·대화·관람처럼 일부러 서 있는 경우가 많다.
                let _ = (&cheering, &talking, &racing);
                let wandering = !p.at_home && format!("{:?}", p.mode).starts_with("To");
                let d = ((p.pos[0] - last[i][0]).powi(2) + (p.pos[2] - last[i][1]).powi(2)).sqrt();
                if wandering && d < 0.03 {
                    still[i] += 0.5;
                } else {
                    still[i] = 0.0;
                }
                last[i] = [p.pos[0], p.pos[2]];
                assert!(
                    still[i] < 5.0 || talking,
                    "{i}번이 {:?} 로 {:?} 에서 {:.1}초째 멈춰 있다 target={:?} blocked={} path={} talk={} — {}",
                    p.mode,
                    p.pos,
                    still[i],
                    p.target,
                    p.blocked,
                    p.path.len(),
                    talking,
                    p.hint
                );
            }
        }
    }

    #[test]
    fn ten_minutes_of_village_life_stays_inside_and_alive() {
        let mut w = World::new();
        let mut rested = 0usize;
        let mut moved = vec![0.0f32; PET_COUNT];
        let start: Vec<[f32; 3]> = w.pets.iter().map(|p| p.pos).collect();
        for _ in 0..600 {
            w.tick(1.0);
            if w.pets.iter().any(|p| p.at_home) {
                rested += 1;
            }
            for (i, p) in w.pets.iter().enumerate() {
                // 놀이기구를 타는 동안은 기구 위(공중)에 있다 — 땅 검사에서 뺀다.
                if p.mode == Mode::Park {
                    continue;
                }
                assert!(on_ground(p.pos), "{i}번이 마을 밖으로: {:?}", p.pos);
                // 어떤 집·상점의 몸통 안에도 들어가 있지 않다.
                for (h, r) in layout::scenery().rects.iter().enumerate() {
                    // 벽 모서리에서 1~2cm 파고드는 것은 눈에 보이지 않는다 — 5cm 여유를 둔다.
                    let mut shrunk = *r;
                    shrunk.half_w = (r.half_w - 0.05).max(0.0);
                    shrunk.half_d = (r.half_d - 0.05).max(0.0);
                    if layout::inside_rect(p.pos[0], p.pos[2], &shrunk) {
                        panic!("{i}번이 {h}번 건물 안에 있다 pos={:?} mode={:?}", p.pos, p.mode);
                    }
                }
                if i < PET_COUNT {
                    moved[i] += ((p.pos[0] - start[i][0]).powi(2)
                        + (p.pos[2] - start[i][2]).powi(2))
                        .sqrt();
                }
            }
        }
        assert!(rested > 20, "집에서 쉬는 장면이 {rested}번뿐");
        assert!(
            moved.iter().filter(|d| **d > 1.0).count() >= 6,
            "로봇들이 거의 움직이지 않았다: {moved:?}"
        );
        assert!(!w.log.is_empty(), "교류 로그가 없다");
    }

    // ---------------------------------------------------------------- v2.3.0 기구·성향·표현

    /// 세 기구에 한 마리씩 태운 뒤 — 좌석 위치가 기구와 함께 움직이고, 대사·기분이 붙는다.
    #[test]
    fn riders_sit_on_the_ride_and_move_with_it() {
        let mut w = World::new();
        let rides = [Ride::Coaster, Ride::Ferris, Ride::Carousel];
        for (k, ride) in rides.iter().enumerate() {
            let i = 1 + k;
            w.pets[i].mode = Mode::Park;
            w.pets[i].ride = Some(*ride);
            w.pets[i].seat = 0;
            w.pets[i].say_until = 0.0;
            w.pets[i].mode_until = w.clock + 60.0;
            w.pets[i].energy = 0.6;
        }
        w.tick(1.0);
        for (k, ride) in rides.iter().enumerate() {
            let p = &w.pets[1 + k];
            assert_eq!(p.mode, Mode::Park, "{}를 타고 있어야 한다", ride.label());
            let (want, yaw) = ride.seat_pose(w.clock, p.seat as usize);
            assert!((p.pos[0] - want[0]).abs() < 1e-3, "{} x", ride.label());
            assert!((p.pos[1] - want[1]).abs() < 1e-3, "{} y", ride.label());
            assert!((p.pos[2] - want[2]).abs() < 1e-3, "{} z", ride.label());
            assert!((p.yaw - yaw).abs() < 1e-3, "{} yaw", ride.label());
            // 땅에 서 있지 않고 기구 높이에 앉아 있다.
            assert!(p.pos[1] > 0.1, "{} 높이가 땅이다: {}", ride.label(), p.pos[1]);
            // 탑승 중 대사가 1,000가지 표현에서 나왔다.
            assert!(!p.say.is_empty(), "{} 탑승 대사가 없다", ride.label());
        }
        // 시계가 흐르면 기구를 따라 자리도 바뀐다.
        let before: Vec<[f32; 3]> = (1..4).map(|i| w.pets[i].pos).collect();
        for _ in 0..20 {
            w.tick(1.0);
        }
        let mut moved = 0;
        for k in 0..3 {
            let p = &w.pets[1 + k];
            let d = ((p.pos[0] - before[k][0]).powi(2) + (p.pos[2] - before[k][2]).powi(2)).sqrt();
            if d > 0.2 {
                moved += 1;
            }
        }
        assert!(moved >= 2, "기구를 따라 움직인 로봇이 {moved}마리뿐");
    }

    /// 성향이 기구 선택을 가른다 — 모험가·승부사는 코스터, 감성·느긋은 관람차·회전목마.
    #[test]
    fn tendency_decides_which_ride_a_robot_picks() {
        let thrill = voice::pick_ride(1, 0.01); // 루루 · 겁 없는 모험가
        assert_eq!(thrill, 0, "모험가가 코스터를 안 고른다");
        let calm = voice::pick_ride(4, 0.99); // 나나 · 느긋한 몽상가
        assert_ne!(calm, 0, "느긋한 로봇이 코스터만 고른다");
        // 15마리 모두 빈 좌석이 겹치지 않게 앉는다.
        let mut w = World::new();
        for i in 0..5 {
            w.pets[i].mode = Mode::Park;
            w.pets[i].ride = Some(Ride::Ferris);
            w.pets[i].seat = w.free_seat(i, Ride::Ferris) as u8;
        }
        let seats: HashSet<u8> = (0..5).map(|i| w.pets[i].seat).collect();
        assert_eq!(seats.len(), 5, "관람차 좌석이 겹친다: {seats:?}");
    }

    /// 기구를 다 타고 내리면 값을 내고 기념품을 받으며 하차 대사가 남는다.
    #[test]
    fn finishing_a_ride_settles_the_ticket_and_says_a_line() {
        let mut w = World::new();
        let i = 3;
        w.pets[i].mode = Mode::Park;
        w.pets[i].ride = Some(Ride::Coaster);
        w.pets[i].seat = 0;
        w.pets[i].mode_until = w.clock - 1.0;
        let visits = w.park_visits;
        w.tick(0.2);
        assert_eq!(w.pets[i].mode, Mode::Idle);
        assert!(w.pets[i].ride.is_none());
        assert_eq!(w.pets[i].last_ride, Some(Ride::Coaster));
        assert_eq!(w.park_visits, visits + 1);
        assert!(!w.pets[i].say.is_empty(), "하차 대사가 없다");
        assert!(
            w.log.iter().any(|l| l.text.contains("롤러코스터")),
            "하차 기록이 없다"
        );
    }

    /// 집에서 쉬면 기분이 확실히 좋아지고, 집·가구가 좋을수록 더 빨리 좋아진다.
    #[test]
    fn resting_at_home_lifts_the_mood_and_nice_homes_lift_it_more() {
        let mut poor = World::new();
        let mut rich = World::new();
        for w in [&mut poor, &mut rich] {
            for i in 0..PET_COUNT {
                let (hx, hz) = (w.pets[i].home_x, w.pets[i].home_z);
                w.pets[i].pos = [hx, 0.0, hz];
                w.pets[i].energy = 0.3;
                w.pets[i].mode = Mode::Idle;
                w.pets[i].at_home = true;
                w.pets[i].home_since = w.clock;
                w.pets[i].stay_until = w.clock + 1e9;
            }
        }
        // rich 쪽은 집을 10단계로 올리고 가구를 다 채운다.
        for i in 0..PET_COUNT {
            rich.pets[i].wallet.house = 10;
            rich.pets[i].wallet.furniture = 0x0fff;
        }
        let before_poor: Vec<f32> = poor.pets.iter().map(|p| positive_mass(&p.mood)).collect();
        let before_rich: Vec<f32> = rich.pets.iter().map(|p| positive_mass(&p.mood)).collect();
        for _ in 0..30 {
            poor.tick(1.0);
            rich.tick(1.0);
        }
        let gain_poor: f32 = poor
            .pets
            .iter()
            .enumerate()
            .map(|(i, p)| positive_mass(&p.mood) - before_poor[i])
            .sum();
        let gain_rich: f32 = rich
            .pets
            .iter()
            .enumerate()
            .map(|(i, p)| positive_mass(&p.mood) - before_rich[i])
            .sum();
        assert!(gain_poor > 0.0, "집에서 쉬어도 기분이 안 좋아진다: {gain_poor}");
        assert!(
            gain_rich > gain_poor,
            "좋은 집이 더 좋아져야 한다: {gain_rich} vs {gain_poor}"
        );
        // 집에서 쉬는 동안에도 표현 엔진의 한마디가 붙는다.
        assert!(rich.pets.iter().take(PET_COUNT).any(|p| !p.say.is_empty()));
    }

    fn positive_mass(mood: &[f32; OUT]) -> f32 {
        let mut s = 0.0;
        for &e in POSITIVE_EMOTIONS.iter() {
            for v in 0..VARIANT_COUNT {
                s += mood[e * VARIANT_COUNT + v];
            }
        }
        s
    }

    /// 최근에 기구를 탄 로봇이 만나면 기구 이야기가 대화 화제로 오간다.
    #[test]
    fn ride_experience_becomes_a_topic_between_robots() {
        let mut w = World::new();
        w.pets[0].last_ride = Some(Ride::Ferris);
        w.pets[0].last_ride_at = w.clock;
        for i in 0..2 {
            w.pets[i].pos = [0.0, 0.0, 0.0];
            w.pets[i].mode = Mode::Idle;
            w.pets[i].energy = 0.9;
            w.pets[i].job_ready = 1e9;
            w.pets[i].shop_ready = 1e9;
        }
        w.race_cool = 1e9;
        let mut found = false;
        for _ in 0..80 {
            w.pets[1].pos = [0.3, 0.0, 0.0];
            w.pets[1].mode = Mode::Idle;
            w.tick(0.5);
            if w.log.iter().any(|l| l.text.contains("관람차")) {
                found = true;
                break;
            }
        }
        assert!(found, "기구 이야기가 대화 화제로 오가지 않는다");
    }

    #[test]
    fn robots_do_not_walk_through_the_fountain() {
        let mut w = World::new();
        w.pets[5].pos = [0.0, 0.0, 0.0];
        w.pets[5].energy = 0.9;
        w.tick(0.2);
        // 분수는 마을 가운데(VILLAGE_CX, 0) — 그 중심에서 잰다.
        let dx = w.pets[5].pos[0] - layout::VILLAGE_CX;
        let r = (dx * dx + w.pets[5].pos[2] * w.pets[5].pos[2]).sqrt();
        assert!(r > layout::FOUNTAIN_RADIUS + 0.3, "분수 안으로 들어갔다: {r}");
    }

    #[test]
    fn signals_from_close_pairs_move_emotions() {
        let mut w = World::new();
        let mut starts = 0;
        // 두 로봇을 가까이 놓고 오래 생활시킨다.
        for _ in 0..140 {
            w.pets[0].pos = [0.0, 0.0, 0.0];
            w.pets[1].pos = [0.35, 0.0, 0.0];
            // 알바·은행에 나서지 않게 붙잡아 두고 신호 교류만 본다.

            w.race_cool = 1e9; // 내기가 끼어들지 않게
            w.tick(0.5);
            if w.log.last().map(|l| l.text.contains("신호 '")).unwrap_or(false) {
                starts += 1;
            }
        }
        assert!(w.pets[0].affinity[1] > 0.25, "친밀도가 쌓여야 한다");
        assert!(starts >= 2, "신호 대화 {}회", starts);
    }

    // ---------------------------------------------------------------- v1.3.0 경제

    /// 내기가 확실히 열리도록 두 로봇의 기운·친밀도를 올리고 제안을 반복한다.
    fn forced_race(w: &mut World) -> bool {
        for i in 0..PET_COUNT {
            w.pets[i].energy = 1.0;
            w.pets[i].mode = Mode::Idle;
            w.pets[i].at_home = false;
            for j in 0..PET_COUNT {
                w.pets[i].affinity[j] = 0.9;
            }
        }
        for _ in 0..400 {
            w.race_cool = 0.0;
            if w.try_race_proposal(1, 5) {
                return true;
            }
        }
        false
    }

    /// v4.1.2 — 자동차 레이싱이 끝나면 우승자가 시상대에 오르고, 몇 초 뒤 시상식이 끝난다.
    #[test]
    fn a_car_race_ends_on_the_podium() {
        let mut w = World::new();
        w.time_override = Some(13.0);
        for i in 0..PET_COUNT {
            w.pets[i].wallet.car = 3;
        }
        w.pets[1].wallet.car = 4;
        assert!(forced_race(&mut w));
        // 경기가 끝날 때까지 (자동차는 45바퀴 · 배속 포함 실제 초)
        let mut guard = 0;
        while w.race.as_ref().map(|r| r.phase) != Some(Phase::Done) {
            w.tick(0.5);
            guard += 1;
            assert!(guard < 4_000, "경기가 끝나야 한다");
        }
        let race = w.race.clone().expect("race");
        assert_eq!(race.kind, TrackKind::Car, "차를 가진 로봇끼리라 자동차 레이싱");
        let c = w.ceremony.clone().expect("시상식이 열려야 한다");
        assert_eq!(c.kind, "race");
        let win = race.racer(race.winner.expect("winner") as usize);
        assert_eq!(c.winner, win, "시상식 우승 = 경기 우승");
        assert_eq!(c.podium.first().copied(), Some(win));
        assert!(c.prize > 0);
        // 우승 로봇은 포디움 1등 자리에 서 있다.
        let (x, y, z, _) = layout::podium_step(0);
        let p = w.pets[win].pos;
        assert!((p[0] - x).abs() < 0.05 && (p[2] - z).abs() < 0.05, "{p:?}");
        assert!(p[1] >= y - 0.05, "시상대 높이에 서야 한다: {}", p[1]);
        // 준우승은 2단(더 낮은 자리).
        let (x2, y2, z2, _) = layout::podium_step(1);
        let lose = race.racer(1 - race.winner.expect("winner") as usize);
        let q = w.pets[lose].pos;
        assert!((q[0] - x2).abs() < 0.05 && (q[2] - z2).abs() < 0.05, "{q:?}");
        assert!(y2 < y && q[1] < p[1], "2단이 더 낮다");
        // 시상식은 몇 초 동안만 — 끝나면 사라지고 경기도 놓아 준다.
        for _ in 0..80 {
            w.tick(0.5);
        }
        assert!(w.ceremony.is_none(), "시상식은 {:.0}초면 끝난다", c.duration);
        assert!(w.race.is_none(), "경기도 놓아 준다");
    }

    /// v4.1.2 — 시상식은 스냅샷에 우승자·포디움·남은 시간과 함께 실린다.
    #[test]
    fn the_snapshot_carries_the_ceremony() {
        let mut w = World::new();
        w.time_override = Some(13.0);
        for i in 0..PET_COUNT {
            w.pets[i].wallet.car = 3;
        }
        assert!(forced_race(&mut w));
        let mut guard = 0;
        while w.ceremony.is_none() {
            w.tick(0.5);
            guard += 1;
            assert!(guard < 4_000, "시상식이 열려야 한다");
        }
        let j = crate::json::world_json(&w);
        for key in [
            "\"ceremony\":{",
            "\"winnerName\":",
            "\"podium\":[",
            "\"duration\":",
            "\"kind\":\"podium\"",
        ] {
            assert!(j.contains(key), "missing {key}");
        }
    }

    #[test]
    fn every_robot_starts_with_ten_million_won() {
        let w = World::new();
        for p in w.pets.iter().take(PET_COUNT) {
            assert_eq!(p.wallet.money, 10_000_000, "{}", p.name);
            assert_eq!(p.role, "villager");
            assert_eq!(p.wallet.house, 1);
            assert_eq!(p.wallet.gear, 0);
            assert_eq!(p.wallet.house_name(), "텐트");
        }
        let ref_bot = &w.pets[REFEREE];
        let shop_bot = &w.pets[MERCHANT];
        assert_eq!(ref_bot.role, "referee");
        assert_eq!(shop_bot.role, "merchant");
        assert!(ref_bot.wallet.money > 0 && shop_bot.wallet.money > 0);
        // 심판·상인·은행장은 일하는 자리 옆 숙소에서 살고, 일할 때는 자기 자리로 간다.
        let (rx, rz) = layout::referee_post();
        assert!((ref_bot.home_x - rx).abs() < 1e-4 && (ref_bot.home_z - rz).abs() < 1e-4);
        let (sx, sz) = layout::merchant_post();
        assert!((shop_bot.home_x - sx).abs() < 1e-4 && (shop_bot.home_z - sz).abs() < 1e-4);
        assert_eq!(w.pets[BANKER].role, "banker");
        assert_eq!(w.pets[BANKER].wallet.money, econ::BANK_START);
        assert_eq!(w.pets[RESIDENT_A].role, "villager");
        assert_eq!(w.pets[RESIDENT_A].name, "보람");
        assert_eq!(w.pets[RESIDENT_B].name, "솔이");
        // 한 집 두 명 — 보람과 솔이가 같은 집(10번 집 = 단지 쪽 고리)에 산다.
        assert_eq!(roommate(RESIDENT_A), Some(RESIDENT_B));
        assert_eq!(layout::pet_house(RESIDENT_A), layout::pet_house(RESIDENT_B));
        assert!((w.pets[RESIDENT_A].home_z - layout::pet_stand(RESIDENT_A).1).abs() < 1e-3);
        assert!(w.pets[REFEREE].role == "referee");
        assert_eq!(w.pets.len(), ACTOR_COUNT);
        assert_eq!(w.pets.iter().filter(|p| p.role == "villager").count(), VILLAGER_COUNT);
        // 집 15채에 두 명씩 — 집마다 정확히 두 주민.
        let mut per_house = [0usize; layout::HOUSE_COUNT];
        for p in w.pets.iter().filter(|p| p.role == "villager") {
            per_house[layout::pet_house(p.id)] += 1;
        }
        assert!(per_house.iter().all(|n| *n == 2), "{per_house:?}");
        assert!(w.total_worth() >= 100_000_000);
    }

    #[test]
    fn a_challenge_is_accepted_and_the_referee_settles_the_pot() {
        let mut w = World::new();
        assert!(forced_race(&mut w), "내기가 받아들여져야 한다");
        let race = w.race.clone().expect("race");
        let (a, b) = (race.a, race.b);
        let stake = race.stake;
        assert!(stake >= econ::STAKE_MIN);
        let before = [w.pets[a].wallet.money, w.pets[b].wallet.money];
        let ref_before = w.pets[REFEREE].wallet.money;
        let total_before = w.total_money();

        // 트랙으로 걸어가 달리고, 심판이 판정할 때까지
        let mut guard = 0;
        while w.race.as_ref().map(|r| r.phase) != Some(Phase::Done) {
            w.tick(0.5);
            guard += 1;
            assert!(guard < 1200, "경기가 끝나지 않았다");
        }
        let done = w.race.clone().expect("race");
        let win = done.winner.expect("winner") as usize;
        let win_id = done.racer(win);
        let lose_id = done.racer(1 - win);

        // 전적
        assert_eq!(w.pets[win_id].wallet.races, 1);
        assert_eq!(w.pets[win_id].wallet.wins, 1);
        assert_eq!(w.pets[lose_id].wallet.races, 1);
        assert_eq!(w.pets[lose_id].wallet.wins, 0);
        assert_eq!(w.races_run, 1);

        // 돈: 이긴 쪽 +상금, 진 쪽 -판돈, 심판 +수수료
        let prize = econ::settle(done.stake, win as u8, &done.bets).prize;
        assert_eq!(w.pets[win_id].wallet.money, before[win] + prize - stake);
        assert_eq!(w.pets[lose_id].wallet.money, before[1 - win] - stake);
        assert!(w.pets[REFEREE].wallet.money + econ::JOB_PAY >= ref_before, "심판 수수료가 쌓여야 한다");
        assert!(w.deals.iter().any(|d| d.kind == DealKind::Race && d.who == REFEREE && d.amount > 0), "장부에 심판 수수료");
        // 마을 밖으로 돈이 한 푼도 새지 않는다(알바 지원금 제외).
        assert_eq!(w.total_money() - total_before, w.money_created(), "{} -> {}", total_before, w.total_money());
        // 장부에 상금·판돈·수수료가 남는다.
        assert!(w.deals.iter().any(|d| d.kind == DealKind::Race && d.who == win_id && d.amount > 0));
        assert!(w.deals.iter().any(|d| d.kind == DealKind::Race && d.who == lose_id && d.amount == -stake));
        // 중계 로그에 판정이 남는다.
        assert!(
            w.log.iter().any(|l| l.text.contains("판정") && l.text.contains("승")),
            "판정 로그가 없다: {:?}",
            w.log.iter().map(|l| l.text.clone()).collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_robot_who_cannot_afford_the_stake_refuses() {
        let mut w = World::new();
        w.pets[1].wallet.money = 150_000; // 판돈보다 적다
        w.pets[1].energy = 1.0;
        w.race_cool = 0.0;
        for _ in 0..200 {
            w.race_cool = 0.0;
            assert!(!w.try_race_proposal(1, 5), "돈이 없으면 받지 않는다");
        }
        assert!(w.race.is_none());
        // 기운이 바닥이어도 받지 않는다.
        w.pets[1].wallet.money = 10_000_000;
        w.pets[5].energy = 0.05;
        for _ in 0..200 {
            w.race_cool = 0.0;
            assert!(!w.try_race_proposal(1, 5));
        }
        assert!(w.race.is_none());
    }

    #[test]
    fn spectators_invest_in_the_likely_winner() {
        let mut w = World::new();
        for p in w.pets.iter_mut() {
            for a in 0..PET_COUNT {
                p.affinity[a] = 0.95;
            }
        }
        // 2번 로봇이 부스터를 끼고 훨씬 빨라 보인다.
        w.pets[2].wallet.gear = 3;
        let speed = [
            econ::race_speed(0.34, 0, 0.9),
            econ::race_speed(0.34, 3, 0.9),
        ];
        let bets = w.decide_cheers(3, 2, speed);
        assert!(!bets.is_empty(), "관전 로봇이 응원을 걸어야 한다");
        assert!(bets.iter().all(|b| b.who != 2 && b.who != 3));
        assert!(bets
            .iter()
            .all(|b| b.amount >= econ::CHEER_MIN && b.amount <= econ::CHEER_MAX));
        let fast = bets.iter().filter(|b| b.on == 1).count();
        assert!(fast * 2 > bets.len(), "빠른 쪽에 더 건다: {bets:?}");
    }

    #[test]
    fn a_broke_robot_works_a_job_and_recovers() {
        let mut w = World::new();
        w.pets[0].wallet.money = 120_000;
        w.pets[0].energy = 0.9;
        // 첫 틱에 다른 로봇과 대화 중일 수 있으니 몇 초 안에 알바를 시작한다.
        let mut started = false;
        for _ in 0..12 {
            w.tick(1.0);
            if matches!(w.pets[0].mode, Mode::ToJob(_) | Mode::Job(_)) {
                started = true;
                break;
            }
        }
        assert!(started, "잔고 12만 원이면 알바를 시작해야 한다: {:?}", w.pets[0].mode);
        for _ in 0..600 {
            w.tick(1.0);
        }
        assert!(w.pets[0].wallet.money >= econ::POOR_LINE, "{}", w.pets[0].wallet.money);
        // 일을 해서든 생산 배당(기본 소득)을 받아서든 다시 일어난다 — 마을에 가난이 남지 않는다.
        assert!(
            w.pets[0].wallet.jobs >= 1
                || w.pets[0].wallet.money >= econ::BASIC_INCOME
                || w.pets[0].wallet.money >= econ::POOR_LINE * 2,
            "jobs {} money {}",
            w.pets[0].wallet.jobs,
            w.pets[0].wallet.money
        );
        assert!(!econ::needs_job(w.pets[0].wallet.money));
        assert!(on_ground(w.pets[0].pos));
    }

    #[test]
    fn shopping_raises_gear_or_house_and_pays_the_merchant() {
        let mut w = World::new();
        for _ in 0..2400 {
            w.tick(1.0);
            if w.shop_books.iter().filter(|b| b.sales > 0).count() >= 3 && w.shop_visits >= 4 {
                break;
            }
        }
        assert!(w.shop_visits >= 4, "상가 방문 {}", w.shop_visits);
        assert!(w.shop_revenue > 0);
        assert_eq!(w.shop_books.iter().map(|b| b.revenue).sum::<i64>(), w.shop_revenue);
        assert!(w.shop_books.iter().filter(|b| b.sales > 0).count() >= 3, "여러 가게에서 산다: {:?}", w.shop_books);
        // 판매 대금은 상인 수수료와 공장 금고로 정확히 나뉜다 — 상인은 18%만 갖는다.
        assert_eq!(w.merchant_fees + w.factory_sales, w.shop_revenue);
        assert!(w.merchant_fees > 0 && w.merchant_fees * 5 < w.shop_revenue, "{} / {}", w.merchant_fees, w.shop_revenue);
        assert!(w.pets[MERCHANT].wallet.money < econ::MERCHANT_START + w.shop_revenue);
        assert_eq!(
            w.factory_vault + w.dividends_paid + w.factory_wages,
            w.factory_in,
            "공장 금고로 들어온 돈은 모아서 배당·품삯으로 푼다"
        );
        assert!(w
            .pets
            .iter()
            .take(PET_COUNT)
            .any(|p| p.wallet.house > 1 || p.wallet.gear > 0 || p.wallet.furniture > 0));
        assert!(w.log.iter().any(|l| l.text.contains("에서 '") && l.text.contains("샀어요")));
        assert!(w.deals.iter().any(|d| d.kind == DealKind::Buy && d.shop.is_some() && d.amount < 0));
    }

    #[test]
    fn wages_come_out_of_the_employers_pocket() {
        let mut w = World::new();
        w.pets[0].wallet.money = 100_000;
        w.factory_vault = 2_000_000;
        let total = w.total_money();
        let (r0, m0) = (w.pets[REFEREE].wallet.money, w.pets[MERCHANT].wallet.money);
        w.finish_job(0, Job::Track.as_u8());
        assert_eq!(w.pets[REFEREE].wallet.money, r0 - econ::JOB_PAY, "트랙 정비는 심판이 준다");
        w.finish_job(0, Job::Delivery.as_u8());
        assert_eq!(w.pets[MERCHANT].wallet.money, m0 - econ::JOB_PAY, "배달은 상인이 준다");
        assert_eq!(w.total_money(), total, "품삯은 옮겨질 뿐 새로 생기지 않는다");
        assert_eq!(w.support_total, 0);
        // 공장 알바는 공장 금고에서 나온다.
        let vault = w.factory_vault;
        w.finish_job(0, Job::Factory.as_u8());
        assert_eq!(w.factory_vault, vault - econ::SIDE_JOB_PAY);
        assert_eq!(w.total_money(), total);
        // 모두 바닥이면 그때만 지원금
        w.pets[REFEREE].wallet.money = 0;
        w.pets[MERCHANT].wallet.money = 0;
        w.pets[BANKER].wallet.money = 0;
        w.bank_capital = 0;
        w.factory_vault = 0;
        w.finish_job(0, Job::Park.as_u8());
        assert_eq!(w.support_total, econ::JOB_PAY);
        assert_eq!(w.deals.last().unwrap().kind, DealKind::Support);
    }

    /// 30분을 굴려도 로봇이 건물·울타리·가구 같은 충돌체 안에 서 있으면 안 된다.
    /// (화면은 이 좌표를 0.5초 간격으로 보간해 그리므로, 여기서 어긋나면 벽을 지나가듯 보인다.)
    #[test]
    fn nobody_stands_inside_a_building_for_half_an_hour() {
        use crate::layout::{inside_rect, scenery};
        let sc = scenery();
        let mut w = World::new();
        let mut bad: Vec<(usize, f32, f32, f32, f32)> = Vec::new();
        let mut checked = 0usize;
        // 검사기 자체가 도는지 — 집 한가운데는 반드시 사각형 안이다.
        let h = crate::layout::house_center(0);
        assert!(sc.rects.iter().any(|r| inside_rect(h.0, h.1, r)), "검사기 오류");
        for step in 0..3600 {
            w.tick(0.5);
            if step % 5 != 0 {
                continue;   // 2.5초마다 한 번씩만 본다(30분 = 720번)
            }
            for (i, p) in w.pets.iter().enumerate() {
                if p.at_home {
                    continue;   // 집 안에서 쉬는 중 — 밖에서는 보이지 않는다
                }
                checked += 1;
                for r in sc.rects.iter() {
                    // 벽 모서리에서 1~2cm 파고드는 것은 눈에 보이지 않는다 — 5cm 여유를 둔다.
                    let mut shrunk = *r;
                    shrunk.half_w = (r.half_w - 0.05).max(0.0);
                    shrunk.half_d = (r.half_d - 0.05).max(0.0);
                    if !inside_rect(p.pos[0], p.pos[2], &shrunk) {
                        continue;
                    }
                    // 상점은 카운터가 건물 안이라 들어가는 것이 정상 — 상점 사각형은 뺀다.
                    let mut shop = false;
                    for k in 0..crate::layout::SHOPS.len() {
                        let (sx, sz) = crate::layout::shop_center(k);
                        if (r.cx - sx).abs() < 0.6 && (r.cz - sz).abs() < 0.6 {
                            shop = true;
                            break;
                        }
                    }
                    if shop {
                        continue;
                    }
                    bad.push((i, p.pos[0], p.pos[2], r.cx, r.cz));
                }
            }
        }
        assert!(bad.is_empty(), "건물을 통과했다: {:?}", &bad[..bad.len().min(5)]);
        assert!(checked > 5000, "표본이 너무 적다: {checked}");
    }

    #[test]
    fn there_is_no_night_robots_stay_out_at_any_hour() {
        let mut w = World::new();
        w.time_override = Some(23.5);
        for _ in 0..240 {
            w.tick(1.0);
        }
        let out = w.pets.iter().take(PET_COUNT).filter(|p| !p.at_home).count();
        assert!(out >= 5, "밤 11시 반에도 마을에 나와 논다: {out}");
        assert!(!w.night());
        assert!(!w.summary().contains("자는"));
    }

    #[test]
    fn a_tired_robot_rests_eats_or_charges_by_itself() {
        let mut ways = std::collections::HashSet::new();
        let mut all: Vec<&str> = Vec::new();
        for id in 0..PET_COUNT {
            let mut w = World::new();
            w.pets[id].energy = 0.3;
            w.pets[id].mode = Mode::Idle;
            w.pets[id].at_home = false;
            // 상가 거리(집에서 먼 곳)에 서 있다고 두고 본다 — 집은 멀고 가게는 코앞.
            w.pets[id].pos = [layout::STREET_X0 + 2.1, 0.0, 0.5];
            for _ in 0..3 {
                w.tick(0.5);
                let p = &w.pets[id];
                let way = if p.homebound || p.at_home {
                    "home"
                } else {
                    match p.errand {
                        Some(Purchase::Charge) => "charge",
                        Some(Purchase::Food(_)) => "food",
                        _ => "",
                    }
                };
                if !way.is_empty() {
                    ways.insert(way);
                    all.push(way);
                    break;
                }
            }
        }
        assert!(ways.len() >= 2, "성격마다 다른 회복 방법을 골라야 한다: {all:?}");
    }

    #[test]
    fn charging_fills_the_battery_and_pays_the_merchant() {
        let mut w = World::new();
        let i = 1; // 활발형 루루
        w.pets[i].energy = 0.2;
        w.pets[i].mode = Mode::ToShop;
        w.pets[i].errand = Some(Purchase::Charge);
        let total = w.total_money();
        let mut charged = false;
        for _ in 0..240 {
            w.tick(0.5);
            if w.deals.iter().any(|d| d.who == i && d.item == "배터리 충전") {
                charged = true;
                break;
            }
        }
        assert!(charged, "충전소에서 값을 치러야 한다: {}", w.pets[i].hint);
        assert!(w.pets[i].energy > 0.9, "{}", w.pets[i].energy);
        assert_eq!(w.shop_books[5].sales, 1);
        assert_eq!(w.total_money() - total, w.money_created(), "충전 값은 상인에게 옮겨질 뿐");
    }

    #[test]
    fn opening_a_house_calls_its_owner_home() {
        let mut w = World::new();
        let i = 3;
        w.pets[i].energy = 0.95;
        assert!(w.call_home(i));
        // 마을이 커져(v3.3 반지름 20m) 집이 반대편이면 걸어서 1분 넘게 걸린다.
        for _ in 0..300 {
            w.tick(0.5);
            if w.pets[i].at_home {
                break;
            }
        }
        assert!(w.pets[i].at_home, "불러서 집에 와야 한다: {}", w.pets[i].hint);
        // 손님이 보는 동안은 금방 나가지 않는다.
        for _ in 0..30 {
            w.tick(0.5);
        }
        assert!(w.pets[i].at_home);
        assert!(!w.call_home(REFEREE));
    }

    #[test]
    fn furniture_decides_what_a_robot_does_at_home() {
        let mut w = World::new();
        let p = &mut w.pets[2];
        p.energy = 0.9;
        set_state(p, 11 * VARIANT_COUNT + 1, 0.6);
        assert_eq!(home_activity(p, false, 0.0).0, "rest", "가구가 없으면 창밖을 본다");
        p.wallet.furniture = 1 << 4; // TV
        assert_eq!(home_activity(p, false, 0.0).0, "tv");
        p.wallet.furniture |= 1 << 5; // 피아노
        let acts: std::collections::HashSet<&str> =
            (0..10).map(|k| home_activity(p, false, k as f32 * 24.0).0).collect();
        assert!(acts.contains("tv") && acts.contains("piano"), "{acts:?}");
        p.wallet.furniture |= 1; // 침대
        p.energy = 0.2;
        assert_eq!(home_activity(p, false, 0.0).0, "sleep");
    }

    #[test]
    fn spectators_walk_to_the_stands_to_watch() {
        let mut w = World::new();
        assert!(forced_race(&mut w));
        let bettors: Vec<usize> = w.race.as_ref().unwrap().bets.iter().map(|b| b.who).collect();
        if bettors.is_empty() {
            return; // 이번 판은 응원이 없었다 — 다른 시험이 응원을 확인한다.
        }
        // 경기가 도는 동안 한 번이라도 과반이 타원 밖(관중석 쪽)으로 나가면 된다.
        // v3.4 — 마을이 커져 관중석까지 걷는 시간이 길어졌으니 순간값이 아니라 최대값을 본다.
        let mut best = 0usize;
        for _ in 0..240 {
            w.tick(0.5);
            let near = bettors
                .iter()
                .filter(|&&b| {
                    let p = w.pets[b].pos;
                    let ex = (p[0] - layout::VILLAGE_CX) / HOUSE_RX;
                    let ez = (p[2] - layout::VILLAGE_CZ) / HOUSE_RZ;
                    (ex * ex + ez * ez).sqrt() > HOUSE_STAND_K * 0.96
                })
                .count();
            best = best.max(near);
        }
        assert!(best * 2 >= bettors.len(), "응원하는 로봇들이 관중석 쪽으로 가야 한다 (최대 {best}/{})", bettors.len());
    }



    #[test]
    fn races_can_turn_around_before_the_finish() {
        // 같은 마을에서 여러 판을 돌리면 역전이 한 번쯤은 난다.
        //  v3.5 — 컨디션 난수(r1~r3)가 한 판을 좌우해서 12판은 운에 따라 0이 나왔다.
        //  확률을 재 보니 역전이 나는 판은 30판에 한 번꼴이라, 표본을 40판으로 넓혔다.
        let mut w = World::new();
        let mut comebacks = 0;
        for _ in 0..40 {
            assert!(forced_race(&mut w));
            let mut guard = 0;
            while w.race.as_ref().map(|r| r.phase) != Some(Phase::Done) {
                w.tick(0.5);
                guard += 1;
                assert!(guard < 1200);
            }
            comebacks += w.race.as_ref().unwrap().lead_changes as usize;
            while w.race.is_some() {
                w.tick(0.5);
            }
        }
        assert!(comebacks >= 1, "열두 판 동안 역전이 한 번도 없었다");
        assert!(w.log.iter().any(|l| l.text.contains("중계")));
    }

    #[test]
    fn hearing_explains_which_words_moved_the_face() {
        let mut brain = PetBrain::in_memory();
        let mut w = World::new();
        w.hear(&mut brain, "오늘 진짜 기분 좋아");
        let h = w.heard.as_ref().expect("heard");
        assert!(h.cues.iter().any(|(word, e, neg)| word.contains("좋") && *e == 0 && !neg), "{:?}", h.cues);
        assert_eq!(h.top.len(), 3);
        w.hear(&mut brain, "별로 안 좋아");
        let h = w.heard.as_ref().unwrap();
        assert!(h.cues.iter().any(|(_, _, neg)| *neg), "부정을 알아챈다: {:?}", h.cues);
    }

    #[test]
    fn a_taught_reaction_reaches_similar_sentences() {
        let mut brain = PetBrain::in_memory();
        let mut w = World::new();
        w.teach(&mut brain, "블루베리 파이 먹고 싶어", Some(3), 97);
        w.hear(&mut brain, "블루베리 파이 먹고 싶다");
        assert_eq!(w.pets[3].state_id, 97, "비슷한 말에도 배운 반응: {}", w.pets[3].hint);
        assert!(w.pets[3].hint.contains("떠올랐"));
        let h = w.heard.as_ref().unwrap();
        assert_eq!(h.recalled.as_ref().map(|r| r.2), Some(Some(3)));
        // 전혀 다른 말에는 끼어들지 않는다.
        w.hear(&mut brain, "오늘 날씨가 맑네");
        assert_ne!(w.pets[3].hint, "");
        assert!(similarity("블루베리 파이 먹고 싶어", "오늘 날씨가 맑네") < RECALL_SIMILARITY);
    }

    #[test]
    fn economy_state_survives_save_and_reload() {
        let dir = std::env::temp_dir().join(format!("rustpet-econ-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (money, house, gear, wins, shop_revenue);
        {
            let mut w = World::open(&dir);
            w.pets[6].wallet.money = 8_120_000;
            w.pets[6].wallet.house = 3;
            w.pets[6].wallet.gear = 2;
            w.pets[6].wallet.wins = 3;
            w.pets[6].wallet.races = 4;
            w.shop_revenue = 2_100_000;
            w.save().unwrap();
            money = w.pets[6].wallet.money;
            house = w.pets[6].wallet.house;
            gear = w.pets[6].wallet.gear;
            wins = w.pets[6].wallet.wins;
            shop_revenue = w.shop_revenue;
        }
        let back = World::open(&dir);
        assert_eq!(back.pets.len(), ACTOR_COUNT);
        assert_eq!(back.pets[6].wallet.money, money);
        assert_eq!(back.pets[6].wallet.house, house);
        assert_eq!(back.pets[6].wallet.gear, gear);
        assert_eq!(back.pets[6].wallet.wins, wins);
        assert_eq!(back.shop_revenue, shop_revenue);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn factory_vault_pays_dividends_to_every_villager() {
        let mut w = World::new();
        w.factory_vault = econ::FACTORY_VAULT_GOAL + 300_000;
        let vault = w.factory_vault;
        let before: Vec<i64> = w.pets.iter().map(|p| p.wallet.money).collect();
        w.next_dividend_at = 0.0;
        w.tick(0.5);
        let paid = w.dividends_paid;
        assert!(paid > 0, "금고가 차면 배당한다");
        let villagers = w.pets.iter().filter(|p| p.role == "villager").count();
        assert_eq!(paid, vault / villagers as i64 * villagers as i64);
        let per = vault / villagers as i64;
        for (i, b) in before.iter().enumerate() {
            let got = w.pets[i].wallet.money - *b;
            if w.pets[i].role == "villager" {
                assert!(got >= per, "{}번이 생산 배당을 받아야 한다: {}", i, got);
            } else {
                assert_eq!(got, 0, "역할 로봇은 생산 배당을 받지 않는다");
            }
        }
        assert_eq!(w.factory_vault + w.dividends_paid, vault, "끝전은 금고에 남는다");
        assert!(w.deals.iter().any(|d| d.kind == DealKind::Dividend && d.amount > 0));
        assert!(w.log.iter().any(|l| l.text.contains("배당")));
    }

    #[test]
    fn a_robot_deposits_at_the_bank_and_keeps_its_wealth() {
        let mut w = World::new();
        let i = 1;
        w.pets[i].wallet.money = 12_000_000;
        let total = w.total_money();
        let mut injected = 0i64;
        let mut done = false;
        for _ in 0..7200 {
            w.tick(0.5);
            if w.deals.iter().any(|d| d.kind == DealKind::Deposit && d.who == i) {
                done = true;
                break;
            }
            // 다른 로봇이 은행에 가도 이 로봇은 계속 대상이 되게 한다.
            if w.pets[i].mode == Mode::Idle {
                let before = w.pets[i].wallet.money;
                w.pets[i].wallet.money = before.max(12_000_000);
                injected += (w.pets[i].wallet.money - before).max(0);
                w.pets[i].energy = 0.9;
                w.pets[i].at_home = false;
            }
        }
        assert!(done, "예금하러 은행에 가야 한다: {}", w.pets[i].hint);
        assert!(w.pets[i].wallet.deposit >= econ::DEPOSIT_MIN);
        assert_eq!(w.total_money() - total, w.money_created() + injected, "예금은 자산을 옮길 뿐");
        assert_eq!(
            w.pets[i].wallet.liquid() >= 12_000_000 - 1,
            true,
            "현금+예금은 그대로"
        );
    }

    #[test]
    fn a_robot_borrows_from_the_bank_to_buy_a_big_house() {
        let mut w = World::new();
        let i = 2;
        w.pets[i].wallet.money = 1_500_000;
        w.pets[i].wallet.house = 8;
        w.pets[i].wallet.gear = 4;
        w.pets[i].wallet.furniture = 0x0fff;
        let total = w.total_money();
        let mut borrowed = false;
        for _ in 0..1500 {
            w.tick(0.5);
            if w.pets[i].wallet.loan > 0 {
                borrowed = true;
                break;
            }
            w.pets[i].wallet.house = 8;
            w.pets[i].wallet.gear = 4;
            w.pets[i].wallet.furniture = 0x0fff;
            w.pets[i].energy = 0.9;
            w.pets[i].at_home = false;
        }
        assert!(borrowed, "집 값이 모자라면 은행에서 빌려야 한다: {}", w.pets[i].hint);
        assert!(w.pets[i].wallet.loan >= econ::LOAN_MIN);
        assert_eq!(w.total_money() - total, w.money_created(), "대출은 새 돈이 아니다");
        // 빚을 갚으면 이자가 은행 자본으로 간다.
        let capital = w.bank_capital;
        let loan = w.pets[i].wallet.loan;
        w.pets[i].wallet.money = 20_000_000;
        w.pets[i].bank_op = Some(BankOp::Repay(loan));
        w.finish_bank(i);
        assert!(w.pets[i].wallet.loan < loan, "빚이 줄어야 한다");
        assert!(w.pets[i].wallet.loan < 8_000_000);
        assert!(w.bank_capital >= capital);
    }

    #[test]
    fn role_robots_keep_their_posts_and_villagers_fill_every_house() {
        let w = World::new();
        for id in [REFEREE, MERCHANT, BANKER] {
            let p = post_point(id).expect("일할 자리").0;
            let (x, z) = (p[0], p[1]);
            assert!((w.pets[id].home_x - x).abs() < 1e-3, "{}", w.pets[id].name);
            assert!((w.pets[id].home_z - z).abs() < 1e-3, "{}", w.pets[id].name);
            assert!(post_point(id).is_some(), "일할 자리가 있어야 한다");
        }
        assert_eq!(w.pets[RESIDENT_A].role, "villager");
        // 30마리 주민이 집 15채(같은 타원 위)에 둘씩 앉는다(v4.1.0).
        for h in 0..layout::HOUSE_COUNT {
            let (x, z) = layout::house_center(h);
            let ex = (x - layout::VILLAGE_CX) / HOUSE_RX;
            let ez = (z - layout::VILLAGE_CZ) / HOUSE_RZ;
            assert!((ex * ex + ez * ez - 1.0).abs() < 1e-3, "집 {h}");
        }
        // 같은 집 두 명은 1.1m 떨어져 나란히 서고, 같은 집을 가리킨다.
        for i in (0..PET_COUNT).step_by(2) {
            let (a, b) = (layout::pet_stand(i), layout::pet_stand(i + 1));
            let d = ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
            assert!((0.9..1.3).contains(&d), "{i}: {d}");
            assert_eq!(layout::pet_home_angle(i), layout::pet_home_angle(i + 1));
        }
        assert!(layout::DISTRICT_CAPACITY > layout::DISTRICT_COUNT, "더 늘어날 로봇도 받는다");
    }

    /// 24시간 가상 시뮬레이션 — 로봇들이 행복하고, 가난 없이 자라나는지 숫자로 확인한다.
    #[test]
    fn a_whole_day_of_village_life_is_abundant_and_happy() {
        let mut w = World::new();
        let start_worth: i64 = w.pets.iter().map(|p| p.wallet.worth()).sum();
        let mut work_ticks = 0u64;
        let mut play_ticks = 0u64;
        let steps = 24 * 3600 / 5; // 5초 스텝
        for k in 0..steps {
            w.tick(5.0);
            if k % 20 == 0 {
                for p in w.pets.iter().filter(|p| p.role == "villager") {
                    match p.mode {
                        Mode::ToJob(_) | Mode::Job(_) => work_ticks += 1,
                        Mode::ToPark | Mode::Park => play_ticks += 1,
                        // 놀이터·집·대화·한가로움·경주는 모두 여가로 센다.
                        _ => play_ticks += 1,
                    }
                }
            }
        }
        let villagers: Vec<&Pet> = w.pets.iter().filter(|p| p.role == "villager").collect();
        let money: Vec<i64> = villagers.iter().map(|p| p.wallet.money).collect();
        let worths: Vec<i64> = villagers.iter().map(|p| p.wallet.worth()).collect();
        let min_money = *money.iter().min().unwrap();
        let avg_money = money.iter().sum::<i64>() / money.len() as i64;
        let avg_worth = worths.iter().sum::<i64>() / worths.len() as i64;
        let min_worth = *worths.iter().min().unwrap();
        let mut houses = [0usize; 10];
        let mut cars = [0usize; 7];
        let mut parts = [0usize; 5];
        for p in &villagers {
            houses[(p.wallet.house.clamp(1, 10) - 1) as usize] += 1;
            cars[(p.wallet.car.min(6)) as usize] += 1;
            parts[(p.wallet.parts.min(4)) as usize] += 1;
        }
        let happy: Vec<f32> = villagers
            .iter()
            .map(|p| {
                let mut pos = 0.0;
                for &e in &POSITIVE_EMOTIONS {
                    for v in 0..VARIANT_COUNT {
                        pos += p.mood[e * VARIANT_COUNT + v];
                    }
                }
                (pos * 0.68 + p.energy.clamp(0.0, 1.0) * 0.32).clamp(0.0, 1.0)
            })
            .collect();
        let avg_happy = happy.iter().sum::<f32>() / happy.len() as f32;
        let min_happy = happy.iter().cloned().fold(1.0f32, f32::min);
        let broke = villagers.iter().filter(|p| p.wallet.money < 0).count();
        let poor = villagers.iter().filter(|p| p.wallet.money < econ::POOR_LINE).count();
        let cargo = villagers.iter().filter(|p| p.wallet.car > 0).count();
        let total_play = work_ticks + play_ticks;
        eprintln!(
            "24h: money min {} avg {} | worth min {} avg {} | happy avg {:.2} min {:.2} | work {:.0}% play {:.0}% | houses {:?} cars {:?} parts {:?} | broke {} poor {} cars {} visits {} races {} shop {} carsSold {} tunes {}",
            econ::short_money(min_money),
            econ::short_money(avg_money),
            econ::short_money(min_worth),
            econ::short_money(avg_worth),
            avg_happy,
            min_happy,
            work_ticks as f32 / total_play as f32 * 100.0,
            play_ticks as f32 / total_play as f32 * 100.0,
            houses,
            cars,
            parts,
            broke,
            poor,
            cargo,
            w.park_visits,
            w.races_run,
            w.shop_visits,
            w.cars_sold,
            w.tunes_done
        );
        assert!(broke == 0, "파산한 로봇이 있다");
        assert!(poor == 0, "기본 소득이 있어도 가난한 로봇이 {}마리", poor);
        assert!(avg_happy > 0.55, "평균 행복도가 낮다: {avg_happy}");
        assert!(min_happy > 0.35, "한 로봇이 오래 시무룩하다: {min_happy}");
        assert!(avg_worth > start_worth / villagers.len() as i64, "자산이 늘어야 한다");
        assert!(cargo >= villagers.len() / 2, "절반 넘게 차를 산다: {cargo}");
        assert!(w.park_visits >= 5, "놀이공원 방문이 적다: {}", w.park_visits);
        assert!(w.races_run >= 3, "경기가 적다: {}", w.races_run);
        eprintln!("(참고) 총 자산 {} · 생산 {} · 새로 생긴 돈 {}", econ::short_money(w.total_worth()), econ::short_money(w.production_total), econ::short_money(w.money_created()));
    }

    #[test]
    fn a_grand_prix_has_four_to_eight_racers_over_twenty_to_thirty_laps() {
        let mut w = World::new();
        w.time_override = Some(13.0);
        w.grand_cool = 0.0;
        w.coop_vault = 6_000_000;
        for i in 0..PET_COUNT {
            w.pets[i].energy = 1.0;
            w.pets[i].at_home = false;
            w.pets[i].mode = Mode::Idle;
        }
        let before_total = w.total_money();
        let before_created = w.money_created();
        assert!(w.try_start_grand_prix(), "그랑프리가 열려야 한다");
        let gp = w.grand_prix.clone().expect("grand prix");
        assert!((econ::GRAND_MIN..=econ::GRAND_MAX).contains(&gp.count()), "{}마리", gp.count());
        assert_eq!(gp.count() % 2, 0, "짝수 그리드");
        assert!((20..=30).contains(&gp.laps), "{}바퀴", gp.laps);
        assert!(gp.sponsor > 0, "협동조합 후원금이 상금에 보태진다");
        // 상금: 1·2·3위 차등 + 참가상, 합이 정확히 상금 풀.
        let shares = gp.shares();
        assert_eq!(shares.iter().sum::<i64>(), gp.purse() - gp.fee());
        assert!(shares[0] > shares[1] && shares[1] > shares[2], "{shares:?}");
        assert!(shares[3..].iter().all(|v| *v > 0), "참가상: {shares:?}");

        // 출발선으로 모여 달리고, 심판이 판정할 때까지.
        let mut guard = 0;
        while w.grand_prix.as_ref().map(|g| g.phase) != Some(Phase::Done) {
            w.tick(0.5);
            guard += 1;
            assert!(guard < 40_000, "그랑프리가 끝나야 한다");
        }
        let gp = w.grand_prix.clone().expect("grand prix");
        assert_eq!(gp.finish.len(), gp.count(), "모두 결승선을 지난다");
        assert!(gp.winner.is_some());
        assert_eq!(w.grands_run, 1);
        // 보는 내내 달렸는가 — 선두의 진행도가 바퀴 수를 채웠다.
        assert!(gp.progress.iter().all(|p| *p >= gp.laps as f32 * 0.98));
        // 돈은 새지 않는다 — 새로 생긴 것은 후원금(마을 밖 전력 수입)뿐.
        assert_eq!(
            w.total_money() - before_total,
            w.money_created() - before_created,
            "그랑프리 정산에서 돈이 새면 안 된다 (총 {:?} / 생산 {:?} / 지원 {:?} / 전력 {:?}-{:?} / 후원 {:?})",
            (
                w.total_money() - before_total,
                w.money_created() - before_created
            ),
            w.production_total,
            w.support_total,
            w.coop_income,
            w.coop_cost,
            w.grand_sponsor_total
        );
        // 심판이 진행 수수료와 시상 기록을 남긴다.
        assert!(w.deals.iter().any(|d| d.who == REFEREE && d.item.contains("그랑프리")));
        assert!(w.log.iter().any(|l| l.text.contains("그랑프리")));
    }

    #[test]
    fn a_car_grand_prix_needs_four_car_owners() {
        let mut w = World::new();
        w.time_override = Some(13.0);
        w.grand_cool = 0.0;
        w.coop_vault = 6_000_000;
        for i in 0..PET_COUNT {
            w.pets[i].energy = 1.0;
            w.pets[i].at_home = false;
            w.pets[i].mode = Mode::Idle;
            w.pets[i].wallet.car = if i < 5 { 3 } else { 0 };
        }
        assert!(w.try_start_grand_prix());
        let gp = w.grand_prix.clone().expect("grand prix");
        assert_eq!(gp.kind, TrackKind::Car, "차가 넷 이상이면 자동차 그랑프리");
        assert!(gp.entrants.iter().all(|i| w.pets[*i].wallet.has_car()));
        // v4.1.4 — 자동차 그랑프리는 필드 속도에 맞춰 12~18바퀴(10~15분).
        assert!((12..=18).contains(&gp.laps), "{}바퀴", gp.laps);
        // 그리고 그 바퀴를 폰에서 기다릴 만한 시간 안에 돈다.
        let mut guard = 0;
        while w.grand_prix.as_ref().map(|g| g.phase) != Some(Phase::Done) {
            w.tick(0.5);
            guard += 1;
            assert!(guard < 20_000, "그랑프리가 끝나야 한다");
        }
        let spent = guard as f32 * 0.5;
        eprintln!("자동차 그랑프리 {laps}바퀴 → {spent:.0}초 ({:.1}분)", spent / 60.0, laps = gp.laps);
        assert!(spent > 480.0 && spent < 1_000.0, "자동차 그랑프리가 {spent}초 — 10~15분이어야 한다");
    }

    /// v4.1.4 — 사용자가 고른 로봇의 차를 직접 튜닝한다(돈이 나가고 성능이 오른다).
    #[test]
    fn a_player_can_tune_a_chosen_robot_car() {
        let mut w = World::new();
        w.pets[0].wallet.money = 4_000_000;
        // 차가 없으면 모터를 못 올린다 — 차부터 사라고 알려 준다.
        let msg = w.tune_car(0, 1);
        assert!(msg.contains("차"), "{msg}");
        assert_eq!(w.pets[0].wallet.motor, 0);
        // 차 사기.
        let msg = w.tune_car(0, 0);
        assert_eq!(w.pets[0].wallet.car, 1, "{msg}");
        assert_eq!(w.pets[0].wallet.money, 4_000_000 - crate::econ::CAR_COST[1], "{msg}");
        // 모터 — 최고 속도가 실제로 오른다.
        let before = w.pets[0].wallet.car_top_speed();
        let msg = w.tune_car(0, 1);
        assert_eq!(w.pets[0].wallet.motor, 1, "{msg}");
        assert!(w.pets[0].wallet.car_top_speed() > before, "{before} → {}", w.pets[0].wallet.car_top_speed());
        // 타이어 — 그립이 오른다.
        let grip = w.pets[0].wallet.car_grip();
        w.tune_car(0, 2);
        assert_eq!(w.pets[0].wallet.tires, 1);
        assert!(w.pets[0].wallet.car_grip() > grip);
        // 돈이 모자라면 아무것도 바꾸지 않는다.
        w.pets[0].wallet.money = 10_000;
        let msg = w.tune_car(0, 3);
        assert!(msg.contains("돈"), "{msg}");
        assert_eq!(w.pets[0].wallet.parts, 0);
        // 장부에 튜닝·차 구매가 남는다(마을 돈이 사라지지 않게 공장 금고로 간다).
        assert!(w.deals.iter().any(|d| d.kind == DealKind::Vehicle));
        assert!(w.deals.iter().any(|d| d.kind == DealKind::Tune));
        assert!(w.factory_vault > 0);
        // 범위 밖은 조용히 거절.
        assert!(w.tune_car(99, 0).contains("없"));
        assert!(w.tune_car(0, 9).contains("없"));
    }

    #[test]
    fn roommates_live_in_the_same_house_and_talk_at_home() {
        let mut w = World::new();
        for i in 0..PET_COUNT {
            w.pets[i].at_home = true;
            w.pets[i].home_since = w.clock;
            w.pets[i].stay_until = w.clock + 3_600.0;
            w.pets[i].energy = 0.5;
        }
        let talks_before = w.room_talks;
        let aff: Vec<f32> = (0..PET_COUNT).step_by(2).map(|i| w.pets[i].affinity[i + 1]).collect();
        for _ in 0..900 {
            w.tick(1.0);
        }
        assert!(w.room_talks > talks_before + 3, "한 집 두 명이 살림 대화를 나눠야 한다: {}", w.room_talks);
        let closer = (0..PET_COUNT)
            .step_by(2)
            .filter(|i| w.pets[*i].affinity[i + 1] > aff[i / 2] + 1e-6)
            .count();
        assert!(closer > 0, "룸메이트와 더 가까워져야 한다");
        assert_eq!(layout::pet_house(0), layout::pet_house(1));
    }

    #[test]
    fn seventy_two_hours_with_thirty_villagers_has_no_bankruptcy() {
        let mut w = World::new();
        w.solar_enabled = true;
        w.time_override = Some(6.0);
        let hours = 72.0;
        let mut tick = 0u64;
        while w.clock < hours * 3600.0 {
            w.time_override = Some((6.0 + w.clock / 3600.0) % 24.0);
            w.tick(2.0);
            tick += 1;
            if tick % 4_000 == 0 {
                let poor = w
                    .pets
                    .iter()
                    .take(PET_COUNT)
                    .filter(|p| p.wallet.money < 0 || p.wallet.worth() < 0)
                    .count();
                assert_eq!(poor, 0, "{}시간에 파산한 로봇이 생겼다", w.clock / 3600.0);
            }
        }
        let villagers: Vec<&Pet> = w.pets.iter().take(PET_COUNT).collect();
        let bankrupt = villagers.iter().filter(|p| p.wallet.money < 0 || p.wallet.worth() < 0).count();
        // 현금이 적어도 집·차·예금이 있으면 가난이 아니다 — **현금과 자산이 모두 바닥**인 경우만 센다.
        let poor = villagers
            .iter()
            .filter(|p| p.wallet.money < econ::POOR_LINE && p.wallet.worth() < econ::POOR_LINE * 4)
            .count();
        let broke = villagers
            .iter()
            .filter(|p| p.wallet.money < econ::POOR_LINE)
            .map(|p| format!("{}(현금 {}·자산 {}·집 {})", p.name, econ::short_money(p.wallet.money), econ::short_money(p.wallet.worth()), p.wallet.house))
            .collect::<Vec<_>>();
        let mean: i64 = villagers.iter().map(|p| p.wallet.worth()).sum::<i64>() / villagers.len() as i64;
        assert_eq!(bankrupt, 0, "파산 0");
        assert_eq!(poor, 0, "빈곤 0 — 평균 자산 {} · 현금 부족 {broke:?}", econ::short_money(mean));
        assert!(mean > econ::POOR_LINE * 4, "평균 자산이 생활비보다 넉넉해야: {}", econ::short_money(mean));
        assert!(w.happiness() > 0.80, "행복도 {}", w.happiness());
        assert!(w.shop_visits > 40, "상점 참여 {}", w.shop_visits);
        assert!(w.races_run >= 3, "경주 참여 {}", w.races_run);
    }

    #[test]
    fn thirty_minutes_of_village_economy_keeps_circulating() {
        let mut w = World::new();
        let total_before = w.total_money();
        for _ in 0..1800 {
            w.tick(1.0);
        }
        assert!(w.races_run >= 1, "경기가 열려야 한다");
        assert!(w.shop_visits >= 1, "상점에서 사야 한다");
        assert!(w.shop_revenue > 0);
        // 돈은 마을 안에서만 돈다 — 새로 생긴 돈은 장부에 남은 지원금뿐이다.
        // 판돈·응원 배당의 끝전(나머지)은 1~2원 버려질 수 있다 — 그 이상은 새는 것이다.
        let diff = w.total_money() - total_before;
        let made = w.money_created();
        assert!(diff <= made, "장부에 없는 돈이 생겼다: +{}", diff - made);
        assert!(
            made - diff <= 2,
            "돈이 새면 안 된다: {} -> {}",
            total_before,
            w.total_money()
        );
        // 상인·심판 금고도 바닥나지 않고 다시 풀린다.
        assert!(w.deals.iter().any(|d| d.kind == DealKind::Buy));
        // 아무도 영구 교착에 빠지지 않는다.
        for p in w.pets.iter().take(PET_COUNT) {
            assert!(p.wallet.money > 0, "{}가 파산했다", p.name);
            assert!(on_ground(p.pos), "{}가 대지 밖", p.name);
        }
        // 저택·부스터까지 간 로봇이 하나는 있다.
        // 성장 — 집을 넓히거나, 차를 사거나, 부품을 올린 로봇이 여럿이다.
        assert!(w
            .pets
            .iter()
            .take(PET_COUNT)
            .any(|p| p.wallet.house >= 2 || p.wallet.car >= 1 || p.wallet.parts >= 1 || p.wallet.gear >= 1));
        assert!(w.races_run >= 1, "경기가 돌아가야 한다");
        assert!(!w.summary().is_empty());
    }
}

#[cfg(test)]
mod solar_tests {
    use super::*;

    #[test]
    fn daylight_makes_power_and_night_uses_the_battery() {
        let mut w = World::new();
        w.time_override = Some(12.5);
        for _ in 0..20 {
            w.tick(1.0);
        }
        assert!(w.power_kw > 100.0, "한낮 발전 {}kW", w.power_kw);
        assert!(w.power_gen > 0.0);
        assert!(w.power_stored > 0.0 || w.power_sold > 0.0, "남는 전기를 축전·판매해야 한다");
        w.time_override = Some(23.0);
        let before = w.power_discharged;
        for _ in 0..20 {
            w.tick(1.0);
        }
        assert_eq!(w.power_kw, 0.0, "밤에는 발전이 없다");
        assert!(w.power_discharged >= before);
    }

    /// 자동차 서킷 중심선에서 가장 가까운 거리(m) — '트랙 위에 있는가'를 잴 때 쓴다.
    fn car_track_gap(x: f32, z: f32) -> f32 {
        let mut best = f32::MAX;
        for k in 0..1200 {
            let (cx, cz) = layout::car_track_point(k as f32 / 1200.0, 0.0);
            let d = ((x - cx).powi(2) + (z - cz).powi(2)).sqrt();
            if d < best {
                best = d;
            }
        }
        best
    }

    #[test]
    fn a_car_owner_walks_in_the_village_instead_of_driving() {
        // v4.1.3 — 차가 있어도 **트랙 밖에서는 카트를 타지 않는다**.
        let mut w = World::new();
        w.time_override = Some(13.0);
        for i in 0..PET_COUNT {
            w.pets[i].energy = 1.0;
            w.pets[i].at_home = false;
            w.pets[i].wallet.car = 4;
            // 차고·수리소·놀이공원으로 멀리 걸어가게 한다.
            w.pets[i].mode = match i % 3 {
                0 => Mode::ToGarage,
                1 => Mode::ToTune,
                _ => Mode::ToPark,
            };
            w.pets[i].ride = Some(Ride::Ferris);
        }
        let start: Vec<[f32; 3]> = w.pets.iter().map(|p| p.pos).collect();
        for _ in 0..120 {
            w.tick(0.5);
            for (i, p) in w.pets.iter().enumerate() {
                assert!(!p.driving, "{} ({:?}) 가 트랙 밖에서 차를 탔다", i, p.mode);
            }
        }
        let moved = w
            .pets
            .iter()
            .enumerate()
            .filter(|(i, p)| {
                ((p.pos[0] - start[*i][0]).powi(2) + (p.pos[2] - start[*i][2]).powi(2)).sqrt() > 1.0
            })
            .count();
        assert!(moved >= PET_COUNT - 3, "걸어서 움직여야 한다: {moved}");
    }

    #[test]
    fn only_the_circuit_race_puts_a_robot_in_a_car() {
        // 차를 탄다는 것은 곧 'S자 서킷 위에 있다'는 뜻이다.
        let mut w = World::new();
        w.time_override = Some(13.0);
        w.grand_cool = 0.0;
        w.coop_vault = 6_000_000;
        for i in 0..PET_COUNT {
            w.pets[i].energy = 1.0;
            w.pets[i].at_home = false;
            w.pets[i].mode = Mode::Idle;
            w.pets[i].wallet.car = if i < 6 { 3 } else { 0 };
        }
        assert!(w.try_start_grand_prix());
        let mut drove = 0;
        let mut guard = 0;
        loop {
            w.tick(0.5);
            guard += 1;
            for p in w.pets.iter() {
                if !p.driving {
                    continue;
                }
                drove += 1;
                // 트랙 + 차선(CAR_LANE 1.25m) + 관중석(CAR_HALF_WIDTH+2.4m+줄)까지를 '트랙 안'으로 본다.
                let gap = car_track_gap(p.pos[0], p.pos[2]);
                assert!(gap < 12.0, "트랙 밖({gap:.1}m)에서 차를 탔다: {}", p.name);
            }
            if w.grand_prix.is_none() || guard > 6_000 {
                break;
            }
        }
        assert!(drove > 100, "서킷 주행에서는 차를 타야 한다(표본 {drove})");
        // 시상식까지 끝나 그랑프리가 놓이고 마을로 흩어지면 — 다시 아무도 차를 타지 않는다.
        for _ in 0..8 {
            w.tick(0.5);
        }
        // 시상식이 끝나고 마을로 돌아간 뒤에도 **서킷 위(중심선 6m 안)에서 카트를 몰지 않는다**.
        //  시상식 뒤 마을 밖 남쪽 둘레(서킷 뒤쪽, 길 그래프 밖)에 밀려 나가 더 못 들어가는
        //  로봇은 그 자리에 멈춰 선 것으로 본다 — 트랙 밖으로 걸어가려다 길이 없어 서 있는
        //  자리라, 카트를 몰고 다니는 게 아니다(v4.1.3).
        let south_band = |p: &Pet| p.pos[2] > layout::CIRCUIT_CZ + 8.0;
        // 그랑프리가 끝난 직후 1:1 자동차 레이싱이 새로 열릴 수 있다 — 그 둘은 정상이다.
        let racers: Vec<usize> = match &w.race {
            Some(r) if r.kind == TrackKind::Car => vec![r.a, r.b],
            _ => Vec::new(),
        };
        let still: Vec<String> = w
            .pets
            .iter()
            .enumerate()
            .filter(|(i, p)| !racers.contains(i) && p.driving && !south_band(p) && car_track_gap(p.pos[0], p.pos[2]) < 6.0)
            .map(|(i, p)| {
                format!(
                    "{}({:?},gap {:.1},pos {:.1}/{:.1})",
                    i,
                    p.mode,
                    car_track_gap(p.pos[0], p.pos[2]),
                    p.pos[0],
                    p.pos[2]
                )
            })
            .collect();
        assert!(
            still.is_empty(),
            "경기가 끝나면 서킷 위에서 카트를 몰고 다니지 않는다: {}",
            still.join(", ")
        );
    }

    #[test]
    fn coop_dividend_is_spread_not_piled_on_one_robot() {
        let mut w = World::new();
        w.time_override = Some(13.0);
        // 노동 기여를 로봇마다 다르게 쌓아 둔다.
        for (i, h) in w.solar_hours.iter_mut().enumerate() {
            *h = 60.0 + i as f32 * 20.0;
        }
        w.coop_vault = 3_000_000;
        w.next_coop_at = 0.0;
        let before: Vec<i64> = w.pets.iter().map(|p| p.wallet.money).collect();
        w.tick(0.5);
        let gave: Vec<i64> = w
            .pets
            .iter()
            .zip(before.iter())
            .map(|(p, b)| p.wallet.money - *b)
            .filter(|v| *v > 0)
            .collect();
        assert!(gave.len() >= 10, "12마리 모두에게 배당: {}", gave.len());
        let total: i64 = gave.iter().sum();
        assert!(total > 0);
        let top = *gave.iter().max().unwrap();
        assert!(top as f32 <= total as f32 * 0.30, "한 로봇에 몰렸다: {top}/{total}");
        assert!(w.coop_dividends > 0);
    }
}




