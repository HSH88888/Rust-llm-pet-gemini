//! 목소리 — 로봇 15마리의 **성향 프로필**과 **1,000가지가 넘는 한국어 표현 엔진**.
//!
//! 순수 러스트(외부 크레이트 0개)로 세 가지를 한다.
//!
//! * **성향**: 로봇마다 8가지 축(모험·승부·호기심·장난·성실·감성·수다·느긋) 가중치 벡터를
//!   준다. 이 벡터 하나가 말투·놀이기구 취향·집에서의 만족감을 함께 정한다.
//! * **표현**: (상황 × 성향 × 활동문장/마음문장 × 지금 감정 × 감정 꼬리)를 조합해
//!   손으로 쓴 288개 문장과 60개 감정 꼬리에서 2,000가지가 넘는 문장을 만들어 낸다.
//!   `corpus()` 가 그 전부를 실제 문자열 조합으로 펼쳐 두고, 시험이 1,000개 이상·
//!   전부 서로 다름을 확인한다.
//! * **고르기**: 상황·성향·지금 기분(신경망이 낸 120상태 분포)·최근에 쓴 문장에 점수를 매겨
//!   가장 그 로봇다운 한 문장을 고른다. 사용자와 놀고 나면 그 감정의 문장에 취향이 붙는다
//!   (`reward`) — 학습은 신경망(`brain.rs`)과 이 취향 벡터가 나눠 맡는다.

use std::sync::OnceLock;

use crate::states::EMOTION_COUNT;

// ---------------------------------------------------------------- 성향 축

/// 성향 축 8가지 — 프로필 가중치 벡터의 차원.
pub const AXES: [&str; 8] = ["모험", "승부", "호기심", "장난", "성실", "감성", "수다", "느긋"];
pub const AXIS_COUNT: usize = 8;

/// 말투 묶음(원형) 8가지 — 문장 틀을 고르는 단위.
pub const ARCHETYPES: [&str; 8] = [
    "모험가",
    "승부사",
    "탐험가",
    "장난꾸러기",
    "성실파",
    "감성파",
    "수다쟁이",
    "느긋이",
];
pub const ARCH_KEYS: [&str; 8] = [
    "adventurer",
    "competitor",
    "explorer",
    "trickster",
    "diligent",
    "sentimental",
    "chatty",
    "easygoing",
];
pub const ARCH_COUNT: usize = 8;

/// 로봇 한 마리의 성향 — 원형 하나 + 8축 가중치 + 한 줄 소개.
pub struct Profile {
    /// 말투 묶음 인덱스(0..8)
    pub arch: usize,
    /// 화면에 띄우는 성향 이름 — 예: "호기심 탐험가"
    pub name: &'static str,
    /// 성향을 한 줄로 — HUD 정보 패널에 그대로 나간다.
    pub tagline: &'static str,
    /// 8축 가중치 (0..1) — 말투·기구 취향·집 만족감을 함께 정한다.
    pub axes: [f32; AXIS_COUNT],
}

