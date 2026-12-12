//! 펫의 두뇌 — `Rust-llm-brain` v0.3.0(새 뇌)을 그대로 품은 얇은 껍데기.
//!
//! 새 뇌는 n-gram 표(LongCat/Engram 식) + Sparse Attention(Indexer) + **로봇별 MoE**
//! (전문가 6명 중 2명)로 120개 상태를 고른다. 이 파일은 펫 마을이 쓰던 예전 API
//! (`react`·`learn_reaction`·`praise`·`reset`·`predict`)를 그대로 유지해서,
//! `world.rs`·`json.rs`·`jni.rs` 가 새 뇌로 갈아타면서도 손대지 않게 한다.
//!
//! * 로봇마다 성격(`persona`)이 달라 같은 말에도 다른 표정이 나온다 → [`PetBrain::hear_pet`].
//! * 가르치기·교감(absorb)·친밀도는 판 2 저장 형식(`RLLMBRN1`)으로 남는다.
//! * 바뀐 것이 있으면 `mark_dirty`, 저장은 8걸음마다·화면을 벗어날 때·닫을 때.

use std::path::{Path, PathBuf};

use crate::corpus::corpus_stats;
use crate::encoder::DIM;
use crate::model::{emotion_sums, Config, OUT};
use crate::states::{default_state, EMOTION_COUNT, STATE_COUNT, VARIANT_COUNT};

/// 새 뇌 전체 파라미터 수(옛 뇌 64,248).
pub const PARAM_COUNT: usize = 374_768;
/// 새 뇌 은닉층 크기(옛 뇌 64).
pub const HIDDEN: usize = 96;
/// 입력 차원 재노출(다른 모듈이 쓰기 편하게)
pub const INPUT_DIM: usize = DIM;
/// 저장 파일 이름 — 옛 뇌(`pet_brain.bin`)와 섞이지 않게 새 이름을 쓴다.
pub const FILE_NAME: &str = "brain_v2.bin";

#[derive(Clone)]
pub struct Reaction {
    pub state: usize,
    pub probs: [f32; OUT],
    /// 고른 감정 10개 변주의 확률 합 — 화면에 보여 줄 "확신도"
    pub emotion_confidence: f32,
    pub infer_ns: u64,
    pub learn_steps: u32,
    pub corrections: u32,
    pub praise: u32,
    pub mood_state: usize,
    pub learned: bool,
    /// 새 뇌가 자세히 읽은 어절(화면·보고에 쓴다)
    pub focus: Vec<(String, bool, f32)>,
    /// 이번 판단에 계산한 전문가(로봇별 MoE)
    pub experts: Vec<(usize, f32)>,
    /// 가르친 문장을 그대로 떠올렸는가
    pub remembered: bool,
}

impl Reaction {
    pub fn confidence(&self) -> f32 {
        self.probs[self.state]
    }

    pub fn emotion_confidence(&self) -> f32 {
        self.emotion_confidence
    }
}

pub struct PetBrain {
    inner: crate::brain_v2::Brain,
    learn_steps: u32,
    corrections: u32,
    praise: u32,
    /// 사용자가 가르친 파일을 실제로 불러왔는지
    pub learned: bool,
    dir: Option<PathBuf>,
}

fn seed_brain() -> crate::brain_v2::Brain {
    crate::brain_v2::Brain::new_brain()
}

impl PetBrain {
    pub fn open(dir: &Path) -> Self {
        let path = dir.join(FILE_NAME);
        let had_file = path.exists();
        let inner = crate::brain_v2::Brain::open(dir);
        let learned = had_file && (!inner.taught().is_empty() || inner.personas.iter().any(|p| p.learned.iter().any(|v| *v != 0.0)));
        PetBrain {
            inner,
            learn_steps: 0,
            corrections: 0,
            praise: 0,
            learned,
            dir: Some(dir.to_path_buf()),
        }
    }

    pub fn in_memory() -> Self {
        PetBrain {
            inner: seed_brain(),
            learn_steps: 0,
            corrections: 0,
            praise: 0,
            learned: false,
            dir: None,
        }
    }

    pub fn param_count(&self) -> usize {
        self.inner.model.param_count()
    }

    pub fn counts(&self) -> (u32, u32, u32) {
        (self.learn_steps, self.corrections, self.praise)
    }

    /// 지금 기분(가장 확률 높은 상태)
    pub fn mood_state(&self) -> usize {
        self.inner.mood_state(None)
    }

    /// 어절을 고르지 않고 신경망 확률만(옛 API 호환).
    pub fn predict(&self, text: &str, elapsed: &mut u64) -> [f32; OUT] {
        let t0 = std::time::Instant::now();
        let p = self.inner.raw(None, text).probs;
        *elapsed = t0.elapsed().as_nanos() as u64;
        p
    }

