//! 로봇 성격 — MoE 전문가 6명과 학생 로봇 15명.
//!
//! 전문가 하나 = 반응하는 "말투" 하나다. 같은 말을 들어도
//! * 다정 전문가는 속상한 말에 **위로**를,
//! * 활발 전문가는 좋은 말에 **신남**을, 강도는 한 단계 더 세게,
//! * 호기심 전문가는 놀라운 말에 **호기심**을,
//! * 소심 전문가는 혼나는 말에 **미안함**, 칭찬에 **부끄러움**을,
//! * 느긋 전문가는 무슨 말이든 한 단계 약하게, 들뜬 말엔 그냥 **기쁨**을,
//! * 깐깐 전문가는 장난에 **투덜거림**, 들뜬 말에 **집중**을 낸다.
//!
//! 로봇은 전문가 몇 명을 섞은 성격(mix)을 갖는다. 라우터는 "문장 내용 + 성격"으로
//! 6명 중 2명만 불러 계산한다. 로봇이 가르침을 받으면 자기 성격 쪽 기울기(learned)도 바뀐다.

use crate::model::EXPERTS;
use crate::states::{EMOTION_COUNT, VARIANT_COUNT};
use crate::teacher;

pub const STYLE_NAMES: [&str; EXPERTS] = ["다정", "활발", "호기심", "소심", "느긋", "깐깐"];
pub const STYLE_KEYS: [&str; EXPERTS] = ["caring", "lively", "curious", "timid", "easygoing", "strict"];

/// 성격 전문가가 (감정, 강도)를 어떻게 바꿔 받아들이는지
pub fn style_shift(style: usize, emotion: usize, variant: usize) -> (usize, usize) {
    let up = |v: usize| (v + 1).min(VARIANT_COUNT - 1);
    let down = |v: usize| v.saturating_sub(1);
    match style {
        // 다정: 속상한 말엔 위로, 좋은 일엔 고마움
        0 => match emotion {
            23 | 29 | 25 | 18 | 26 => (21, variant),
            24 | 28 => (22, variant),
            0 | 4 => (5, variant),
            _ => (emotion, variant),
        },
        // 활발: 좋은 일은 신남(더 세게), 가라앉으면 응원, 집중하라면 투덜
        1 => match emotion {
            0 | 4 | 6 | 1 | 5 => (7, up(variant)),
            23 | 21 => (6, up(variant)),
            10 => (28, variant),
            e if e <= 9 => (e, up(variant)),
            e => (e, variant),
        },
        // 호기심: 놀랍거나 낯선 말엔 호기심
        2 => match emotion {
            17 | 19 | 14 | 10 | 18 | 1 | 27 => (9, variant),
            _ => (emotion, variant),
        },
        // 소심: 혼나면 미안함, 칭찬엔 부끄러움, 놀라면 당황(더 세게)
        3 => {
            let e = match emotion {
                17 | 27 => 18,
                24 | 28 | 10 => 22,
                4 | 2 | 5 => 16,
                _ => emotion,
            };
            if matches!(e, 16..=18 | 22..=29) {
                (e, up(variant))
            } else {
                (e, variant)
            }
        }
        // 느긋: 무엇이든 한 단계 약하게, 들뜸은 기쁨으로, 속상함은 평온으로
        4 => {
            let e = match emotion {
                7 | 8 => 0,
                17 | 18 => 19,
                29 | 10 => 12,
                23 | 22 | 28 => 11,
                _ => emotion,
            };
            (e, down(variant))
        }
        // 깐깐: 장난·들뜸엔 집중하라고, 안 좋은 소식엔 투덜
        _ => match emotion {
            8 | 24 | 23 | 25 => (28, variant),
            7 | 19 | 14 | 1 => (10, variant),
            0 => (4, variant),
            _ => (emotion, variant),
        },
    }
}