/// 15마리의 성향표 — `world::DESIGNS` 와 같은 순서(0..14).
pub const PROFILES: [Profile; 33] = [
    // 0 모모 · 다정형
    Profile {
        arch: 5,
        name: "다정한 감성파",
        tagline: "남의 기분을 먼저 살피는 포근한 로봇",
        axes: [0.30, 0.25, 0.55, 0.30, 0.60, 0.95, 0.55, 0.50],
    },
    // 1 루루 · 활발형
    Profile {
        arch: 0,
        name: "겁 없는 모험가",
        tagline: "빠르고 높은 것만 보면 일단 달려가는 로봇",
        axes: [0.95, 0.70, 0.60, 0.60, 0.40, 0.45, 0.60, 0.20],
    },
    // 2 코코 · 호기심형
    Profile {
        arch: 2,
        name: "호기심 탐험가",
        tagline: "왜 그런지 모르면 못 견디는 로봇",
        axes: [0.70, 0.40, 1.00, 0.45, 0.55, 0.50, 0.55, 0.35],
    },
    // 3 보리 · 소심형
    Profile {
        arch: 7,
        name: "조심스런 관찰자",
        tagline: "한 발 물러서 지켜보다 천천히 다가가는 로봇",
        axes: [0.15, 0.20, 0.55, 0.20, 0.50, 0.60, 0.30, 0.70],
    },
    // 4 나나 · 잠꾸러기
    Profile {
        arch: 7,
        name: "느긋한 몽상가",
        tagline: "낮잠과 창밖 풍경을 사랑하는 로봇",
        axes: [0.20, 0.15, 0.40, 0.25, 0.40, 0.70, 0.25, 0.95],
    },
    // 5 토토 · 장난형
    Profile {
        arch: 3,
        name: "못 말리는 장난꾸러기",
        tagline: "놀릴 사람을 늘 찾고 다니는 로봇",
        axes: [0.60, 0.45, 0.65, 1.00, 0.30, 0.40, 0.60, 0.30],
    },
    // 6 깜이 · 깐깐형
    Profile {
        arch: 1,
        name: "승부욕 승부사",
        tagline: "한 판 붙으면 끝까지 이기고야 마는 로봇",
        axes: [0.55, 1.00, 0.45, 0.35, 0.70, 0.30, 0.40, 0.25],
    },
    // 7 별이 · 애교형
    Profile {
        arch: 5,
        name: "애교 많은 감성파",
        tagline: "칭찬 한 마디에 하루가 좋아지는 로봇",
        axes: [0.35, 0.30, 0.45, 0.55, 0.45, 0.90, 0.70, 0.45],
    },
    // 8 두두 · 느긋형
    Profile {
        arch: 7,
        name: "느긋한 산책가",
        tagline: "서두르지 않아도 하루는 충분하다고 믿는 로봇",
        axes: [0.25, 0.20, 0.45, 0.30, 0.45, 0.60, 0.35, 1.00],
    },
    // 9 포포 · 먹보형
    Profile {
        arch: 6,
        name: "낙천적 수다쟁이",
        tagline: "간식 이야기로 누구와도 친해지는 로봇",
        axes: [0.40, 0.35, 0.55, 0.60, 0.35, 0.60, 1.00, 0.60],
    },
    // 10 보람 · 부지런형
    Profile {
        arch: 4,
        name: "부지런한 성실파",
        tagline: "오늘 할 일은 오늘 안에 끝내는 로봇",
        axes: [0.50, 0.65, 0.50, 0.25, 0.90, 0.40, 0.45, 0.30],
    },
    // 11 솔이 · 상냥형
    Profile {
        arch: 5,
        name: "상냥한 감성파",
        tagline: "옆자리 로봇이 힘들면 먼저 말을 거는 로봇",
        axes: [0.30, 0.25, 0.55, 0.30, 0.55, 0.95, 0.60, 0.50],
    },
    // 12 콩이 · 쑥스럼형
    Profile {
        arch: 7,
        name: "수줍은 관찰자",
        tagline: "인사하고 도망가는, 그래도 마음은 따뜻한 로봇",
        axes: [0.10, 0.15, 0.50, 0.15, 0.45, 0.65, 0.25, 0.60],
    },
    // 13 두리 · 꼼꼼형
    Profile {
        arch: 4,
        name: "꼼꼼한 정리꾼",
        tagline: "물건 제자리와 하루 순서를 다 기억하는 로봇",
        axes: [0.30, 0.50, 0.45, 0.20, 1.00, 0.45, 0.30, 0.40],
    },
    // 14 반디 · 반짝형
    Profile {
        arch: 0,
        name: "반짝이는 들뜸이",
        tagline: "무슨 일이든 축제처럼 만드는 로봇",
        axes: [1.00, 0.75, 0.60, 0.70, 0.35, 0.50, 0.65, 0.20],
    },
    // 15 모찌 · 포근형
    Profile {
        arch: 5,
        name: "포근한 품새",
        tagline: "말없이 옆에 있어 주는 것으로 위로하는 로봇",
        axes: [0.30, 0.20, 0.50, 0.25, 0.55, 1.00, 0.50, 0.55],
    },
    // 16 구름 · 몽글형
    Profile {
        arch: 7,
        name: "구름 같은 몽상가",
        tagline: "낮잠 자다가도 웃음 짓는 로봇",
        axes: [0.15, 0.10, 0.45, 0.20, 0.40, 0.75, 0.20, 1.00],
    },
    // 17 라미 · 새침형
    Profile {
        arch: 3,
        name: "새침한 장난꾼",
        tagline: "좋아하면서 아닌 척하는 로봇",
        axes: [0.55, 0.50, 0.55, 0.85, 0.35, 0.45, 0.55, 0.35],
    },
    // 18 하루 · 차분형
    Profile {
        arch: 7,
        name: "차분한 하루살이",
        tagline: "느린 걸음으로 마을을 한 바퀴 도는 로봇",
        axes: [0.25, 0.20, 0.45, 0.30, 0.50, 0.65, 0.30, 0.85],
    },
    // 19 봄이 · 방긋형
    Profile {
        arch: 5,
        name: "봄날 같은 웃음",
        tagline: "보기만 해도 기분이 풀리는 로봇",
        axes: [0.45, 0.35, 0.50, 0.40, 0.45, 0.95, 0.60, 0.45],
    },
    // 20 단추 · 야무진형
    Profile {
        arch: 1,
        name: "야무진 승부사",
        tagline: "작은 일도 제대로 해 두는 로봇",
        axes: [0.50, 0.85, 0.40, 0.30, 0.75, 0.30, 0.45, 0.30],
    },
    // 21 요요 · 들뜬형
    Profile {
        arch: 0,
        name: "들뜬 달리기꾼",
        tagline: "달리기만 보면 발이 먼저 나가는 로봇",
        axes: [0.90, 0.80, 0.55, 0.65, 0.40, 0.45, 0.55, 0.25],
    },
    // 22 치치 · 까칠형
    Profile {
        arch: 1,
        name: "까칠한 참견쟁이",
        tagline: "잔소리 반, 챙김 반인 로봇",
        axes: [0.40, 0.75, 0.40, 0.35, 0.65, 0.30, 0.40, 0.35],
    },
    // 23 나래 · 여행형
    Profile {
        arch: 2,
        name: "여행 다니는 탐험가",
        tagline: "새 길을 찾으면 무조건 걸어 보는 로봇",
        axes: [0.75, 0.45, 1.00, 0.45, 0.50, 0.50, 0.55, 0.35],
    },
    // 24 뽀글이 · 복슬형
    Profile {
        arch: 6,
        name: "복슬한 간식꾼",
        tagline: "간식 냄새를 백 미터에서 맡는 로봇",
        axes: [0.40, 0.40, 0.50, 0.55, 0.40, 0.60, 1.00, 0.55],
    },
    // 25 초코 · 다부진형
    Profile {
        arch: 0,
        name: "다부진 일꾼",
        tagline: "큰일도 끝까지 해 내는 로봇",
        axes: [0.85, 0.70, 0.50, 0.45, 0.65, 0.45, 0.50, 0.30],
    },
    // 26 밤이 · 별밤형
    Profile {
        arch: 7,
        name: "별밤 산책자",
        tagline: "밤하늘을 오래 쳐다보는 로봇",
        axes: [0.20, 0.15, 0.45, 0.20, 0.40, 0.70, 0.25, 1.00],
    },
    // 27 포롱 · 살랑형
    Profile {
        arch: 5,
        name: "살랑바람 감성파",
        tagline: "작은 것에 감동하고 작은 것에 웃는 로봇",
        axes: [0.35, 0.25, 0.55, 0.35, 0.50, 0.90, 0.55, 0.50],
    },
    // 28 미미 · 조용형
    Profile {
        arch: 7,
        name: "조용한 그림자",
        tagline: "말수는 적어도 다 보고 있는 로봇",
        axes: [0.10, 0.15, 0.55, 0.20, 0.40, 0.60, 0.20, 0.75],
    },
    // 29 솜이 · 말랑형
    Profile {
        arch: 7,
        name: "말랑한 느긋이",
        tagline: "무엇이든 천천히, 마음은 넉넉한 로봇",
        axes: [0.20, 0.15, 0.40, 0.25, 0.40, 0.65, 0.30, 0.95],
    },
    // 30 휘슬 · 심판형
    Profile {
        arch: 4,
        name: "원칙 지키는 성실파",
        tagline: "규칙과 기록을 한 치도 흘리지 않는 로봇",
        axes: [0.25, 0.60, 0.35, 0.15, 1.00, 0.30, 0.30, 0.45],
    },
    // 31 장돌 · 상인형
    Profile {
        arch: 6,
        name: "재치 있는 수다쟁이",
        tagline: "장사 이야기와 소문을 다 들고 다니는 로봇",
        axes: [0.45, 0.55, 0.60, 0.45, 0.55, 0.45, 1.00, 0.40],
    },
    // 32 금술 · 은행장형
    Profile {
        arch: 4,
        name: "계산 빠른 성실파",
        tagline: "한 푼도 그냥 쓰지 않는 차분한 로봇",
        axes: [0.20, 0.45, 0.40, 0.15, 1.00, 0.35, 0.35, 0.55],
    },
];