    /// 모두에게 — 성격 없는 기본 뇌가 듣는다.
    pub fn react(&mut self, text: &str) -> Reaction {
        let r = self.inner.hear(None, text);
        self.map(r)
    }

    /// 한 로봇이 듣는다 — 그 로봇의 성격 기울기가 라우터에 더해져 다른 표정이 나온다.
    pub fn hear_pet(&mut self, pet: usize, text: &str) -> Reaction {
        let r = self.inner.hear(Some(pet), text);
        self.map(r)
    }

    fn map(&self, r: crate::brain_v2::Reaction) -> Reaction {
        Reaction {
            state: r.state,
            probs: r.probs,
            emotion_confidence: r.emotion_confidence,
            infer_ns: r.infer_ns,
            learn_steps: self.learn_steps,
            corrections: self.corrections,
            praise: self.praise,
            mood_state: self.mood_state(),
            learned: self.learned,
            focus: r.focus.iter().map(|f| (f.word.clone(), f.read, f.weight)).collect(),
            experts: r.experts.clone(),
            remembered: r.remembered,
        }
    }

    /// "이 말엔 이 반응이야" — 모두에게.
    pub fn learn_reaction(&mut self, text: &str, target: usize) -> Reaction {
        let r = self.inner.teach(None, text, target);
        self.corrections += 1;
        self.learn_steps += 1;
        self.learned = true;
        self.inner.mark_dirty();
        let _ = self.inner.save_if_dirty();
        self.map(r)
    }

    /// 한 로봇에게 가르친다 — 공유 뇌는 살짝, 그 로봇의 성격·전문가는 크게 배운다.
    pub fn teach_pet(&mut self, pet: usize, text: &str, target: usize) -> Reaction {
        let r = self.inner.teach(Some(pet), text, target);
        self.corrections += 1;
        self.learn_steps += 1;
        self.learned = true;
        self.inner.mark_dirty();
        let _ = self.inner.save_if_dirty();
        self.map(r)
    }

    /// "잘했어" — 지금 반응을 조금 더 강하게(칭찬 강화).
    pub fn praise(&mut self, text: &str) -> Reaction {
        let now = self.inner.hear(None, text).state;
        let r = self.inner.teach(None, text, now);
        self.praise += 1;
        self.learn_steps += 1;
        self.learned = true;
        self.inner.mark_dirty();
        let _ = self.inner.save_if_dirty();
        self.map(r)
    }

    /// 시드 상태로 되돌린다. 사용자가 가르친 파일은 지운다.
    pub fn reset(&mut self) -> bool {
        if let Some(d) = &self.dir {
            let _ = std::fs::remove_file(d.join(FILE_NAME));
            let _ = std::fs::remove_file(d.join(format!(".{}.tmp", FILE_NAME)));
        }
        self.inner = seed_brain();
        self.learn_steps = 0;
        self.corrections = 0;
        self.praise = 0;
        self.learned = false;
        true
    }

    /// 새로 켠 화면에 띄울 기본 반응 — 실제 신경망이 "안녕"에 반응한 결과.
    pub fn initial(&self) -> Reaction {
        let t0 = std::time::Instant::now();
        let tr = self.inner.raw(None, "안녕, 만나서 반가워");
        let infer_ns = t0.elapsed().as_nanos() as u64;
        let sums = emotion_sums(&tr.probs);
        let mut e = 0;
        for i in 1..EMOTION_COUNT {
            if sums[i] > sums[e] {
                e = i;
            }
        }
        let mut best = e * VARIANT_COUNT;
        let mut score = -1.0;
        for v in 0..VARIANT_COUNT {
            if tr.probs[best + v - (best % VARIANT_COUNT)] > score {
                let _ = v;
            }
            let p = tr.probs[e * VARIANT_COUNT + v];
            if p > score {
                score = p;
                best = e * VARIANT_COUNT + v;
            }
        }
        Reaction {
            state: best.min(STATE_COUNT - 1),
            probs: tr.probs,
            emotion_confidence: sums[e],
            infer_ns,
            learn_steps: self.learn_steps,
            corrections: self.corrections,
            praise: self.praise,
            mood_state: self.mood_state(),
            learned: self.learned,
            focus: Vec::new(),
            experts: Vec::new(),
            remembered: false,
        }
    }

    /// "모두에게" 가르친 문장 목록 — 마을이 비슷한 말을 떠올릴 때 쓴다.
    pub fn taught_pairs(&self) -> Vec<(String, u16)> {
        self.inner
            .taught()
            .iter()
            .filter(|t| t.robot.is_none())
            .map(|t| (t.text.clone(), t.state))
            .collect()
    }

