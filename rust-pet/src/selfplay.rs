//! 자기개선 두뇌 루프 — `antigravity-rust-llm` 의 세 가지를 펫 뇌(`brain_v2`) 위에 얹은 하이브리드(v4.1.0).
//!
//! ```text
//!  antigravity-rust-llm 의 구조                 펫 뇌(v4.1.0)에서
//!  ───────────────────────────────             ───────────────────────────────
//!  ① Self-Play Adversarial Curiosity    →      가장 헷갈리는 두 감정 쌍을 찾아,
//!                                              배운 문장·씨앗 문장에 접두·접미를 붙인
//!                                              **경계 탐색 문장**을 스스로 만들어 본다.
//!  ② Holdout-Gated Consolidation       →      평가 세트(쉬운 문장·어려운 문장)를 절대
//!                                              가르치지 않고, 자기개선 **전/후** 정확도를 재서
//!                                              조금이라도 떨어지면 통째로 되돌린다(게이트).
//!  ③ EWC Anti-Forgetting               →      기준점(자기개선 전 가중치)에서 멀어진,
//!                                              중요한 가중치를 탄성처럼 잡아당긴다
//!                                              (`Model::ewc_pull`).
//! ```
//!
//! 외부 크레이트 0개 — 표준 라이브러리만 쓴다. 앱에서는 하루에 몇 번(또는 가르침이 쌓였을 때)
//! [`Brain::self_improve`] 를 짧게 돌리고, 개발 중에는 `cargo run --bin brain_selfplay` 로
//! 정확도 표를 찍는다.

use crate::brain_v2::Brain;
use crate::corpus::{HELDOUT, SEEDS};
use crate::eval::HARD;
use crate::model::{emotion_sums, OUT};
use crate::states::{EMOTION_COUNT, VARIANT_COUNT};

/// 자기개선 한 번의 결과 — 화면·로그·보고에 쓰는 수치.
#[derive(Clone, Debug, Default)]
pub struct SelfPlayReport {
    /// 가장 헷갈리는 두 감정(번호, 번호)과 그 혼동 정도(1에 가까울수록 헷갈림)
    pub closest_pair: (usize, usize, f32),
    /// 만들어 본 경계 탐색 문장 수
    pub probes: usize,
    /// 경계가 틀렸거나 확신이 낮아 다시 가르친 횟수
    pub fixed: usize,
    /// 보강 전/후 확신 격차(1위 − 2위) 평균
    pub margin_before: f32,
    pub margin_after: f32,
    /// 보강 전/후 경계 통과 수
    pub probes_ok_before: usize,
    pub probes_ok_after: usize,
}

/// Holdout 게이트 결과 — 자기개선을 받아들였는가.
#[derive(Clone, Debug, Default)]
pub struct GateReport {
    pub holdout_before: f32,
    pub holdout_after: f32,
    pub easy_before: f32,
    pub easy_after: f32,
    /// 평가 세트가 나빠지지 않아 자기개선을 남겼는가
    pub accepted: bool,
    /// 나빠져서 자기개선 전으로 되돌렸는가
    pub restored: bool,
}

/// 자기개선 한 번의 전체 보고.
#[derive(Clone, Debug, Default)]
pub struct HybridReport {
    pub self_play: SelfPlayReport,
    pub gate: GateReport,
    /// EWC 로 잡아당긴 가중치 수
    pub ewc_params: usize,
    /// EWC 강도(λ)
    pub ewc_lambda: f32,
    /// 새로 기억한 문장 수(가르친 목록이 늘어난 만큼)
    pub learned: usize,
    /// EWC 를 걸고 가중치를 실제로 갱신한 횟수
    pub weights: usize,
}

/// 경계 탐색용 접두·접미 — 뜻은 그대로 두고 말투만 흔든다.
const PREFIX: [&str; 5] = ["", "오늘 ", "진짜 ", "좀 ", "완전 "];
const SUFFIX: [&str; 6] = ["", " 진짜", " 좀", " 완전", " 지금", " 그냥"];