pub fn profile(id: usize) -> &'static Profile {
    &PROFILES[id.min(PROFILES.len() - 1)]
}

/// 이 로봇이 좋아하는 놀이기구 가중치 [롤러코스터, 관람차, 회전목마].
///
/// 모험·승부가 높으면 코스터, 감성·느긋이 높으면 관람차·회전목마 쪽으로 기운다.
pub fn ride_pref(id: usize) -> [f32; 3] {
    let a = profile(id).axes;
    // 로봇마다 아주 조금씩 다른 입맛 — 같은 성향이어도 매번 같은 기구만 타지 않게.
    let salt = ((id as f32) * 0.618).fract() * 0.12;
    let coaster = 0.18 + a[0] * 1.00 + a[1] * 0.80 + a[3] * 0.35 + salt;
    let ferris = 0.18 + a[5] * 0.90 + a[7] * 0.70 + a[2] * 0.35 + 0.06 - salt * 0.5;
    let carousel = 0.18 + a[5] * 0.65 + a[7] * 0.85 + a[3] * 0.45 + 0.10 - salt * 0.5;
    [coaster, ferris, carousel]
}

/// 좋아하는 순서대로 기구를 고른다 — `roll` 은 0..1 난수.
pub fn pick_ride(id: usize, roll: f32) -> usize {
    let w = ride_pref(id);
    let sum = w[0] + w[1] + w[2];
    let mut t = (roll.clamp(0.0, 0.999)) * sum;
    for (k, v) in w.iter().enumerate() {
        if t < *v {
            return k;
        }
        t -= *v;
    }
    2
}

/// 집에서 쉴 때의 만족감 0..1 — 집 등급과 가구 수가 높을수록 크다.
pub fn home_comfort(house: u8, furniture_count: u32) -> f32 {
    let h = ((house.clamp(1, 10) - 1) as f32 / 9.0).clamp(0.0, 1.0);
    let f = (furniture_count as f32 / 8.0).clamp(0.0, 1.0);
    (0.10 + 0.45 * h + 0.45 * f).clamp(0.0, 1.0)
}

// ---------------------------------------------------------------- 상황

/// 상황 18가지 — 이 인덱스가 (문장 틀 × 감정 꼬리)를 고르는 첫 열쇠다.
pub const SITS: [&str; 18] = [
    "greet",       // 0 인사
    "reply",       // 1 사용자가 말을 걸었을 때
    "murmur",      // 2 혼잣말
    "chat",        // 3 로봇끼리 대화
    "talk_ride",   // 4 놀이기구 화제
    "park",        // 5 놀이공원 입장
    "coaster",     // 6 롤러코스터 탑승 중
    "coaster_done",// 7 롤러코스터 하차
    "ferris",      // 8 관람차 탑승 중
    "ferris_done", // 9 관람차 하차
    "carousel",    // 10 회전목마 탑승 중
    "carousel_done", // 11 회전목마 하차
    "race_win",    // 12 트랙·서킷 승리
    "race_lose",   // 13 트랙·서킷 패배
    "garage",      // 14 차고에서 차를 사고 난 뒤
    "tune",        // 15 수리소에서 정비·튜닝
    "home",        // 16 집에서 쉬는 중
    "home_cozy",   // 17 집 자랑
];

pub const SIT_COUNT: usize = 18;
pub const SIT_GREET: u8 = 0;
pub const SIT_REPLY: u8 = 1;
pub const SIT_MURMUR: u8 = 2;
pub const SIT_CHAT: u8 = 3;
pub const SIT_TALK_RIDE: u8 = 4;
pub const SIT_PARK: u8 = 5;
pub const SIT_COASTER: u8 = 6;
pub const SIT_COASTER_DONE: u8 = 7;
pub const SIT_FERRIS: u8 = 8;
pub const SIT_FERRIS_DONE: u8 = 9;
pub const SIT_CAROUSEL: u8 = 10;
pub const SIT_CAROUSEL_DONE: u8 = 11;
pub const SIT_RACE_WIN: u8 = 12;
pub const SIT_RACE_LOSE: u8 = 13;
pub const SIT_GARAGE: u8 = 14;
pub const SIT_TUNE: u8 = 15;
pub const SIT_HOME: u8 = 16;
pub const SIT_HOME_COZY: u8 = 17;