/// 성격(mix)에 맞춘 정답 분포 — 원래 정답 35% + 성격대로 바꾼 정답 65%.
/// (성격 쪽이 더 무거워야 "감정 자체"가 성격대로 바뀐다.)
pub fn style_target(mix: &[f32; EXPERTS], emotion: usize, variant: usize) -> [f32; crate::model::OUT] {
    let base = teacher::target(emotion, variant);
    let total: f32 = mix.iter().sum();
    if total <= 0.0 {
        return base;
    }
    let mut out = [0.0f32; crate::model::OUT];
    for (s, &m) in mix.iter().enumerate() {
        if m <= 0.0 {
            continue;
        }
        let (e2, v2) = style_shift(s, emotion, variant);
        let styled = teacher::target(e2.min(EMOTION_COUNT - 1), v2);
        let w = m / total;
        for i in 0..out.len() {
            out[i] += w * (0.35 * base[i] + 0.65 * styled[i]);
        }
    }
    out
}

#[derive(Clone, Debug)]
pub struct Persona {
    pub name: &'static str,
    pub trait_name: &'static str,
    /// 전문가 6명을 섞은 비율(합 1)
    pub mix: [f32; EXPERTS],
    /// 가르침·교감으로 생긴 추가 기울기
    pub learned: [f32; EXPERTS],
}

impl Persona {
    /// 라우터에 더할 성격 기울기: 비율 1 → +3, 0 → −3
    pub fn bias(&self) -> [f32; EXPERTS] {
        let mut b = [0.0f32; EXPERTS];
        for e in 0..EXPERTS {
            b[e] = 6.0 * self.mix[e] - 3.0 + self.learned[e];
        }
        b
    }

    /// 다른 로봇에게서 조금 배운다(교감). rate 0~1
    pub fn absorb(&mut self, other: &Persona, rate: f32) {
        let rate = rate.clamp(0.0, 1.0);
        let mine = self.bias();
        let theirs = other.bias();
        for e in 0..EXPERTS {
            self.learned[e] += rate * 0.25 * (theirs[e] - mine[e]);
            self.learned[e] = self.learned[e].clamp(-3.0, 3.0);
        }
    }

    /// 가장 큰 성격 전문가
    pub fn main_style(&self) -> usize {
        let b = self.bias();
        (0..EXPERTS).max_by(|a, c| b[*a].partial_cmp(&b[*c]).unwrap()).unwrap()
    }
}

const fn mix(a: [f32; EXPERTS]) -> [f32; EXPERTS] {
    a
}

