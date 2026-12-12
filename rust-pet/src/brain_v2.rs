//! 두뇌 — 로봇 여러 명이 함께 쓰는 판단 뇌 + 로봇마다 다른 성격·기분.
//!
//! * `hear(robot, 말)`: 120 상태 중 하나로 반응. 어느 어절을 읽었는지, 어떤 전문가가 답했는지 함께 준다.
//! * `teach(robot, 말, 상태)`: 그 로봇에게 "이 말엔 이 반응이야" — 공유 뇌 + 그 로봇의 전문가·성격 기울기가 배운다.
//! * `absorb(a, b)`: 로봇 a 가 로봇 b 의 성격을 조금 닮는다(교감).

use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::corpus::full_corpus;
use crate::encoder::{encode, normalize, DIM};
use crate::model::{decode, emotion_sums, Config, Lr, Model, Trace, EXPERTS, OUT};
use crate::persona::{roster, style_target, Persona};
use crate::states::{default_state, EMOTION_COUNT, STATE_COUNT, VARIANT_COUNT};
use crate::brainstore::{self as store, Saved, Taught};
use crate::teacher;
use crate::tokens::tokenize;

#[cfg(has_seed)]
static SEED_BYTES: &[u8] = include_bytes!("../assets/seed.bin");
#[cfg(not(has_seed))]
static SEED_BYTES: &[u8] = &[];
#[cfg(has_base)]
static BASE_BYTES: &[u8] = include_bytes!("../assets/base.bin");
#[cfg(not(has_base))]
static BASE_BYTES: &[u8] = &[];

pub const FILE_NAME: &str = "brain_v2.bin";
const MOOD_BLEND: f32 = 0.14;
const MOOD_DECAY: f32 = 0.70;
/// 가르친 문장을 몇 개까지 기억하는가(넘으면 가장 오래된 것부터 정리).
pub const TAUGHT_LIMIT: usize = 1024;

/// 어절 하나를 얼마나 봤는지
#[derive(Clone, Debug)]
pub struct Focus {
    pub word: String,
    /// Indexer 가 골라 자세히 읽었는가
    pub read: bool,
    /// 자세히 읽은 어절 사이의 주의 가중치(안 읽었으면 0)
    pub weight: f32,
}

#[derive(Clone, Debug)]
pub struct Reaction {
    pub state: usize,
    pub probs: [f32; OUT],
    pub emotion_confidence: f32,
    pub focus: Vec<Focus>,
    /// (전문가 번호, 문 열림)
    pub experts: Vec<(usize, f32)>,
    pub infer_ns: u64,
    /// 가르친 문장을 그대로 떠올렸는가
    pub remembered: bool,
}

pub struct Brain {
    pub model: Model,
    pub personas: Vec<Persona>,
    moods: Vec<[f32; OUT]>,
    taught: Vec<Taught>,
    /// 로봇 간 친밀도[i][j] — 교실에서 함께 하는 행동·교감으로 쌓이고, 저장 파일에 함께 담긴다.
    pub affinity: Vec<Vec<f32>>,
    dir: Option<PathBuf>,
    /// 마지막 저장 뒤로 바뀐 것이 있는가(저장은 몇 걸음에 한 번·앱을 닫을 때만).
    dirty: bool,
}

fn default_mood() -> [f32; OUT] {
    let mut m = [0.0f32; OUT];
    m[default_state()] = 0.6;
    for v in 0..VARIANT_COUNT {
        m[11 * VARIANT_COUNT + v] += 0.04;
    }
    normalize_dist(&mut m);
    m
}

fn normalize_dist(v: &mut [f32; OUT]) {
    let s: f32 = v.iter().sum();
    if s > 0.0 {
        for x in v.iter_mut() {
            *x /= s;
        }
    } else {
        v[default_state()] = 1.0;
    }
}