    pub fn taught_len(&self) -> usize {
        self.inner.taught().len()
    }

    /// 로봇 a 가 로봇 b 의 성격을 조금 닮는다 — 저장 대상으로 표시한다.
    pub fn absorb(&mut self, a: usize, b: usize, rate: f32) {
        self.inner.absorb(a, b, rate);
        // 교감은 성격만 닮는 게 아니라 사이도 가까워진다 — 판 2 친밀도 행렬에 남긴다.
        let n = self.inner.personas.len();
        if a < n && b < n && a != b {
            let m = &mut self.inner.affinity;
            m[a][b] = (m[a][b] + rate * 0.5).min(1.0);
            m[b][a] = (m[b][a] + rate * 0.3).min(1.0);
            self.inner.mark_dirty();
        }
    }

    pub fn affinity(&self) -> &Vec<Vec<f32>> {
        &self.inner.affinity
    }

    pub fn set_affinity(&mut self, rows: Vec<Vec<f32>>) {
        let n = self.inner.personas.len();
        if rows.len() == n && rows.iter().all(|r| r.len() == n) {
            self.inner.affinity = rows;
        }
    }

    pub fn save(&mut self) -> std::io::Result<bool> {
        self.inner.save()
    }

    pub fn save_if_dirty(&mut self) -> std::io::Result<bool> {
        self.inner.save_if_dirty()
    }

    pub fn mark_dirty(&mut self) {
        self.inner.mark_dirty();
    }

    pub fn has_unsaved_changes(&self) -> bool {
        self.inner.has_unsaved_changes()
    }

    /// 보고용 — 뇌 구성과 말뭉치 크기
    /// 자기개선 한 번(antigravity 하이브리드) — 경계 탐색 + Holdout 게이트 + EWC.
    /// 바뀐 뇌는 저장 대기로 표시한다.
    pub fn self_improve(&mut self, rounds: usize, limit: usize, lambda: f32) -> crate::selfplay::HybridReport {
        let r = self.inner.self_improve(rounds, limit, lambda);
        if r.learned > 0 {
            self.mark_dirty();
        }
        r
    }

    /// 자기개선 보고를 한 줄로(빈 보고면 "—").
    pub fn describe_self_improve(r: &crate::selfplay::HybridReport) -> String {
        crate::brain_v2::Brain::describe_self_improve(r)
    }

    pub fn describe(&self) -> String {
        let (total, warm, wide, twist) = corpus_stats();
        format!(
            "cfg={} params={} corpus={} (warm {} · wide {} · twist {}) taught={}",
            if self.inner.model.cfg == Config::FULL { "FULL" } else { "BASE" },
            self.param_count(),
            total,
            warm,
            wide,
            twist,
            self.taught_len()
        )
    }
}

/// 상태 id → 사람이 읽는 이름
pub fn state_name(id: usize) -> &'static str {
    &crate::states::state(id).name
}

/// 120개 이름 목록(테스트·문서용)
pub fn all_names() -> Vec<&'static str> {
    (0..STATE_COUNT).map(|i| state_name(i)).collect()
}

/// 시드 뇌가 옛 뇌와 헷갈리지 않게 기본 상태를 한 번 찍어 둔다.
pub fn default_face() -> usize {
    default_state()
}