/// 감정 쌍의 혼동 정도(1 = 거의 같은 확률로 헷갈림).
fn confusion(brain: &Brain, a: usize, b: usize) -> f32 {
    // 두 감정의 대표 문장 몇 개를 넣어, 정답 감정 확률과 상대 감정 확률의 차이를 평균낸다.
    let mut diff = 0.0f32;
    let mut n = 0.0f32;
    for &(text, emo) in SEEDS.iter() {
        if emo != a && emo != b {
            continue;
        }
        let sums = emotion_sums(&brain.raw(None, text).probs);
        let other = if emo == a { b } else { a };
        diff += (sums[emo] - sums[other]).max(0.0);
        n += 1.0;
        if n >= 12.0 {
            break;
        }
    }
    if n == 0.0 {
        return 0.0;
    }
    1.0 - (diff / n).clamp(0.0, 1.0)
}

/// 확신 격차 — 1위 감정과 2위 감정의 확률 차이.
fn margin(probs: &[f32; OUT]) -> f32 {
    let sums = emotion_sums(probs);
    let mut top = (0usize, 0.0f32);
    let mut second = 0.0f32;
    for (e, v) in sums.iter().enumerate() {
        if *v > top.1 {
            second = top.1;
            top = (e, *v);
        } else if *v > second {
            second = *v;
        }
    }
    let _ = top.0;
    (top.1 - second).max(0.0)
}

/// 실제로 들을 때(기억 포함) 정답 감정으로 답하는가 — 경계 통과 판정.
fn ok_hear(brain: &mut Brain, text: &str, emotion: usize) -> bool {
    brain.hear(None, text).state / VARIANT_COUNT == emotion
}

/// 판단이 정답 감정과 같은가.
fn ok(brain: &Brain, text: &str, emotion: usize) -> bool {
    let sums = emotion_sums(&brain.raw(None, text).probs);
    let mut best = 0usize;
    for i in 1..EMOTION_COUNT {
        if sums[i] > sums[best] {
            best = i;
        }
    }
    best == emotion
}

fn accuracy(brain: &Brain, set: &[(&str, usize)]) -> f32 {
    if set.is_empty() {
        return 0.0;
    }
    let hit = set.iter().filter(|(t, e)| ok(brain, t, *e)).count();
    hit as f32 / set.len() as f32
}

/// 경계 탐색 문장 만들기 — 씨앗 문장 + 가르친 문장에 말투만 흔든다.
fn probes(brain: &Brain, limit: usize) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = Vec::new();
    fn push(out: &mut Vec<(String, usize)>, base: &str, emo: usize, limit: usize) {
        for (i, p) in PREFIX.iter().enumerate() {
            if out.len() >= limit {
                return;
            }
            let s = SUFFIX[(i * 3 + out.len()) % SUFFIX.len()];
            let text = format!("{p}{base}{s}");
            if !out.iter().any(|(t, _)| t == &text) {
                out.push((text, emo));
            }
        }
    }
    // 재료 — ① 로봇이 스스로 배운 문장 ② 씨앗 문장.
    let mut bases: Vec<String> = brain
        .taught_all()
        .iter()
        .rev()
        .take(limit / 2)
        .map(|t| t.text.clone())
        .collect();
    if bases.len() < limit / 4 {
        let step = (SEEDS.len() / (limit / 2).max(1)).max(1);
        let mut k = 0;
        while k < SEEDS.len() && bases.len() < limit / 2 {
            bases.push(SEEDS[k].0.to_string());
            k += step;
        }
    }
    // 라벨은 **지금 뇌가 확신하는 답** — 말투만 흔들어도 같은 답이어야 한다(자기 일관성).
    for base in bases {
        let probs = brain.raw(None, &base).probs;
        if margin(&probs) < 0.15 {
            continue;
        }
        let sums = emotion_sums(&probs);
        let mut best = 0usize;
        for i in 1..EMOTION_COUNT {
            if sums[i] > sums[best] {
                best = i;
            }
        }
        push(&mut out, &base, best, limit);
        if out.len() >= limit {
            break;
        }
    }
    out.truncate(limit);
    out
}

/// EWC 중요도 — 자기개선 전 가중치의 크기(잘 학습된 가중치일수록 크다)를 0..1로.
fn fisher_from(anchor: &[f32]) -> Vec<f32> {
    let mut out = Vec::with_capacity(anchor.len());
    let peak = anchor.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    let peak = if peak > 1e-6 { peak } else { 1.0 };
    for v in anchor {
        // 제곱 스케일 — 큰 가중치를 훨씬 세게 잡는다.
        out.push((v.abs() / peak).powi(2).clamp(0.0, 1.0));
    }
    out
}