/// 시드 파일이 없을 때(첫 체크아웃): 짧게 그 자리에서 배운다.
fn quick_train(cfg: Config) -> Model {
    let mut m = Model::seeded(cfg, 120);
    let mut rng = crate::rng::Rng::new(100);
    let mut corpus = full_corpus();
    let people = roster();
    let lr = Lr { out: 0.3, hidden: 0.06, emb: 0.4, attn: 0.05, expert: 0.2, router: 0.2 };
    for _ in 0..8 {
        rng.shuffle(&mut corpus);
        for s in &corpus {
            let x = encode(&s.text);
            let t = tokenize(&s.text);
            m.train_step(&x, &t, None, &teacher::target(s.emotion, s.variant), lr);
            if cfg.moe {
                let p = &people[rng.below(people.len())];
                m.train_step(&x, &t, Some(&p.bias()), &style_target(&p.mix, s.emotion, s.variant), lr.scaled_shared(0.25));
            }
        }
    }
    m
}

fn load_embedded(bytes: &[u8], cfg: Config) -> Model {
    match store::decode(bytes) {
        Some(s) if s.model.cfg == cfg => s.model,
        _ => quick_train(cfg),
    }
}

impl Brain {
    fn fresh(model: Model, dir: Option<PathBuf>) -> Self {
        let personas = roster();
        let moods = vec![default_mood(); personas.len() + 1];
        let n = personas.len();
        Brain { model, personas, moods, taught: Vec::new(), affinity: vec![vec![0.0; n]; n], dir, dirty: false }
    }

    /// 새 뇌(n-gram 표 + Sparse Attention + 로봇별 MoE), 메모리에만
    pub fn new_brain() -> Self {
        Self::fresh(load_embedded(SEED_BYTES, Config::FULL), None)
    }

    /// 옛 뇌(656→64→120) — 비교용
    pub fn old_brain() -> Self {
        Self::fresh(load_embedded(BASE_BYTES, Config::BASE), None)
    }

    /// 저장 폴더에서 연다. 저장이 없으면 새 뇌로 시작.
    pub fn open(dir: &Path) -> Self {
        if let Some(s) = std::fs::read(dir.join(FILE_NAME)).ok().and_then(|b| store::decode(&b)) {
            if s.model.cfg == Config::FULL {
                let mut b = Self::fresh(s.model, Some(dir.to_path_buf()));
                for (p, l) in b.personas.iter_mut().zip(s.learned) {
                    p.learned = l;
                }
                b.taught = s.taught;
                // 판 1 파일이거나 크기가 안 맞으면 0(서로 모르는 사이)에서 다시 시작한다.
                let n = b.personas.len();
                if s.affinity.len() == n && s.affinity.iter().all(|r| r.len() == n) {
                    b.affinity = s.affinity;
                }
                return b;
            }
        }
        let mut b = Self::new_brain();
        b.dir = Some(dir.to_path_buf());
        b
    }

    /// 지금 상태(뇌·성격 기울기·가르친 문장·친밀도)를 통째로 저장한다.
    pub fn save(&mut self) -> std::io::Result<bool> {
        let Some(d) = self.dir.clone() else { return Ok(false) };
        let saved = Saved {
            model: self.model.clone(),
            learned: self.personas.iter().map(|p| p.learned).collect(),
            taught: self.taught.clone(),
            affinity: self.affinity.clone(),
        };
        std::fs::create_dir_all(&d)?;
        store::atomic_write(&d.join(FILE_NAME), &store::encode(&saved))?;
        self.dirty = false;
        Ok(true)
    }

    /// 바뀐 것이 있을 때만 저장한다(교실이 몇 걸음마다·앱을 닫을 때 부른다).
    pub fn save_if_dirty(&mut self) -> std::io::Result<bool> {
        if !self.dirty {
            return Ok(false);
        }
        self.save()
    }

    /// 다음 저장 때 이번 변화(교감·친밀도)를 남기라고 표시만 한다.
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    pub fn has_unsaved_changes(&self) -> bool {
        self.dirty
    }

    pub fn taught(&self) -> &[Taught] {
        &self.taught
    }

    /// 가르친 문장 전부(자기개선이 경계 탐색 재료로 쓴다).
    pub(crate) fn taught_all(&self) -> &Vec<Taught> {
        &self.taught
    }