/// 학생 로봇 33명 — 펫 마을과 같은 이름·성격(주민 30 + 심판·상인·은행장)
pub fn roster() -> Vec<Persona> {
    let p = |name, trait_name, m: [f32; EXPERTS]| Persona { name, trait_name, mix: m, learned: [0.0; EXPERTS] };
    vec![
        p("모모", "다정형", mix([1.0, 0.0, 0.0, 0.0, 0.0, 0.0])),
        p("루루", "활발형", mix([0.0, 1.0, 0.0, 0.0, 0.0, 0.0])),
        p("코코", "호기심형", mix([0.0, 0.0, 1.0, 0.0, 0.0, 0.0])),
        p("보리", "소심형", mix([0.0, 0.0, 0.0, 1.0, 0.0, 0.0])),
        p("나나", "잠꾸러기", mix([0.0, 0.0, 0.0, 0.0, 1.0, 0.0])),
        p("토토", "장난형", mix([0.0, 0.6, 0.4, 0.0, 0.0, 0.0])),
        p("깜이", "깐깐형", mix([0.0, 0.0, 0.0, 0.0, 0.0, 1.0])),
        p("별이", "애교형", mix([0.7, 0.3, 0.0, 0.0, 0.0, 0.0])),
        p("두두", "느긋형", mix([0.0, 0.0, 0.0, 0.0, 1.0, 0.0])),
        p("포포", "먹보형", mix([0.0, 0.5, 0.0, 0.0, 0.5, 0.0])),
        // ---- 주민 10·11: 보람·솔이
        p("보람", "부지런형", mix([0.5, 0.0, 0.0, 0.0, 0.0, 0.5])),
        p("솔이", "상냥형", mix([0.6, 0.0, 0.0, 0.4, 0.0, 0.0])),
        // ---- 주민 12~29: v4.1.0 새로 들어온 열여덞
        p("콩이", "쑥스럼형", mix([0.2, 0.0, 0.0, 0.8, 0.0, 0.0])),
        p("두리", "꼼꼼형", mix([0.0, 0.2, 0.2, 0.0, 0.0, 0.6])),
        p("반디", "반짝형", mix([0.0, 1.0, 0.0, 0.0, 0.0, 0.0])),
        p("모찌", "포근형", mix([1.0, 0.0, 0.0, 0.0, 0.0, 0.0])),
        p("구름", "몽글형", mix([0.0, 0.0, 0.0, 0.0, 1.0, 0.0])),
        p("라미", "새침형", mix([0.0, 0.6, 0.4, 0.0, 0.0, 0.0])),
        p("하루", "차분형", mix([0.0, 0.0, 0.0, 0.0, 1.0, 0.0])),
        p("봄이", "방긋형", mix([0.8, 0.2, 0.0, 0.0, 0.0, 0.0])),
        p("단추", "야무진형", mix([0.0, 0.0, 0.0, 0.0, 0.0, 1.0])),
        p("요요", "들뜬형", mix([0.0, 1.0, 0.0, 0.0, 0.0, 0.0])),
        p("치치", "까칠형", mix([0.0, 0.2, 0.0, 0.0, 0.0, 0.8])),
        p("나래", "여행형", mix([0.0, 0.2, 0.8, 0.0, 0.0, 0.0])),
        p("뽀글이", "복슬형", mix([0.0, 0.4, 0.0, 0.0, 0.6, 0.0])),
        p("초코", "다부진형", mix([0.0, 0.7, 0.0, 0.0, 0.0, 0.3])),
        p("밤이", "별밤형", mix([0.0, 0.0, 0.0, 0.0, 1.0, 0.0])),
        p("포롱", "살랑형", mix([0.7, 0.0, 0.0, 0.3, 0.0, 0.0])),
        p("미미", "조용형", mix([0.1, 0.0, 0.0, 0.9, 0.0, 0.0])),
        p("솜이", "말랑형", mix([0.0, 0.0, 0.0, 0.0, 1.0, 0.0])),
        // ---- 역할 로봇: 심판·상인·은행장
        p("휘슬", "심판형", mix([0.0, 0.3, 0.0, 0.0, 0.0, 0.7])),
        p("장돌", "상인형", mix([0.0, 0.5, 0.5, 0.0, 0.0, 0.0])),
        p("금술", "은행장형", mix([0.0, 0.0, 0.0, 0.0, 0.4, 0.6])),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roster_mixes_sum_to_one() {
        let r = roster();
        assert_eq!(r.len(), 33);
        for p in &r {
            let s: f32 = p.mix.iter().sum();
            assert!((s - 1.0).abs() < 1e-5, "{}", p.name);
        }
    }

    #[test]
    fn styles_change_reactions_differently() {
        // 시무룩한 말: 다정은 위로, 깐깐은 투덜, 활발은 응원
        assert_eq!(style_shift(0, 23, 1).0, 21);
        assert_eq!(style_shift(5, 23, 1).0, 28);
        assert_eq!(style_shift(1, 23, 1).0, 6);
        // 느긋은 강도를 낮춘다
        assert_eq!(style_shift(4, 0, 2), (0, 1));
        // 소심은 칭찬에 부끄러움
        assert_eq!(style_shift(3, 4, 1).0, 16);
    }

    #[test]
    fn style_target_is_a_distribution() {
        let r = roster();
        for p in &r {
            let t = style_target(&p.mix, 23, 1);
            assert!((t.iter().sum::<f32>() - 1.0).abs() < 1e-4);
        }
    }

    #[test]
    fn absorb_moves_toward_other() {
        let r = roster();
        let mut a = r[0].clone();
        let before = a.bias()[1];
        a.absorb(&r[1], 1.0);
        assert!(a.bias()[1] > before);
    }
}