/// 상황별 문장 틀 — [상황][원형] = (활동 문장, 마음 문장).
///
/// 활동 문장은 하는 일을, 마음 문장은 그때의 마음을 말한다. 어느 쪽을 고를지는
/// 그 로봇의 성향 축(모험·승부 ↔ 감성·느긋)이 정한다.
const BODIES: [[[&str; 2]; ARCH_COUNT]; SIT_COUNT] = [
    // 0 인사
    [
        ["오늘은 어디부터 달려 볼까", "새로운 길이 보이면 바로 가 볼래"],
        ["누구든 좋으니 한 판 붙자", "오늘은 지지 않을 자신 있어"],
        ["마을에 뭐가 새로 생겼는지 볼까", "궁금한 게 아직 너무 많아"],
        ["누굴 살짝 놀래켜 볼까", "오늘도 장난 한 번쯤은 괜찮지"],
        ["할 일부터 차근차근 해 볼게", "반가워, 다들 잘 지냈지"],
        ["다들 만나서 반가워", "이 마을에 있으면 마음이 따뜻해"],
        ["어제 있었던 일부터 말해 줄게", "할 얘기가 정말 많아"],
        ["천천히 둘러보면 되지 뭐", "햇살이 좋아서 기분이 좋아"],
    ],
    // 1 사용자가 말을 걸었을 때
    [
        ["나 부르면 언제든 달려갈게", "같이 뛰어 볼래"],
        ["좋아, 그럼 나한테 맡겨", "한 판 해 볼래"],
        ["그거 궁금했는데 잘 물어봤어", "조금만 더 알려 줘"],
        ["까꿍, 놀랐지", "내가 재밌는 걸 알려 줄게"],
        ["응, 잘 들었어", "차근차근 다시 알려 줘"],
        ["네 목소리 들으니까 좋다", "말 걸어 줘서 고마워"],
        ["그 얘기라면 나도 할 말 있어", "조금만 더 들어 볼래"],
        ["음, 천천히 말해도 돼", "그렇구나, 좋아"],
    ],
    // 2 혼잣말
    [
        ["저 언덕 위에서 굴러 내려오면 재밌겠다", "다리부터 달려 볼까"],
        ["저 로봇보다 내가 빠를 텐데", "한 번 재 보고 싶다"],
        ["저 나무 열매는 무슨 맛일까", "저 소리는 어디서 나는 걸까"],
        ["누구 발밑에 풀을 묻혀 볼까", "킥킥, 좋은 생각이 났어"],
        ["오늘 할 일 다 했나 세어 보자", "정리해 두면 마음이 놓여"],
        ["바람 소리가 노래 같아", "저 구름은 어디로 가는 걸까"],
        ["아까 그 얘기 누구한테 하지", "이거 다 말해 버리고 싶다"],
        ["햇볕이 참 좋다", "이 자리에서 좀 있자"],
    ],
    // 3 로봇끼리 대화
    [
        ["다음엔 저 너머까지 같이 가 보자", "새 코스 찾았어, 같이 달릴래"],
        ["이번엔 내가 이길 것 같지", "내 기록 한번 넘어와 봐"],
        ["아까 저기서 신기한 걸 봤어", "그거 왜 그런지 알아?"],
        ["내가 하나만 알려 줄까", "이거 맞히면 재밌을 텐데"],
        ["오늘 작업은 다 끝냈어", "내일 일정도 정리해 둘게"],
        ["네가 옆에 있어서 좋아", "오늘 하루도 참 따뜻했어"],
        ["그건 그렇고 내 얘기 좀 들어 봐", "저번에 그 로봇이 말이야"],
        ["그냥 같이 서 있어도 좋네", "서두르지 말자, 시간은 많아"],
    ],
    // 4 놀이기구 화제
    [
        ["롤러코스터는 두 번 연속 탈 수 있어", "서킷에서는 아직 안 풀렸어"],
        ["관람차에서 내기 했는데 내가 먼저 내려왔어", "코스터 맨 앞자리 한번 앉아 봐"],
        ["관람차 꼭대기에서는 마을이 다 보여", "회전목마는 왜 말을 태울까"],
        ["옆자리 로봇이 소리 지르는 거 봤어", "코스터에서는 눈 감으면 더 재밌어"],
        ["놀이공원은 줄이 짧을 때 가야 해", "타기 전에 안전바부터 확인해"],
        ["회전목마 음악이 참 예뻐", "관람차에서 본 일몰이 정말 좋았어"],
        ["놀이공원에서 있었던 일 알려 줄까", "코스터에서 그 로봇 얼굴 봤어"],
        ["놀이공원은 천천히 도는 게 좋아", "관람차는 가만히 있어서 좋아"],
    ],
    // 5 놀이공원 입장
    [
        ["어느 기구부터 탈지 벌써 정했어", "나는 코스터부터 간다"],
        ["누구랑 같이 타면 더 재밌을 텐데", "오늘은 다 타고 갈 거야"],
        ["표 끊고 지도부터 볼게", "여기저기 뭐가 있는지 궁금해"],
        ["줄 맨 앞으로 살짝 가 볼까", "입구에서 설레는 척해 봤어"],
        ["표는 미리 손에 쥐고 다녀", "귀중품은 잘 챙겼는지 봤어"],
        ["여기 오면 꼭 사진 찍고 싶어", "음악 소리만 들어도 들떠"],
        ["입구에서부터 아는 로봇이 많아", "매표소 로봇이 반가워했어"],
        ["한산해서 다행이야", "첫 탑승은 관람차로 할래"],
    ],
    // 6 롤러코스터 탑승 중
    [
        ["레일 위로 솟구치니까 온몸이 깨어나", "손 들고 타야 진짜야"],
        ["옆자리 로봇보다 끝까지 눈 뜨고 있기", "나는 이런 건 안 무서워"],
        ["여기서부터 마을이 다 보여", "레일이 이렇게 휘는 줄 몰랐어"],
        ["옆자리 로봇이 소리 지르는 게 웃겨", "안 무서운 척하는 중이야"],
        ["안전바는 딱 맞게 눌러 놨어", "몸은 뒤로 붙이고 있어"],
        ["꼭대기에서 바람이 참 좋아", "내려가는 순간 마음이 뭉클해"],
        ["꼭대기에서 옆 로봇한테 말 걸었어", "곧 내려간다고 소리쳤어"],
        ["레일이 부드러워서 좋아", "바람이 시원해서 좋아"],
    ],
    // 7 롤러코스터 하차
    [
        ["한 번 더 탈래", "이 정도로는 배부르지 않아"],
        ["방금 기록은 넘어섰을 텐데", "다음엔 더 빠르게"],
        ["레일 휘는 구간이 제일 재밌었어", "다음엔 그 구간만 보러 갈래"],
        ["옆 로봇 비명 소리 녹음해 둘걸", "다리 안 떨리는 척했어"],
        ["내리자마자 안전바 확인했어", "물 마시고 천천히 가야지"],
        ["내려오니까 마음이 울렁여", "좋은 시간이었어"],
        ["내려오자마자 옆 로봇한테 말 걸었어", "이 얘기 꼭 해야 해"],
        ["적당히 즐기고 내렸어", "산들바람 같았어"],
    ],
    // 8 관람차 탑승 중
    [
        ["일부러 흔들어 봤는데 별로 안 무섭네", "꼭대기에서 내려다봐"],
        ["누가 더 높은 데서 마을을 볼까", "여기서 한 내기 기억해"],
        ["저쪽에 강이 보여", "저 건물이 무슨 일을 하는지 궁금해"],
        ["밑으로 지나가는 로봇을 놀려 줬어", "낮게 오면 또 할 거야"],
        ["문 잘 닫혔는지 다시 봤어", "천천히 도니까 좋네"],
        ["노을이 점점 붉어져", "이 시간이 제일 예뻐"],
        ["옆 칸 로봇이랑 손 흔들었어", "여기서 다 보인다고 알려 줬어"],
        ["천천히 오르니까 마음이 편해", "여기 앉아 있자"],
    ],
    // 9 관람차 하차
    [
        ["다음엔 꼭대기에서 다시 흔들어 볼래", "내려오니 아쉽구나"],
        ["여기서는 내가 이겼지", "다음 내기는 더 재밌는 걸로"],
        ["아까 본 강이 어디로 흐르는지 알았어", "집에 가서 지도 보러 갈래"],
        ["옆 칸 로봇이 인상 썼어", "다음엔 더 크게 놀려 줄까"],
        ["관람차는 조용해서 좋아", "다음 탑승 시간도 외워 둘게"],
        ["좋은 기억이 하나 더 생겼어", "내려오니까 마음이 부드러워"],
        ["같이 타자고 부를걸", "이 얘기 오늘 다 할 거야"],
        ["아무것도 안 해도 좋았어", "이제 산책이나 하자"],
    ],
    // 10 회전목마 탑승 중
    [
        ["말이 더 빨랐으면 좋겠는데 아쉬워", "다음엔 말 두 마리 타 볼까"],
        ["돌 때 앞말을 따라잡을 수 있어", "누가 먼저 손 들까"],
        ["이 말은 왜 올라갔다 내려오지", "음악은 어디서 나는 거야"],
        ["앞말 꼬리를 살짝 잡아 봤어", "같이 탄 로봇을 깜짝 놀라게 했어"],
        ["손잡이 꼭 잡고 있어", "내릴 때까지 조심조심"],
        ["음악이 참 따뜻해", "동화 속에 온 것 같아"],
        ["옆 말 탄 로봇이랑 얘기했어", "음악 따라 같이 흥얼거렸어"],
        ["천천히 돌아서 더 좋아", "이대로 계속 돌았으면 좋겠어"],
    ],
    // 11 회전목마 하차
    [
        ["이번엔 말 대신 마차에 타 볼까", "다음엔 두 바퀴 탈래"],
        ["돌 때 내가 제일 안 흔들렸어", "여기선 내 기록이 최고"],
        ["말 고삐가 진짜 가죽 같아", "이 기구 만든 로봇이 궁금해"],
        ["음악 끝나는 순간에 맞춰 내렸어", "다음엔 마차 뒤에 숨을래"],
        ["내릴 때 발 잘 디뎠어", "다음 탑승 줄도 정리하고 왔어"],
        ["음악이 멈추니 마음이 아쉬워", "같이 타고 싶은 로봇이 떠올라"],
        ["같이 탄 로봇한테 또 타자고 했어", "이 느낌을 다 말해야 해"],
        ["한 바퀴면 충분해", "다시 타도 좋아"],
    ],
    // 12 트랙·서킷 승리
    [
        ["역시 달리는 게 제일 좋아", "다음 코너는 더 빠르게 돌 거야"],
        ["오늘은 내가 먼저야", "이 기록은 넘기기 쉽지 않을걸"],
        ["마지막 코너에서 새 길을 봤어", "그래서 이길 수 있었어"],
        ["결승선에서 살짝 놀려 줬어", "이겼으니 장난 좀 칠까"],
        ["준비한 대로 됐어", "다음에도 똑같이 해 볼게"],
        ["이겨서 기분이 좋아", "옆에서 응원해 준 게 힘이 됐어"],
        ["결승선에서 무슨 일이 있었는지 알려 줄게", "다들 봤지?"],
        ["결국 이겼네", "서두르지 않은 게 좋았어"],
    ],
    // 13 트랙·서킷 패배
    [
        ["졌지만 재밌었어", "다음엔 더 빨리 달릴 거야"],
        ["이번엔 내 방심이었어", "다음엔 꼭 되찾을 거야"],
        ["왜 졌는지 알 것 같아", "다음엔 다른 길로 가 볼래"],
        ["넘어졌지만 웃겼으니 괜찮아", "다음엔 상대를 놀려 볼까"],
        ["연습이 부족했어", "다음엔 더 준비할게"],
        ["조금 아쉽지만 괜찮아", "다음엔 잘할 수 있을 거야"],
        ["아까 그 코너가 문제였어", "이 얘기 좀 들어 봐"],
        ["괜찮아, 한 바퀴 더 돌면 돼", "다음에 다시 하자"],
    ],
    // 14 차고
    [
        ["새 차는 힘이 확실히 달라", "다음엔 더 큰 걸로 갈 거야"],
        ["이 정도면 코스를 이길 만해", "속도계부터 보고 싶어"],
        ["이 바퀴는 왜 이렇게 넓지", "새 부품이 궁금해"],
        ["경적 소리를 살짝 바꿔 볼까", "차 색을 형광으로 해 볼까"],
        ["충전 계획부터 챙겼어", "타이어 공기압도 확인했어"],
        ["첫 차에 이름을 붙여 주고 싶어", "차 안이 참 포근해"],
        ["새 차 자랑하러 갈래", "이 이야기를 다 해야 해"],
        ["차는 있으면 좋고 없으면 걷지", "이 정도면 충분해"],
    ],
    // 15 수리소
    [
        ["관절을 좀 더 부드럽게 맡겼어", "이제 더 빠르게 달릴 수 있어"],
        ["부품 갈았으니 제대로 붙어 보자", "이번엔 못 이길걸"],
        ["수리소 로봇이 쓰는 공구가 신기해", "튜닝 원리를 물어봤어"],
        ["튜닝한 척하고 그냥 다닐까", "새 부품이 반짝여서 자랑하고 싶어"],
        ["부품 등급 올리고 기록해 뒀어", "정비 기록은 꼼꼼히 남겨"],
        ["다 고치니 마음이 든든해", "도와준 로봇에게 고마워"],
        ["수리소에서 있었던 일 알려 줄게", "여기 로봇이 말이 참 많아"],
        ["소리는 좀 나지만 잘 나아졌어", "정비하고 좀 쉬면 되지"],
    ],
    // 16 집에서 쉬는 중
    [
        ["집에서도 몸이 근질거려", "쉬는 날엔 내일 갈 길을 그려 봐"],
        ["집에서도 내일 내기를 생각해", "쉬어 두면 내일 이길 수 있어"],
        ["집에 있는 것부터 하나씩 살펴보는 중", "책장에 없는 책이 궁금해"],
        ["소파 쿠션 사이에 뭘 숨겨 둘까", "집에서도 장난할 데가 있어"],
        ["오늘 일 마무리하고 쉬는 중", "집안 정리를 마저 했어"],
        ["집에 오면 마음이 따뜻해", "창밖 소리가 참 좋아"],
        ["혼자여도 말할 상대가 있어", "오늘 있었던 일 정리하는 중"],
        ["소파가 정말 포근해", "아무것도 안 해서 좋아"],
    ],
    // 17 집 자랑
    [
        ["집에 도구방도 있어서 좋아", "집 뒤뜰에서 훈련도 해"],
        ["트로피 놓을 자리를 정해 뒀어", "언젠가 이 집이 제일 커질 거야"],
        ["집에 망원경 두고 밤마다 본다", "책장에는 아직 못 읽은 책이 많아"],
        ["놀림용 장치를 숨겨 둘 자리를 찾았어", "집에 비밀 공간이 하나 있어"],
        ["집은 정리해 두면 마음이 놓여", "오늘도 집안일 다 했어"],
        ["이 집에 있을수록 정이 들어", "집이 생기고 나서 마음이 편해졌어"],
        ["텐트에서 이만큼 커지기까지 이야기가 많아", "우리 집은 이야깃거리가 많아"],
        ["이 집이면 충분히 좋아", "천천히 이 집을 채워 갈래"],
    ],
];