    /// 방금 기억한 문장 하나를 지운다(자기개선이 그 말투를 되돌릴 때).
    pub(crate) fn forget_one(&mut self, text: &str) {
        let needle = normalize(text);
        if let Some(i) = self.taught.iter().position(|t| t.text == needle && t.robot.is_none()) {
            self.taught.remove(i);
            self.dirty = true;
        }
    }

    /// 가르친 목록을 되돌린다(자기개선 게이트가 망각을 되돌릴 때).
    pub(crate) fn restore_taught(&mut self, v: Vec<Taught>) {
        self.taught = v;
        self.dirty = true;
    }

    /// 기억만 한다(가중치는 그대로) — 자기개선이 경계 문장을 "기억"으로 굳힐 때.
    /// 가중치를 건드리지 않으므로 잊을 것이 없다.
    pub(crate) fn remember_only(&mut self, text: &str, state: usize) {
        let state = state.min(STATE_COUNT - 1);
        let needle = normalize(text);
        if let Some(slot) = self.taught.iter_mut().find(|t| t.text == needle && t.robot.is_none()) {
            slot.state = state as u16;
        } else {
            self.taught.push(Taught { text: needle, state: state as u16, robot: None });
            if self.taught.len() > TAUGHT_LIMIT {
                let extra = self.taught.len() - TAUGHT_LIMIT;
                self.taught.drain(0..extra);
            }
        }
        self.dirty = true;
    }

    /// 가중치만 아주 조금 움직인다(기억은 건드리지 않는다) — 자기개선의 EWC 대상.
    pub(crate) fn light_step(&mut self, text: &str, state: usize, lr: f32) {
        let state = state.min(STATE_COUNT - 1);
        let x = encode(text);
        let toks = tokenize(text);
        let te = teacher::target(state / VARIANT_COUNT, state % VARIANT_COUNT);
        let mut goal = [0.0f32; OUT];
        for i in 0..OUT {
            goal[i] = 0.92 * if i == state { 1.0 } else { 0.0 } + 0.08 * te[i];
        }
        let lr = Lr { out: lr, hidden: lr * 0.15, emb: lr * 0.8, attn: lr * 0.1, expert: lr * 0.5, router: 0.0 };
        self.model.train_step(&x, &toks, None, &goal, lr);
        self.dirty = true;
    }

    /// 저장을 미루고 가르친다 — 자기개선 루프가 수십 번 가르칠 때 매번 파일을 쓰지 않게.
    pub(crate) fn teach_quiet(&mut self, text: &str, state: usize) {
        let state = state.min(STATE_COUNT - 1);
        let x = encode(text);
        let toks = tokenize(text);
        let te = teacher::target(state / VARIANT_COUNT, state % VARIANT_COUNT);
        let mut goal = [0.0f32; OUT];
        for i in 0..OUT {
            goal[i] = 0.92 * if i == state { 1.0 } else { 0.0 } + 0.08 * te[i];
        }
        let lr = Lr { out: 0.40, hidden: 0.07, emb: 0.35, attn: 0.04, expert: 0.30, router: 0.0 };
        for _ in 0..2 {
            self.model.train_step(&x, &toks, None, &goal, lr);
        }
        let needle = normalize(text);
        if let Some(slot) = self.taught.iter_mut().find(|t| t.text == needle && t.robot.is_none()) {
            slot.state = state as u16;
        } else {
            self.taught.push(Taught { text: needle, state: state as u16, robot: None });
            if self.taught.len() > TAUGHT_LIMIT {
                let extra = self.taught.len() - TAUGHT_LIMIT;
                self.taught.drain(0..extra);
            }
        }
        self.dirty = true;
    }

    fn bias(&self, robot: Option<usize>) -> Option<[f32; EXPERTS]> {
        robot.and_then(|r| self.personas.get(r)).map(|p| p.bias())
    }

    /// 기분·규칙 없이 신경망만의 판단(평가용)
    pub fn raw(&self, robot: Option<usize>, text: &str) -> Trace {
        let pb = self.bias(robot);
        self.model.forward(&encode(text), &tokenize(text), pb.as_ref())
    }