/// 옛 `store` 이름 호환 — 다른 모듈이 `brain::FILE_NAME` 을 쓴다.
pub const LEGACY_FILE_NAME: &str = "pet_brain.bin";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_loads_and_has_all_parameters() {
        let b = PetBrain::in_memory();
        assert_eq!(b.param_count(), PARAM_COUNT);
        assert_eq!(b.counts(), (0, 0, 0));
        assert!(!b.learned);
    }

    #[test]
    fn first_reaction_is_sensible_for_common_korean() {
        let mut b = PetBrain::in_memory();
        let hello = b.react("안녕, 만나서 반가워");
        let sad = b.react("너무 슬프고 힘들어");
        let sleepy = b.react("너무 졸려");
        let joy = b.react("오늘 진짜 기분 좋아");
        assert_eq!(hello.state / VARIANT_COUNT, 0, "안녕 -> {}", state_name(hello.state));
        assert_eq!(sad.state / VARIANT_COUNT, 21, "슬픔 -> {}", state_name(sad.state));
        assert_eq!(sleepy.state / VARIANT_COUNT, 13, "졸림 -> {}", state_name(sleepy.state));
        assert_eq!(joy.state / VARIANT_COUNT, 0, "기쁨 -> {}", state_name(joy.state));
    }

    #[test]
    fn robots_react_differently_with_two_experts() {
        let mut b = PetBrain::in_memory();
        let text = "오늘 시험 망해서 기운이 없어";
        let momo = b.hear_pet(0, text);
        let kkami = b.hear_pet(6, text);
        assert_eq!(momo.state / VARIANT_COUNT, 21, "다정한 모모는 위로");
        assert_ne!(momo.state / VARIANT_COUNT, kkami.state / VARIANT_COUNT);
        assert_eq!(momo.experts.len(), 2);
        assert_eq!(momo.experts[0].0, 0);
    }

    #[test]
    fn confidence_is_a_probability() {
        let mut b = PetBrain::in_memory();
        let r = b.react("이게 뭐야?");
        assert!(r.confidence() > 0.0 && r.confidence() <= 1.0);
        assert!(r.emotion_confidence() >= r.confidence());
        let sum: f32 = r.probs.iter().sum();
        assert!((sum - 1.0).abs() < 1e-3);
    }

    #[test]
    fn inference_is_fast() {
        let mut b = PetBrain::in_memory();
        let _ = b.hear_pet(2, "워밍업");
        let mut total = 0u64;
        let n = 100u64;
        for i in 0..n {
            let r = b.hear_pet(2, &format!("오늘은 정말 기분이 좋아 {i}"));
            total += r.infer_ns;
        }
        let avg = total / n;
        let limit = if cfg!(debug_assertions) { 3_000_000 } else { 400_000 };
        assert!(avg < limit, "average {avg} ns");
    }

    #[test]
    fn teaching_changes_the_next_reaction_immediately() {
        let mut b = PetBrain::in_memory();
        let text = "블루베리 파이 먹을래";
        let r = b.learn_reaction(text, 97); // 삐짐·조금
        assert_eq!(r.state, 97, "taught state should win, got {}", state_name(r.state));
        assert!(r.confidence() > 0.5, "{}", r.confidence());
        assert_eq!(b.counts(), (1, 1, 0));
        let again = b.react(text);
        assert_eq!(again.state, 97);
    }

    #[test]
    fn teaching_one_robot_changes_that_robot_first() {
        let mut b = PetBrain::in_memory();
        let text = "블루베리 파이 구웠어";
        let target = 9 * 4 + 2;
        b.teach_pet(1, text, target);
        assert_eq!(b.hear_pet(1, text).state, target);
        assert_eq!(b.taught_len(), 1);
    }

    #[test]
    fn teaching_and_absorbing_survive_save_and_reload() {
        let dir = std::env::temp_dir().join(format!("rustpet-brain-v2-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let text = "우주선이 착륙했어";
        let before_bias;
        {
            let mut b = PetBrain::open(&dir);
            assert!(!b.learned);
            b.learn_reaction(text, 70);
            before_bias = b.affinity().len();
            // 교감만 하고 저장 — 판 2(친밀도 행렬)가 남는지 본다.
            for _ in 0..4 {
                b.absorb(0, 1, 0.5);
            }
            assert!(b.has_unsaved_changes(), "교감은 저장 대기로 표시돼야 한다");
            assert!(b.save_if_dirty().expect("저장"));
        }
        let mut b2 = PetBrain::open(&dir);
        assert!(b2.learned);
        assert_eq!(b2.react(text).state, 70);
        assert!(b2.affinity().len() == before_bias);
        assert!(b2.affinity()[0][1] > 0.0, "친밀도 행렬이 복원돼야 한다");
        b2.reset();
        assert!(!dir.join(FILE_NAME).exists());
        assert!(!PetBrain::open(&dir).learned);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn praise_strengthens_current_reaction() {
        let mut b = PetBrain::in_memory();
        let text = "오늘 진짜 좋아";
        let first = b.react(text);
        let before = first.confidence();
        for _ in 0..6 {
            b.praise(text);
        }
        let after = b.react(text).confidence();
        assert!(after >= before, "{before} -> {after}");
        assert_eq!(b.counts().2, 6);
    }

    #[test]
    fn taught_memory_grows_past_256() {
        let mut b = PetBrain::in_memory();
        for i in 0..300 {
            b.learn_reaction(&format!("가르친 문장 {i}"), i % STATE_COUNT);
        }
        assert_eq!(b.taught_len(), 300, "TAUGHT_LIMIT 1,024 까지 기억한다");
    }

    #[test]
    fn reaction_carries_display_state() {
        let mut b = PetBrain::in_memory();
        let r = b.react("안녕, 만나서 반가워!");
        let s = crate::states::state(r.state);
        assert_eq!(s.id as usize, r.state);
        assert_eq!(r.mood_state, b.mood_state());
        assert_eq!(all_names().len(), 120);
        assert!(!b.describe().is_empty());
    }
}