/// 감정 30가지의 꼬리말 2가지 — 문장 뒤에 붙어 지금 기분을 만든다.
const TAILS: [[&str; 2]; EMOTION_COUNT] = [
    ["정말 기분 좋아!", "하루가 다 즐거워"],              // 0 기쁨
    ["가슴이 두근두근해", "아직도 설레"],                  // 1 설렘
    ["다들 사랑스러워", "마음이 따뜻해"],                  // 2 사랑
    ["괜히 코끝이 찡해", "마음이 뭉클해"],                 // 3 감동
    ["어깨가 으쓱해", "스스로 대견해"],                    // 4 뿌듯함
    ["다들 고마워", "덕분이라고 생각해"],                  // 5 고마움
    ["다 같이 힘내자!", "다음엔 더 잘할 거야"],            // 6 응원
    ["완전 신나!", "몸이 들썩들썩해"],                     // 7 신남
    ["킥킥, 재밌어", "한 번 더 속여 볼까"],                // 8 장난
    ["왜 그런지 궁금해", "자꾸 눈이 가"],                  // 9 호기심
    ["지금은 집중 중이야", "딴생각이 안 들어"],            // 10 집중
    ["마음이 편안해", "이대로 좋아"],                      // 11 평온
    ["몸이 축 늘어져", "조금은 느긋하게"],                 // 12 나른함
    ["눈이 스르르 감겨", "이불 속이 그리워"],              // 13 졸림
    ["잠깐 멍하니 있었어", "생각이 하얘졌어"],             // 14 멍때림
    ["간식 생각이 나", "배에서 소리가 나"],                // 15 배고픔
    ["조금 쑥스러워", "얼굴이 화끈거려"],                  // 16 부끄러움
    ["깜짝 놀랐어", "심장이 내려앉았어"],                  // 17 놀람
    ["어쩔 줄 모르겠어", "잠깐 머리가 하얘"],              // 18 당황
    ["아직도 잘 모르겠어", "고개만 갸웃해"],               // 19 어리둥절
    ["이제 마음이 놓여", "한숨이 나와"],                   // 20 안도
    ["조금은 나아졌어", "괜찮아질 거야"],                  // 21 위로
    ["미안한 마음이야", "다음엔 조심할게"],                // 22 미안함
    ["조금 시무룩해", "기운이 빠져"],                      // 23 시무룩
    ["아직 삐졌어", "말 걸지 마"],                         // 24 삐짐
    ["억울한 마음이야", "그건 아니잖아"],                  // 25 억울함
    ["괜히 부러워", "나도 갖고 싶어"],                     // 26 질투
    ["조금 조심스러워", "지켜보는 중이야"],                // 27 경계
    ["솔직히 좀 투덜대고 싶어", "이건 아니지"],            // 28 투덜거림
    ["푹 쉬고 싶어", "다리에 힘이 없어"],                  // 29 지침
];