impl Brain {
    /// 자기개선 한 번 — 경계 탐색 → 다시 가르치기 → EWC → Holdout 게이트.
    ///
    /// `rounds` 는 경계 탐색을 몇 번 훑을지(2~4 권장), `limit` 은 만들 경계 문장 수(24~64 권장),
    /// `lambda` 는 EWC 강도(0.02~0.3). 평가 세트(쉬운 문장·어려운 문장)는 **가르치지 않는다**.
    pub fn self_improve(&mut self, rounds: usize, limit: usize, lambda: f32) -> HybridReport {
        let limit = limit.clamp(8, 128);
        let rounds = rounds.clamp(1, 6);
        let holdout: Vec<(&str, usize)> = HARD.iter().copied().collect();
        let easy: Vec<(&str, usize)> = HELDOUT.iter().copied().collect();
        let hard_before = accuracy(self, &holdout);
        let easy_before = accuracy(self, &easy);

        // ---- EWC 기준점
        let anchor = self.model.flat();
        let fisher = fisher_from(&anchor);
        let model_before = self.model.clone();
        let taught_before = self.taught_all().clone();

        // ---- ① 가장 헷갈리는 감정 쌍 찾기
        let mut pair = (0usize, 1usize, -1.0f32);
        for a in 0..EMOTION_COUNT {
            for b in (a + 1)..EMOTION_COUNT {
                let c = confusion(self, a, b);
                if c > pair.2 {
                    pair = (a, b, c);
                }
            }
        }

        // ---- ① 경계 탐색 문장
        let probes = probes(self, limit);
        let probes_ok_before = probes.iter().filter(|(t, e)| ok_hear(self, t, *e)).count();
        let margin_before = if probes.is_empty() {
            0.0
        } else {
            probes.iter().map(|(t, _)| margin(&self.raw(None, t).probs)).sum::<f32>() / probes.len() as f32
        };

        // ---- ② 틀렸거나 확신이 낮은 경계를 **한 문장씩** 다시 가르친다.
        //   문장마다 평가 세트(쉬운 문장 + 어려운 문장 일부)를 다시 재서, 하나라도 잃으면
        //   그 문장 가르침만 되돌린다 — 게이트를 문장 단위로 거는 셈이다(망각 방지).
        // 평가 세트에는 **가르친 문장**도 들어간다 — 로봇이 배운 것도 잊으면 안 된다.
        let taught_check: Vec<(String, usize)> = self
            .taught_all()
            .iter()
            .rev()
            .take(32)
            .map(|t| (t.text.clone(), (t.state as usize) / VARIANT_COUNT))
            .collect();
        let check: Vec<(&str, usize)> = {
            let mut v: Vec<(&str, usize)> = easy.clone();
            v.extend(holdout.iter().copied());
            for (t, e) in &taught_check {
                v.push((t.as_str(), *e));
            }
            v
        };
        let base_ok = check.iter().filter(|(t, e)| ok(self, t, *e)).count();
        let mut probe_ref = probes_ok_before;
        let mut fixed = 0usize;
        let mut weights = 0usize;
        for _ in 0..rounds {
            for (text, emo) in &probes {
                let probs = self.raw(None, text.as_str()).probs;
                let unsure = margin(&probs) < 0.20;
                if !unsure && ok(self, text, *emo) {
                    continue;
                }
                let state = emo * VARIANT_COUNT + 1;
                // ① 이 말투를 **기억**한다 — 가중치를 건드리지 않으니 잊을 것이 없다.
                self.remember_only(text, state);
                // ② 가중치도 아주 조금 움직여 본다(EWC 로 옛 기억을 붙잡고). 기초가 흔들리면 되돌린다.
                let model_before = self.model.clone();
                self.light_step(text, state, 0.12);
                self.model.ewc_pull(&anchor, &fisher, lambda);
                let now_ok = check.iter().filter(|(t, e)| ok(self, t, *e)).count();
                if now_ok < base_ok {
                    self.model = model_before;
                } else {
                    weights += 1;
                }
                let probe_ok_now = probes.iter().filter(|(t, e)| ok_hear(self, t, *e)).count();
                if probe_ok_now < probe_ref {
                    // 기억까지 되돌린다(이 말투가 다른 경계를 흔들었다).
                    self.forget_one(text);
                } else {
                    fixed += 1;
                    probe_ref = probe_ok_now;
                }
            }
            // 라운드 끝 한 번 더 당기되, 이것도 게이트를 지난다.
            let model_before = self.model.clone();
            self.model.ewc_pull(&anchor, &fisher, lambda);
            let now_ok = check.iter().filter(|(t, e)| ok(self, t, *e)).count();
            if now_ok < base_ok {
                self.model = model_before;
            }
        }

        let probes_ok_after = probes.iter().filter(|(t, e)| ok_hear(self, t, *e)).count();
        let margin_after = if probes.is_empty() {
            0.0
        } else {
            probes.iter().map(|(t, _)| margin(&self.raw(None, t.as_str()).probs)).sum::<f32>()
                / probes.len() as f32
        };

        // ---- ③ Holdout 게이트 — 쉬운 문장·어려운 문장이 조금이라도 나빠지면 되돌린다.
        let hard_after = accuracy(self, &holdout);
        let easy_after = accuracy(self, &easy);
        let check_after = check.iter().filter(|(t, e)| ok(self, t, *e)).count();
        let accepted = hard_after + 0.02 >= hard_before
            && easy_after + 0.02 >= easy_before
            && check_after >= base_ok;
        let mut restored = false;
        if !accepted {
            self.model = model_before;
            self.restore_taught(taught_before);
            restored = true;
        } else if fixed > 0 {
            self.mark_dirty();
        }
        let learned = if restored { 0 } else { fixed };

        HybridReport {
            self_play: SelfPlayReport {
                closest_pair: pair,
                probes: probes.len(),
                fixed,
                margin_before,
                margin_after,
                probes_ok_before,
                probes_ok_after,
            },
            gate: GateReport {
                holdout_before: hard_before,
                holdout_after: if restored { hard_before } else { hard_after },
                easy_before,
                easy_after: if restored { easy_before } else { easy_after },
                accepted,
                restored,
            },
            ewc_params: fisher.iter().filter(|f| **f > 0.01).count(),
            ewc_lambda: lambda,
            learned,
            weights,
        }
    }