    /// 확신이 낮은 처음 보는 말에서는 귀의 사전 지식을 섞는다(옛 뇌와 같은 규칙).
    fn effective(x: &[f32; DIM], p: &[f32; OUT]) -> [f32; OUT] {
        let top = emotion_sums(p).iter().cloned().fold(0.0f32, f32::max);
        if top >= 0.35 {
            return *p;
        }
        match teacher::cue_distribution(x) {
            Some(rule) => {
                let mut out = [0.0f32; OUT];
                for i in 0..OUT {
                    out[i] = 0.45 * p[i] + 0.55 * rule[i];
                }
                normalize_dist(&mut out);
                out
            }
            None => *p,
        }
    }

    fn pick(x: &[f32; DIM], p: &[f32; OUT]) -> (usize, f32) {
        let sums = emotion_sums(p);
        let mut e = 0;
        for i in 1..EMOTION_COUNT {
            if sums[i] > sums[e] {
                e = i;
            }
        }
        let prior = teacher::variant_prior(x);
        let mut best = e * VARIANT_COUNT;
        let mut best_score = -1.0;
        for v in 0..VARIANT_COUNT {
            let s = p[e * VARIANT_COUNT + v] * prior[v];
            if s > best_score {
                best_score = s;
                best = e * VARIANT_COUNT + v;
            }
        }
        (best, sums[e])
    }

    fn remembered(&self, robot: Option<usize>, text: &str) -> Option<usize> {
        let needle = normalize(text);
        let mine = self.taught.iter().rev().find(|t| t.text == needle && robot.is_some() && t.robot.map(|r| r as usize) == robot);
        let all = self.taught.iter().rev().find(|t| t.text == needle && t.robot.is_none());
        mine.or(all).map(|t| (t.state as usize).min(STATE_COUNT - 1))
    }

    fn mood_slot(&self, robot: Option<usize>) -> usize {
        robot.filter(|r| *r < self.personas.len()).unwrap_or(self.personas.len())
    }

    /// 말을 듣고 반응한다. robot = 누가 듣는가(None 이면 성격 없는 기본 뇌).
    pub fn hear(&mut self, robot: Option<usize>, text: &str) -> Reaction {
        let x = encode(text);
        let toks = tokenize(text);
        let pb = self.bias(robot);
        let t0 = Instant::now();
        let tr = self.model.forward(&x, &toks, pb.as_ref());
        let infer_ns = t0.elapsed().as_nanos() as u64;
        let slot = self.mood_slot(robot);
        let eff = Self::effective(&x, &tr.probs);
        let mut mixed = [0.0f32; OUT];
        for i in 0..OUT {
            mixed[i] = (1.0 - MOOD_BLEND) * eff[i] + MOOD_BLEND * self.moods[slot][i];
        }
        normalize_dist(&mut mixed);
        let forced = self.remembered(robot, text);
        let (state, conf) = match forced {
            Some(id) => {
                let rest = 0.12 / (OUT - 1) as f32;
                for (i, v) in mixed.iter_mut().enumerate() {
                    *v = if i == id { 0.88 } else { rest };
                }
                (id, 0.88)
            }
            None => Self::pick(&x, &mixed),
        };
        for i in 0..OUT {
            self.moods[slot][i] = MOOD_DECAY * self.moods[slot][i] + (1.0 - MOOD_DECAY) * mixed[i];
        }
        normalize_dist(&mut self.moods[slot]);
        Reaction {
            state,
            probs: mixed,
            emotion_confidence: conf,
            focus: focus_of(&toks, &tr),
            experts: (0..tr.used).map(|k| tr.experts[k]).collect(),
            infer_ns,
            remembered: forced.is_some(),
        }
    }

    /// 지금 기분(상태 번호)
    pub fn mood_state(&self, robot: Option<usize>) -> usize {
        decode(&self.moods[self.mood_slot(robot)]).0
    }