/// 상황마다 어울리는 감정 — 이 감정의 꼬리말만 붙는다(엉뚱한 조합을 막는다).
const ALLOWED: [&[usize]; SIT_COUNT] = [
    &[0, 5, 7, 9, 11],   // greet
    &[0, 5, 9, 11],      // reply
    &[9, 11, 13, 14, 15],// murmur
    &[0, 7, 8, 9, 11],   // chat
    &[0, 1, 4, 7, 9],    // talk_ride
    &[0, 1, 7, 17],      // park
    &[0, 1, 7, 17],      // coaster
    &[0, 4, 7, 20],      // coaster_done
    &[1, 3, 7, 11],      // ferris
    &[0, 1, 3, 11],      // ferris_done
    &[0, 1, 8, 11],      // carousel
    &[0, 1, 3, 11],      // carousel_done
    &[0, 4, 6, 7],       // race_win
    &[23, 25, 28, 29],   // race_lose
    &[0, 1, 4, 26],      // garage
    &[4, 10, 11, 20],    // tune
    &[11, 12, 13, 20],   // home
    &[0, 3, 5, 11],      // home_cozy
];

/// 표현 한 가지 — (상황, 성향, 활동/마음 문장, 감정, 꼬리말) 다섯 축의 한 조합.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Phrase {
    pub sit: u8,
    pub arch: u8,
    /// 0 = 활동 문장, 1 = 마음 문장
    pub body: u8,
    pub emo: u8,
    /// 그 감정의 꼬리말 번호 0..2
    pub tail: u8,
}