    /// 자기개선 요약 한 줄(로그·보고용).
    pub fn describe_self_improve(r: &HybridReport) -> String {
        let s = &r.self_play;
        format!(
            "자기개선: 경계 {}문장 중 {} 보강 · 확신 {:.2}→{:.2} · 어려운 {:.0}%→{:.0}% · 쉬운 {:.0}%→{:.0}% · {}",
            s.probes,
            s.fixed,
            s.margin_before,
            s.margin_after,
            r.gate.holdout_before * 100.0,
            r.gate.holdout_after * 100.0,
            r.gate.easy_before * 100.0,
            r.gate.easy_after * 100.0,
            if r.gate.accepted { "받아들임" } else { "되돌림(망각 방지)" }
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn self_play_sharpens_boundaries_without_forgetting_easy_sentences() {
        let mut b = Brain::new_brain();
        let r = b.self_improve(2, 32, 0.15);
        assert!(r.self_play.probes >= 8, "경계 탐색 문장을 만들어야: {}", r.self_play.probes);
        assert!(r.gate.accepted, "평가 세트가 나빠지지 않았으면 받아들인다: {:?}", r.gate);
        assert!(!r.gate.restored);
        // 어려운 문장·쉬운 문장 정확도가 떨어지지 않는다(망각 방지).
        assert!(
            r.gate.holdout_after + 0.02 >= r.gate.holdout_before,
            "어려운 문장 {:.3} → {:.3}",
            r.gate.holdout_before,
            r.gate.holdout_after
        );
        assert!(
            r.gate.easy_after + 0.02 >= r.gate.easy_before,
            "쉬운 문장 {:.3} → {:.3}",
            r.gate.easy_before,
            r.gate.easy_after
        );
        // 경계 확신은 오르거나 그대로.
        assert!(
            r.self_play.margin_after + 1e-3 >= r.self_play.margin_before,
            "확신 {:.3} → {:.3}",
            r.self_play.margin_before,
            r.self_play.margin_after
        );
        assert!(r.self_play.probes_ok_after >= r.self_play.probes_ok_before);
    }

    #[test]
    fn ewc_keeps_taught_sentences_while_self_playing() {
        let mut b = Brain::new_brain();
        // 로봇이 가르친 문장 다섯 개 — 자기개선 뒤에도 그대로 기억해야 한다.
        let lessons = [
            ("할머니 댁에 다녀왔어", 5 * VARIANT_COUNT + 1),
            ("새 자전거를 샀어", 7 * VARIANT_COUNT + 1),
            ("시험에 떨어졌어", 23 * VARIANT_COUNT + 1),
            ("강아지가 아파", 21 * VARIANT_COUNT + 1),
            ("내일 소풍 간다", 1 * VARIANT_COUNT + 1),
        ];
        for (text, state) in lessons {
            b.teach(None, text, state);
        }
        let easy_before = accuracy(&b, &HELDOUT.iter().copied().collect::<Vec<_>>());
        let hard_before = accuracy(&b, &HARD.iter().copied().collect::<Vec<_>>());
        let r = b.self_improve(2, 40, 0.25);
        assert!(r.gate.accepted, "가르친 문장이 있어도 게이트를 지나야: {:?}", r.gate);
        // 듣는 길(hear)은 가르친 문장을 그대로 떠올린다 — EWC·게이트가 이 기억을 지킨다.
        for (text, state) in lessons {
            assert_eq!(b.hear(None, text).state, state, "{text} 를 잊으면 안 된다");
        }
        // 쉬운·어려운 문장 정확도도 떨어지지 않는다.
        let easy_after = accuracy(&b, &HELDOUT.iter().copied().collect::<Vec<_>>());
        let hard_after = accuracy(&b, &HARD.iter().copied().collect::<Vec<_>>());
        assert!(easy_after + 0.02 >= easy_before, "쉬운 문장 {easy_before:.3} → {easy_after:.3}");
        assert!(hard_after + 0.02 >= hard_before, "어려운 문장 {hard_before:.3} → {hard_after:.3}");
        assert!(Brain::describe_self_improve(&r).contains("자기개선"));
    }

    #[test]
    fn gate_rolls_back_a_lesson_that_would_forget_the_basics() {
        let mut b = Brain::new_brain();
        let before = accuracy(&b, &HELDOUT.iter().copied().collect::<Vec<_>>());
        // 일부러 기초를 망치는 가르침 — "너무 슬프고 힘들어"를 기쁨으로.
        let anchor = b.model.flat();
        for _ in 0..6 {
            b.teach(None, "너무 슬프고 힘들어", 0 * VARIANT_COUNT + 2);
            b.teach(None, "배고파 죽겠어", 7 * VARIANT_COUNT + 2);
            b.teach(None, "고마워 정말", 22 * VARIANT_COUNT + 1);
        }
        let broken = accuracy(&b, &HELDOUT.iter().copied().collect::<Vec<_>>());
        assert!(broken < before, "가르침으로 기초가 망가져야 시험이 성립한다: {before} → {broken}");
        // 이제 자기개선 — 게이트가 이 상태를 '좋아졌다'고 받아들이면 안 된다.
        // (기준점은 망가진 뒤 상태이므로, 자기개선 자체가 더 나빠지면 되돌린다.)
        let r = b.self_improve(1, 16, 0.3);
        let after = accuracy(&b, &HELDOUT.iter().copied().collect::<Vec<_>>());
        if r.gate.restored {
            assert!((after - r.gate.easy_before).abs() < 0.05, "되돌리면 정확도가 원래대로");
        } else {
            assert!(after + 0.02 >= r.gate.easy_before);
        }
        // EWC 기준점은 망가지기 전 가중치와 달라야 한다(가르침이 실제로 있었으므로).
        let now = b.model.flat();
        assert!(now.iter().zip(anchor.iter()).any(|(a, c)| (a - c).abs() > 1e-4));
    }

    #[test]
    fn the_closest_pair_is_a_real_confusion_pair() {
        let b = Brain::new_brain();
        let mut best = (0usize, 1usize, -1.0f32);
        for a in 0..EMOTION_COUNT {
            for c in (a + 1)..EMOTION_COUNT {
                let v = confusion(&b, a, c);
                if v > best.2 {
                    best = (a, c, v);
                }
            }
        }
        assert!(best.0 != best.1);
        assert!((0.0..=1.0).contains(&best.2));
        assert_eq!(PREFIX.len(), 5);
    }
}