    /// "이 말엔 이 반응이야" — robot 이 None 이면 모두에게.
    pub fn teach(&mut self, robot: Option<usize>, text: &str, state: usize) -> Reaction {
        let state = state.min(STATE_COUNT - 1);
        let x = encode(text);
        let toks = tokenize(text);
        let te = teacher::target(state / VARIANT_COUNT, state % VARIANT_COUNT);
        let mut goal = [0.0f32; OUT];
        for i in 0..OUT {
            goal[i] = 0.92 * if i == state { 1.0 } else { 0.0 } + 0.08 * te[i];
        }
        // 라우터는 모두가 함께 쓰므로 한 로봇을 가르칠 때는 건드리지 않는다(그 로봇의 성격 기울기만 바뀐다).
        let lr = Lr { out: 0.55, hidden: 0.10, emb: 0.5, attn: 0.05, expert: 0.4, router: 0.0 };
        let robot = robot.filter(|r| *r < self.personas.len());
        for _ in 0..3 {
            match robot {
                // 한 로봇에게: 공유 뇌는 살짝, 그 로봇의 전문가·성격은 크게
                Some(r) => {
                    let pb = self.personas[r].bias();
                    let (_, dp) = self.model.train_step(&x, &toks, Some(&pb), &goal, lr.scaled_shared(0.3));
                    for e in 0..EXPERTS {
                        let l = &mut self.personas[r].learned[e];
                        *l = (*l - 0.8 * dp[e]).clamp(-3.0, 3.0);
                    }
                }
                None => {
                    self.model.train_step(&x, &toks, None, &goal, lr);
                }
            }
        }
        let needle = normalize(text);
        let rb = robot.map(|r| r as u8);
        if let Some(slot) = self.taught.iter_mut().find(|t| t.text == needle && t.robot == rb) {
            slot.state = state as u16;
        } else {
            self.taught.push(Taught { text: needle, state: state as u16, robot: rb });
            // 넘치면 가장 오래된 것부터 정리한다(최근에 가르친 것을 지키기 위해).
            if self.taught.len() > TAUGHT_LIMIT {
                let extra = self.taught.len() - TAUGHT_LIMIT;
                self.taught.drain(0..extra);
            }
        }
        let slot = self.mood_slot(robot);
        for i in 0..OUT {
            self.moods[slot][i] = 0.5 * self.moods[slot][i] + if i == state { 0.5 } else { 0.0 };
        }
        let _ = self.save();
        self.hear(robot, text)
    }

    /// 로봇 a 가 로봇 b 의 성격을 조금 닮는다. 바뀐 성격은 다음 저장에 남는다(교감도 기억된다).
    pub fn absorb(&mut self, a: usize, b: usize, rate: f32) {
        if a == b || a >= self.personas.len() || b >= self.personas.len() {
            return;
        }
        let other = self.personas[b].clone();
        self.personas[a].absorb(&other, rate);
        self.dirty = true;
    }

    /// 기분과 가르침을 처음으로(가중치는 그대로)
    pub fn reset_moods(&mut self) {
        for m in self.moods.iter_mut() {
            *m = default_mood();
        }
    }
}