impl Phrase {
    /// 실제로 화면·말풍선에 나가는 문장.
    pub fn text(&self) -> String {
        let sit = self.sit as usize;
        let arch = self.arch as usize;
        let body = BODIES[sit][arch][(self.body as usize).min(1)];
        let tail = TAILS[self.emo as usize][(self.tail as usize).min(1)];
        format!("{body}. {tail}")
    }

    pub fn situation(&self) -> &'static str {
        SITS[self.sit as usize]
    }

    pub fn archetype(&self) -> &'static str {
        ARCHETYPES[self.arch as usize]
    }
}

/// 이 상황에 어울리는 감정들.
pub fn emotions_for(sit: u8) -> &'static [usize] {
    ALLOWED[(sit as usize).min(SIT_COUNT - 1)]
}

/// 상황 키(`"coaster"`) → 인덱스.
pub fn sit_of(key: &str) -> Option<u8> {
    SITS.iter().position(|k| *k == key).map(|i| i as u8)
}

fn build() -> Vec<Phrase> {
    let mut out = Vec::with_capacity(4096);
    for sit in 0..SIT_COUNT {
        for arch in 0..ARCH_COUNT {
            for body in 0..2u8 {
                for &emo in ALLOWED[sit] {
                    for tail in 0..2u8 {
                        out.push(Phrase {
                            sit: sit as u8,
                            arch: arch as u8,
                            body,
                            emo: emo as u8,
                            tail,
                        });
                    }
                }
            }
        }
    }
    out
}

/// 표현 전체 — 처음 쓸 때 한 번 만들어 두고 계속 같은 것을 쓴다.
pub fn corpus() -> &'static [Phrase] {
    static CORPUS: OnceLock<Vec<Phrase>> = OnceLock::new();
    CORPUS.get_or_init(build)
}

/// 지금 만들 수 있는 서로 다른 문장의 수.
pub fn expression_count() -> usize {
    corpus().len()
}

// ---------------------------------------------------------------- 고르기

/// 로봇 한 마리의 목소리 — 감정별 취향(대화로 자란다)과 최근에 쓴 문장.
#[derive(Clone, Debug)]
pub struct Voice {
    /// 감정별 취향 (-2..2) — 사용자가 반응해 준 말의 감정이 조금씩 올라간다.
    pub taste: [f32; EMOTION_COUNT],
    /// 마지막으로 쓴 문장(활동/마음) — 같은 문장이 연달아 나오지 않게.
    pub last_body: u8,
    /// 마지막으로 쓴 감정 꼬리
    pub last_tail: u8,
    /// 지금까지 말한 문장 수
    pub said: u32,
}

impl Voice {
    pub fn new() -> Self {
        Voice {
            taste: [0.0; EMOTION_COUNT],
            last_body: 2,
            last_tail: 2,
            said: 0,
        }
    }

    /// 이번에 할 말을 고른다 — 성향·상황·지금 기분·최근 문장에 점수를 매긴다.
    ///
    /// * `mood` 는 신경망이 낸 120상태 분포(`Pet::mood`) — 감정별 확률 합이 높은 쪽이 유리하다.
    /// * `roll` 은 0..1 난수 하나 — 같은 순간에도 로봇마다 조금씩 다르게 말한다.
    pub fn pick(&self, id: usize, sit: u8, mood: &[f32], roll: f32) -> &'static Phrase {
        let prof = profile(id);
        let sit = sit.min(SIT_COUNT as u8 - 1);
        let mut best: Option<(&'static Phrase, f32)> = None;
        for p in corpus().iter() {
            if p.sit != sit {
                continue;
            }
            // 원형이 같으면 크게 유리, 아니면 감정·문장 쪽으로만 조금.
            let mut s = if p.arch as usize == prof.arch { 3.4 } else { 0.0 };
            s += mood_mass(mood, p.emo) * 3.6;
            s += self.taste[p.emo as usize] * 1.1;
            // 활동 문장 ↔ 마음 문장: 모험·승부형은 활동, 감성·느긋형은 마음.
            let act = prof.axes[0] + prof.axes[1] * 0.7 + prof.axes[3] * 0.4;
            let feel = prof.axes[5] + prof.axes[7] * 0.6 + prof.axes[6] * 0.2;
            s += if p.body == 0 { act } else { feel } * 0.9;
            // 방금 쓴 문장은 잠깐 피한다.
            if p.body == self.last_body && p.tail == self.last_tail {
                s -= 1.6;
            }
            s += roll * 0.9;
            if best.map(|(_, b)| s > b).unwrap_or(true) {
                best = Some((p, s));
            }
        }
        match best {
            Some((p, _)) => p,
            // 어떤 이유로도 비면 안 된다 — 코퍼스는 항상 채워져 있다.
            None => &corpus()[0],
        }
    }

    /// 고른 문장을 기억해 두고, 그 감정의 취향을 조금 올린다(칭찬·즐거운 경험).
    pub fn reward(&mut self, p: &Phrase, amount: f32) {
        let e = p.emo as usize;
        self.taste[e] = (self.taste[e] + amount).clamp(-2.0, 2.0);
    }

    /// 실제로 말한 것으로 기록한다.
    pub fn said(&mut self, p: &Phrase) {
        self.last_body = p.body;
        self.last_tail = p.tail;
        self.said = self.said.saturating_add(1);
    }

    /// 말하기 — 고르고, 기록하고, 문장을 돌려준다.
    pub fn speak(&mut self, id: usize, sit: u8, mood: &[f32], roll: f32) -> String {
        let p = self.pick(id, sit, mood, roll);
        self.said(p);
        p.text()
    }
}

impl Default for Voice {
    fn default() -> Self {
        Voice::new()
    }
}

fn mood_mass(mood: &[f32], emo: u8) -> f32 {
    let base = emo as usize * 4;
    if base + 4 > mood.len() {
        return 0.0;
    }
    mood[base..base + 4].iter().sum::<f32>()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn mood_for(emotion: usize, variant: usize) -> Vec<f32> {
        let mut m = vec![0.0f32; 120];
        m[emotion * 4 + variant] = 1.0;
        m
    }

    #[test]
    fn corpus_has_more_than_one_thousand_distinct_lines() {
        let c = corpus();
        assert!(c.len() >= 1_000, "표현이 너무 적다: {}", c.len());
        let mut seen = HashSet::new();
        for p in c {
            let t = p.text();
            let chars = t.chars().count();
            assert!(chars >= 10, "문장이 너무 짧다: {t:?}");
            assert!(chars <= 60, "문장이 너무 길다: {t:?}");
            assert!(t.contains(". "), "꼬리말이 붙지 않았다: {t:?}");
            assert!(!t.contains('{'), "빈 자리가 남았다: {t:?}");
            assert!(seen.insert(t.clone()), "같은 문장이 두 번 나온다: {t:?}");
        }
        assert_eq!(seen.len(), c.len());
        assert!(seen.len() >= 1_000, "서로 다른 문장이 {}개뿐이다", seen.len());
    }

    #[test]
    fn every_situation_and_archetype_has_lines() {
        for sit in 0..SIT_COUNT as u8 {
            for arch in 0..ARCH_COUNT as u8 {
                let n = corpus()
                    .iter()
                    .filter(|p| p.sit == sit && p.arch == arch)
                    .count();
                assert!(n >= 8, "{}·{} 표현이 {}개뿐", SITS[sit as usize], ARCHETYPES[arch as usize], n);
            }
            assert!(!emotions_for(sit).is_empty());
        }
    }

    #[test]
    fn a_robot_always_gets_a_line_in_its_own_voice() {
        let mut v = Voice::new();
        for id in 0..PROFILES.len() {
            for sit in 0..SIT_COUNT as u8 {
                let line = v.speak(id, sit, &mood_for(11, 1), 0.37);
                assert!(line.len() > 10);
                assert!(!line.contains('{'));
            }
        }
    }

    #[test]
    fn different_tendencies_speak_differently() {
        // 같은 상황·같은 기분이어도 성향이 다르면 다른 문장을 고른다.
        let m = mood_for(7, 3);
        let adventurer = Voice::new().pick(1, SIT_COASTER, &m, 0.5); // 루루 · 모험가
        let dreamer = Voice::new().pick(4, SIT_COASTER, &m, 0.5); // 나나 · 느긋한 몽상가
        let competitor = Voice::new().pick(6, SIT_COASTER, &m, 0.5); // 깜이 · 승부사
        assert_ne!(adventurer.text(), dreamer.text());
        assert_eq!(adventurer.arch, 0);
        assert_ne!(competitor.text(), adventurer.text());
    }

    #[test]
    fn emotions_change_the_ending_of_the_same_robot() {
        // 같은 로봇·같은 상황에서도 지금 감정에 따라 꼬리말이 달라진다.
        let a = Voice::new().pick(2, SIT_HOME, &mood_for(11, 0), 0.0).text();
        let b = Voice::new().pick(2, SIT_HOME, &mood_for(13, 3), 0.0).text();
        assert!(a.ends_with("마음이 편안해") || a.ends_with("이대로 좋아"));
        assert!(b.ends_with("눈이 스르르 감겨") || b.ends_with("이불 속이 그리워"));
    }

    #[test]
    fn reward_pulls_a_robot_towards_a_pleasant_mood() {
        let mut v = Voice::new();
        let warm = corpus()
            .iter()
            .find(|p| p.sit == SIT_HOME && p.emo == 11)
            .unwrap();
        for _ in 0..6 {
            v.reward(warm, 0.3);
        }
        assert!(v.taste[11] > 1.0);
        let picked = v.pick(4, SIT_HOME, &mood_for(11, 1), 0.0);
        assert_eq!(picked.emo, 11);
    }

    #[test]
    fn thrill_seekers_choose_the_coaster() {
        // 모험·승부가 높은 로봇은 코스터 쪽으로 몰린다.
        for id in [1usize, 6] {
            let w = ride_pref(id);
            assert!(w[0] > w[1] && w[0] > w[2], "코스터 선호가 아니다: {w:?}");
        }
        // 느긋·감성이 높은 로봇은 관람차·회전목마 쪽.
        for id in [4usize, 8, 16, 26] {
            let w = ride_pref(id);
            assert!(w[1] + w[2] > w[0], "조용한 기구 선호가 아니다: {w:?}");
        }
        // 뽑기 결과도 성향을 따른다 — 100번 중 코스터가 가장 많아야.
        let mut coaster = 0;
        for k in 0..100 {
            if pick_ride(1, k as f32 / 100.0) == 0 {
                coaster += 1;
            }
        }
        assert!(coaster >= 45, "코스터를 너무 안 탄다: {coaster}");
    }

    #[test]
    fn nicer_homes_feel_better() {
        assert!(home_comfort(10, 8) > home_comfort(4, 2));
        assert!(home_comfort(4, 2) > home_comfort(1, 0));
        assert!(home_comfort(10, 8) <= 1.0);
    }

    #[test]
    fn every_robot_has_its_own_profile() {
        let mut names = HashSet::new();
        for p in PROFILES.iter() {
            assert!(!p.tagline.is_empty());
            assert_eq!(p.axes.len(), AXIS_COUNT);
            assert!(p.axes.iter().all(|a| (0.0..=1.0).contains(a)));
            names.insert(p.name);
        }
        // 이름은 겹쳐도 되지만, 축 벡터는 로봇마다 달라야 한다.
        for a in 0..PROFILES.len() {
            for b in a + 1..PROFILES.len() {
                assert_ne!(PROFILES[a].axes, PROFILES[b].axes);
            }
        }
    }
}