fn focus_of(toks: &[crate::tokens::Token], tr: &Trace) -> Vec<Focus> {
    toks.iter()
        .enumerate()
        .map(|(i, t)| {
            let k = tr.selected.iter().position(|s| *s == i);
            Focus {
                word: t.text.clone(),
                read: k.is_some() && !tr.emb.is_empty(),
                weight: k.map(|k| tr.alpha[k]).unwrap_or(0.0),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corpus::SITUATION_HELDOUT;
    use crate::states::state;

    #[test]
    fn common_korean_gets_sensible_faces() {
        let mut b = Brain::new_brain();
        assert_eq!(b.hear(None, "너무 슬프고 힘들어").state / 4, 21, "위로");
        assert_eq!(b.hear(None, "배고파 죽겠어").state / 4, 15, "배고픔");
        assert_eq!(b.hear(None, "고마워 정말").state / 4, 5, "고마움");
    }

    #[test]
    fn everyday_situations_are_understood() {
        let b = Brain::new_brain();
        let ok = SITUATION_HELDOUT
            .iter()
            .filter(|(t, e)| decode(&b.raw(None, t).probs).0 / 4 == *e)
            .count();
        assert!(ok * 100 >= SITUATION_HELDOUT.len() * 85, "{ok}/{}", SITUATION_HELDOUT.len());
    }

    #[test]
    fn robots_react_differently_to_the_same_words() {
        let mut b = Brain::new_brain();
        let text = "오늘 시험 망해서 기운이 없어";
        let caring = b.hear(Some(0), text).state / 4; // 모모 다정
        let strict = b.hear(Some(6), text).state / 4; // 깜이 깐깐
        assert_eq!(caring, 21, "다정한 모모는 위로해야 한다: {}", state(caring * 4).name);
        assert_ne!(caring, strict);
    }

    #[test]
    fn each_robot_uses_two_experts_led_by_its_personality() {
        let mut b = Brain::new_brain();
        let r = b.hear(Some(3), "칭찬받았어"); // 보리 소심
        assert_eq!(r.experts.len(), 2);
        assert_eq!(r.experts[0].0, 3);
        assert!(b.hear(None, "칭찬받았어").experts.is_empty());
    }

    #[test]
    fn long_text_reads_only_four_words() {
        let mut b = Brain::new_brain();
        let r = b.hear(None, crate::eval::LONG[0].0);
        assert!(r.focus.len() > 8);
        assert_eq!(r.focus.iter().filter(|f| f.read).count(), crate::model::TOPK);
    }

    #[test]
    fn teaching_one_robot_changes_that_robot_first() {
        let mut b = Brain::new_brain();
        let text = "블루베리 파이 구웠어";
        let target = 9 * 4 + 2; // 호기심·많이
        b.teach(Some(1), text, target);
        assert_eq!(b.hear(Some(1), text).state, target);
        // 비슷한 처음 보는 말에도 배운 쪽으로 기운다
        let p = b.raw(Some(1), "블루베리 파이 또 구웠어").probs;
        assert!(emotion_sums(&p)[9] > 0.2, "{}", emotion_sums(&p)[9]);
    }

    #[test]
    fn teaching_survives_save_and_reload() {
        let dir = std::env::temp_dir().join(format!("rllm-brain-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut b = Brain::open(&dir);
        b.teach(Some(4), "빨래 다 개고 왔어", 4 * 4 + 1);
        drop(b);
        let mut again = Brain::open(&dir);
        assert_eq!(again.hear(Some(4), "빨래 다 개고 왔어").state, 17);
        assert_eq!(again.taught().len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn absorbing_moves_personality() {
        let mut b = Brain::new_brain();
        let before = b.personas[0].bias()[1];
        b.absorb(0, 1, 1.0);
        assert!(b.personas[0].bias()[1] > before);
    }

    #[test]
    fn absorbing_alone_is_remembered_after_reload() {
        let dir = std::env::temp_dir().join(format!("rllm-brain-absorb-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut b = Brain::open(&dir);
        b.teach(Some(2), "창밖에 눈이 와", 17 * 4 + 1); // 저장 지점 하나 만들기
        let before = b.personas[0].bias()[1];
        for _ in 0..4 {
            b.absorb(0, 1, 0.5); // 가르치지 않고 교감만
        }
        assert!(b.has_unsaved_changes(), "교감은 저장 대기로 표시돼야 한다");
        assert!(b.save_if_dirty().expect("저장"));
        drop(b);
        let again = Brain::open(&dir);
        assert!(again.personas[0].bias()[1] > before + 0.05, "교감이 저장·복원돼야 한다");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn taught_memory_grows_past_256_and_forgets_oldest() {
        let mut b = Brain::new_brain();
        for i in 0..TAUGHT_LIMIT + 5 {
            b.teach(None, &format!("가르친 문장 {i}"), i % STATE_COUNT);
        }
        assert_eq!(b.taught().len(), TAUGHT_LIMIT);
        assert_eq!(b.taught()[0].text, "가르친 문장 5", "가장 오래된 것부터 정리");
        assert_eq!(b.taught()[TAUGHT_LIMIT - 1].text, format!("가르친 문장 {}", TAUGHT_LIMIT + 4));
    }

    #[test]
    fn inference_is_fast() {
        let mut b = Brain::new_brain();
        let mut worst = 0;
        for _ in 0..20 {
            worst = worst.max(b.hear(Some(2), crate::eval::LONG[1].0).infer_ns);
        }
        // 디버그 빌드에서도 넉넉히 20ms 안
        assert!(worst < 20_000_000, "{worst}ns");
    }
}
