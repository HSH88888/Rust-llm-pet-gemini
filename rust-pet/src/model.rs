//! 판단 뇌 v2 — 옛 신경망 위에 세 가지를 얹었다.
//!
//! ```text
//!  말 ─┬─ 귀(656차원: 글자 해시 + 감정 단서) ──────────────── W1 ─┐
//!      │                                                        ├─ + ─ tanh ─ h(64)
//!      └─ 어절 → n-gram 표(16,384줄, 계산 없이 찾기만) ─ e_t       │
//!            │                                                  │
//!            ├─ Indexer(작은 점수기)가 읽을 어절 4개를 고름         │
//!            └─ 고른 어절만 자세히 읽는 Attention ─ pooled ── Wc ─┘
//!
//!  h ─┬─ 공유 머리 W2 + 감정 단서 직결 U ───────────────┐
//!     └─ 라우터(h + 로봇 성격) → 전문가 6명 중 2명만 계산 ─┴─ + ─ softmax ─ 120 상태
//! ```
//!
//! * **n-gram 표**: "서울 특별 시"처럼 직전 2~3어절 묶음의 뜻을 표에서 꺼내 은닉층에 더한다.
//! * **Sparse Attention**: 긴 글에서도 작은 Indexer가 고른 어절 4개만 자세히 읽는다.
//!   Indexer는 "전부 읽었다면 어디를 봤을지"를 흉내 내도록 따로 배운다(증류).
//! * **로봇별 MoE**: 전문가 6명(다정·활발·호기심·소심·느긋·깐깐) 중 2명만 계산한다.
//!   라우터에 로봇 성격이 더해져서, 같은 말에도 로봇마다 다른 전문가가 답한다.
//!
//! 세 가지는 `Config` 로 하나씩 끄고 켤 수 있다 — 효과를 따로 재기 위해서다.

use crate::encoder::{CUES_AT, CUE_DIM, DIM as IN};
use crate::engram::{Engram, EDIM};
use crate::rng::Rng;
use crate::states::{EMOTION_COUNT, STATE_COUNT, VARIANT_COUNT};
use crate::tokens::{Token, POS_BUCKETS};

pub const HIDDEN: usize = 64;
pub const OUT: usize = STATE_COUNT;
/// Attention 열쇠 길이
pub const AK: usize = 8;
/// Indexer가 고르는 어절 수
pub const TOPK: usize = 4;
/// 전문가 수
pub const EXPERTS: usize = 6;
/// 한 번에 계산하는 전문가 수
pub const TOP_E: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Config {
    pub engram: bool,
    pub sparse: bool,
    pub moe: bool,
}

impl Config {
    /// 옛 뇌와 같은 구조(656→64→120 + 단서 직결)
    pub const BASE: Config = Config { engram: false, sparse: false, moe: false };
    pub const FULL: Config = Config { engram: true, sparse: true, moe: true };

    pub fn bits(&self) -> u8 {
        (self.engram as u8) | (self.sparse as u8) << 1 | (self.moe as u8) << 2
    }

    pub fn from_bits(b: u8) -> Config {
        Config { engram: b & 1 != 0, sparse: b & 2 != 0, moe: b & 4 != 0 }
    }

    pub fn label(&self) -> &'static str {
        match (self.engram, self.sparse, self.moe) {
            (false, false, false) => "옛 뇌(기본)",
            (true, false, false) => "+ n-gram 표",
            (true, true, false) => "+ n-gram 표 + Sparse Attention",
            (true, true, true) => "+ n-gram 표 + Sparse Attention + MoE",
            _ => "기타 조합",
        }
    }
}

/// 학습률 묶음
#[derive(Clone, Copy, Debug)]
pub struct Lr {
    /// 공유 출력 머리(W2·U·b2)
    pub out: f32,
    /// 은닉층(W1·Wc·b1)
    pub hidden: f32,
    /// n-gram 표
    pub emb: f32,
    /// Attention·Indexer
    pub attn: f32,
    /// 전문가
    pub expert: f32,
    /// 라우터(모든 로봇이 함께 쓰는 "누구를 부를까" 판단). 한 로봇을 가르칠 때는 0 으로 둔다.
    pub router: f32,
}

impl Lr {
    pub fn scaled_shared(self, k: f32) -> Lr {
        Lr { out: self.out * k, hidden: self.hidden * k, emb: self.emb * k, attn: self.attn * k, expert: self.expert, router: self.router }
    }
}

#[derive(Clone)]
pub struct Model {
    pub cfg: Config,
    /// [HIDDEN][IN]
    pub w1: Vec<f32>,
    pub b1: Vec<f32>,
    /// [OUT][HIDDEN]
    pub w2: Vec<f32>,
    pub b2: Vec<f32>,
    /// 감정 단서 직결 [OUT][CUE_DIM]
    pub u: Vec<f32>,
    /// pooled → 은닉 [HIDDEN][EDIM]
    pub wc: Vec<f32>,
    pub engram: Engram,
    /// Indexer: 점수 = idx_a · e + idx_pos[위치]
    pub idx_a: Vec<f32>,
    pub idx_pos: Vec<f32>,
    /// 본 Attention: 열쇠 = att_k · e, 점수 = att_q · 열쇠 / √AK + att_pos[위치]
    pub att_k: Vec<f32>,
    pub att_q: Vec<f32>,
    pub att_pos: Vec<f32>,
    /// 라우터 [EXPERTS][HIDDEN]
    pub wr: Vec<f32>,
    /// 전문가 [EXPERTS][OUT][HIDDEN]
    pub ev: Vec<f32>,
    /// [EXPERTS][OUT]
    pub ec: Vec<f32>,
}

/// 한 번의 판단 기록 — 학습(역전파)과 화면 설명에 함께 쓴다.
#[derive(Clone, Debug)]
pub struct Trace {
    pub emb: Vec<[f32; EDIM]>,
    pub pos: Vec<usize>,
    /// Indexer 점수(모든 어절)
    pub index_score: Vec<f32>,
    /// 자세히 읽은 어절 번호(원래 순서)
    pub selected: Vec<usize>,
    /// 고른 어절의 열쇠·주의 가중치
    pub keys: Vec<[f32; AK]>,
    pub alpha: Vec<f32>,
    pub pooled: [f32; EDIM],
    pub h: [f32; HIDDEN],
    pub router: [f32; EXPERTS],
    /// (전문가 번호, 문 열림 정도). used 개만 유효
    pub experts: [(usize, f32); TOP_E],
    pub used: usize,
    pub expert_y: [[f32; OUT]; TOP_E],
    pub probs: [f32; OUT],
}

fn xavier(rng: &mut Rng, n: usize, fan_in: usize, fan_out: usize) -> Vec<f32> {
    let l = (6.0 / (fan_in + fan_out) as f32).sqrt();
    (0..n).map(|_| rng.range(-l, l)).collect()
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

const INV_SQRT_AK: f32 = 0.353_553_38; // 1/√8
const DECAY: f32 = 1e-5;

impl Model {
    pub fn seeded(cfg: Config, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let w1 = xavier(&mut rng, HIDDEN * IN, IN, HIDDEN);
        let w2 = xavier(&mut rng, OUT * HIDDEN, HIDDEN, OUT);
        // 단서 → 감정 직결은 "사전 지식"으로 시작한다(옛 뇌와 같다).
        let mut u = vec![0.0f32; OUT * CUE_DIM];
        for i in 0..OUT {
            for c in 0..CUE_DIM {
                let e = c / 4;
                let kind = c % 4;
                u[i * CUE_DIM + c] = if i / VARIANT_COUNT == e {
                    match kind {
                        0 => 4.0,
                        1 => 2.8,
                        2 => -2.2,
                        _ => 1.2,
                    }
                } else if kind == 2 {
                    -0.05
                } else {
                    0.0
                };
            }
        }
        let wc = xavier(&mut rng, HIDDEN * EDIM, EDIM, HIDDEN);
        let engram = if cfg.engram { Engram::seeded(seed ^ 0xE6) } else { Engram::zeros() };
        let att_k: Vec<f32> = (0..AK * EDIM).map(|_| rng.range(-0.3, 0.3)).collect();
        let att_q: Vec<f32> = (0..AK).map(|_| rng.range(-0.3, 0.3)).collect();
        let wr: Vec<f32> = (0..EXPERTS * HIDDEN).map(|_| rng.range(-0.05, 0.05)).collect();
        let ev: Vec<f32> = (0..EXPERTS * OUT * HIDDEN).map(|_| rng.range(-0.01, 0.01)).collect();
        Model {
            cfg,
            w1,
            b1: vec![0.0; HIDDEN],
            w2,
            b2: vec![0.0; OUT],
            u,
            wc,
            engram,
            idx_a: vec![0.0; EDIM],
            idx_pos: vec![0.0; POS_BUCKETS],
            att_k,
            att_q,
            att_pos: vec![0.0; POS_BUCKETS],
            wr,
            ev,
            ec: vec![0.0; EXPERTS * OUT],
        }
    }

    /// 실제로 쓰는(켜진) 파라미터 수
    /// 가중치를 한 줄로 펼친다 — 자기개선 루프의 EWC 기준점·되돌리기에 쓴다.
    pub fn flat(&self) -> Vec<f32> {
        let mut out = Vec::with_capacity(self.param_count());
        for part in self.parts() {
            out.extend_from_slice(part);
        }
        out
    }

    /// 한 줄로 펼친 가중치를 되돌려 넣는다(길이가 같을 때만).
    pub fn set_flat(&mut self, v: &[f32]) {
        if v.len() != self.param_count() {
            return;
        }
        let mut at = 0;
        for part in self.parts_mut() {
            let n = part.len();
            part.copy_from_slice(&v[at..at + n]);
            at += n;
        }
    }

    /// 가중치 벡터들(순서 고정 — `flat` 과 같다).
    fn parts(&self) -> Vec<&Vec<f32>> {
        let mut v: Vec<&Vec<f32>> = vec![
            &self.w1, &self.b1, &self.w2, &self.b2, &self.u, &self.wc,
            &self.idx_a, &self.idx_pos, &self.att_k, &self.att_q, &self.att_pos,
            &self.wr, &self.ev, &self.ec,
        ];
        v.retain(|p| !p.is_empty());
        v
    }

    fn parts_mut(&mut self) -> Vec<&mut Vec<f32>> {
        let mut v: Vec<&mut Vec<f32>> = vec![
            &mut self.w1, &mut self.b1, &mut self.w2, &mut self.b2, &mut self.u, &mut self.wc,
            &mut self.idx_a, &mut self.idx_pos, &mut self.att_k, &mut self.att_q, &mut self.att_pos,
            &mut self.wr, &mut self.ev, &mut self.ec,
        ];
        v.retain(|p| !p.is_empty());
        v
    }

    /// EWC(탄성 가중치 고정) 한 걸음 — 중요한 가중치(기준점에서 크게 벗어나면 손해)를
    /// 기준점 쪽으로 당긴다. `fisher` 는 가중치별 중요도(0..1).
    pub fn ewc_pull(&mut self, anchor: &[f32], fisher: &[f32], lambda: f32) {
        if anchor.len() != self.param_count() || fisher.len() != anchor.len() {
            return;
        }
        let mut at = 0;
        for part in self.parts_mut() {
            for w in part.iter_mut() {
                let d = *w - anchor[at];
                *w -= lambda * fisher[at] * d;
                at += 1;
            }
        }
    }

    pub fn param_count(&self) -> usize {
        let mut n = self.w1.len() + self.b1.len() + self.w2.len() + self.b2.len() + self.u.len();
        if self.cfg.engram {
            n += self.wc.len() + self.engram.param_count() + self.att_k.len() + self.att_q.len() + self.att_pos.len();
        }
        if self.cfg.sparse {
            n += self.idx_a.len() + self.idx_pos.len();
        }
        if self.cfg.moe {
            n += self.wr.len() + self.ev.len() + self.ec.len();
        }
        n
    }

    /// 한 번 판단할 때 실제로 곱하는 파라미터 수(전문가는 2명분, 표는 꺼낸 칸만)
    pub fn active_params(&self, tokens: usize) -> usize {
        let mut n = self.w1.len() + self.w2.len() + self.u.len() + HIDDEN + OUT;
        if self.cfg.engram {
            n += self.wc.len() + tokens * crate::engram::SLOTS * EDIM + self.att_k.len() + AK;
        }
        if self.cfg.moe {
            n += self.wr.len() + TOP_E * (OUT * HIDDEN + OUT);
        }
        n
    }

    fn attention_logit(&self, e: &[f32; EDIM], pos: usize, key: &mut [f32; AK]) -> f32 {
        for (a, k) in key.iter_mut().enumerate() {
            *k = dot(&self.att_k[a * EDIM..(a + 1) * EDIM], e);
        }
        dot(&self.att_q, key) * INV_SQRT_AK + self.att_pos[pos]
    }

    /// 판단 한 번. `persona` 는 로봇 성격 → 전문가 쪽 기울기(없으면 전문가를 쓰지 않는다).
    pub fn forward(&self, x: &[f32; IN], toks: &[Token], persona: Option<&[f32; EXPERTS]>) -> Trace {
        let n = if self.cfg.engram { toks.len() } else { 0 };
        let mut emb = Vec::with_capacity(n);
        let mut pos = Vec::with_capacity(n);
        let mut index_score = Vec::with_capacity(n);
        for t in toks.iter().take(n) {
            let e = self.engram.lookup(t);
            index_score.push(dot(&self.idx_a, &e) + self.idx_pos[t.pos]);
            emb.push(e);
            pos.push(t.pos);
        }
        // ---- Indexer 가 읽을 어절을 고른다 ----
        let selected: Vec<usize> = if !self.cfg.sparse || n <= TOPK {
            (0..n).collect()
        } else {
            let mut order: Vec<usize> = (0..n).collect();
            order.sort_by(|a, b| index_score[*b].partial_cmp(&index_score[*a]).unwrap_or(std::cmp::Ordering::Equal));
            order.truncate(TOPK);
            order.sort_unstable();
            order
        };
        // ---- 고른 어절만 자세히 읽는다 ----
        let mut keys = Vec::with_capacity(selected.len());
        let mut alpha = Vec::with_capacity(selected.len());
        for &t in &selected {
            let mut k = [0.0f32; AK];
            alpha.push(self.attention_logit(&emb[t], pos[t], &mut k));
            keys.push(k);
        }
        softmax_slice(&mut alpha);
        let mut pooled = [0.0f32; EDIM];
        for (i, &t) in selected.iter().enumerate() {
            for d in 0..EDIM {
                pooled[d] += alpha[i] * emb[t][d];
            }
        }
        // ---- 은닉층(n-gram 뜻은 여기 "층 2"에 더한다) ----
        let mut h = [0.0f32; HIDDEN];
        for (j, hj) in h.iter_mut().enumerate() {
            let mut s = self.b1[j] + dot(&self.w1[j * IN..(j + 1) * IN], x);
            if n > 0 {
                s += dot(&self.wc[j * EDIM..(j + 1) * EDIM], &pooled);
            }
            *hj = s.tanh();
        }
        // ---- 공유 머리 ----
        let cue = &x[CUES_AT..CUES_AT + CUE_DIM];
        let mut logits = [0.0f32; OUT];
        for (i, l) in logits.iter_mut().enumerate() {
            *l = self.b2[i] + dot(&self.w2[i * HIDDEN..(i + 1) * HIDDEN], &h) + dot(&self.u[i * CUE_DIM..(i + 1) * CUE_DIM], cue);
        }
        // ---- 로봇별 MoE ----
        let mut router = [0.0f32; EXPERTS];
        let mut experts = [(0usize, 0.0f32); TOP_E];
        let mut expert_y = [[0.0f32; OUT]; TOP_E];
        let mut used = 0;
        if let (true, Some(pb)) = (self.cfg.moe, persona) {
            for (e, r) in router.iter_mut().enumerate() {
                *r = dot(&self.wr[e * HIDDEN..(e + 1) * HIDDEN], &h) + pb[e];
            }
            let mut order: Vec<usize> = (0..EXPERTS).collect();
            order.sort_by(|a, b| router[*b].partial_cmp(&router[*a]).unwrap_or(std::cmp::Ordering::Equal));
            let mut g = [router[order[0]], router[order[1]]];
            softmax_slice(&mut g);
            for k in 0..TOP_E {
                let e = order[k];
                experts[k] = (e, g[k]);
                for i in 0..OUT {
                    let base = (e * OUT + i) * HIDDEN;
                    let y = self.ec[e * OUT + i] + dot(&self.ev[base..base + HIDDEN], &h);
                    expert_y[k][i] = y;
                    logits[i] += g[k] * y;
                }
            }
            used = TOP_E;
        }
        softmax(&mut logits);
        Trace {
            emb,
            pos,
            index_score,
            selected,
            keys,
            alpha,
            pooled,
            h,
            router,
            experts,
            used,
            expert_y,
            probs: logits,
        }
    }

    pub fn probs(&self, x: &[f32; IN], toks: &[Token], persona: Option<&[f32; EXPERTS]>) -> [f32; OUT] {
        self.forward(x, toks, persona).probs
    }

    /// Cross-Entropy 한 걸음. (손실, 로봇 성격 기울기의 경사)를 돌려준다.
    pub fn train_step(
        &mut self,
        x: &[f32; IN],
        toks: &[Token],
        persona: Option<&[f32; EXPERTS]>,
        target: &[f32; OUT],
        lr: Lr,
    ) -> (f32, [f32; EXPERTS]) {
        // 배우는 말의 열쇠는 "본 적 있음"으로 적는다(n-gram 표가 이 말을 기억하게).
        if self.cfg.engram && lr.emb > 0.0 {
            for t in toks {
                self.engram.mark(t);
            }
        }
        let tr = self.forward(x, toks, persona);
        let p = tr.probs;
        let mut loss = 0.0f32;
        let mut dz = [0.0f32; OUT];
        for i in 0..OUT {
            if target[i] > 0.0 {
                loss -= target[i] * p[i].max(1e-9).ln();
            }
            dz[i] = p[i] - target[i];
        }
        let h = tr.h;
        let mut dh = [0.0f32; HIDDEN];
        let mut dpersona = [0.0f32; EXPERTS];

        // ---- 전문가·라우터(업데이트 전 가중치로 dh 를 먼저 모은다) ----
        if tr.used > 0 {
            let mut dg = [0.0f32; TOP_E];
            for k in 0..TOP_E {
                let (e, g) = tr.experts[k];
                dg[k] = dot(&dz, &tr.expert_y[k]);
                for i in 0..OUT {
                    let gi = g * dz[i];
                    if gi == 0.0 {
                        continue;
                    }
                    let base = (e * OUT + i) * HIDDEN;
                    for j in 0..HIDDEN {
                        dh[j] += gi * self.ev[base + j];
                    }
                }
            }
            // 두 명 사이 softmax 의 경사
            let mean: f32 = (0..TOP_E).map(|k| tr.experts[k].1 * dg[k]).sum();
            for k in 0..TOP_E {
                let (e, g) = tr.experts[k];
                let dr = g * (dg[k] - mean);
                dpersona[e] = dr;
                let row = e * HIDDEN;
                for j in 0..HIDDEN {
                    dh[j] += dr * self.wr[row + j];
                }
                for j in 0..HIDDEN {
                    self.wr[row + j] -= lr.router * (dr * h[j] + DECAY * self.wr[row + j]);
                }
                for i in 0..OUT {
                    let gi = g * dz[i];
                    let base = (e * OUT + i) * HIDDEN;
                    for j in 0..HIDDEN {
                        let w = &mut self.ev[base + j];
                        *w -= lr.expert * (gi * h[j] + DECAY * *w);
                    }
                    self.ec[e * OUT + i] -= lr.expert * gi;
                }
            }
        }

        // ---- 공유 머리 ----
        for i in 0..OUT {
            let g = dz[i];
            let row = i * HIDDEN;
            for j in 0..HIDDEN {
                dh[j] += g * self.w2[row + j];
            }
        }
        for i in 0..OUT {
            let g = dz[i];
            let row = i * HIDDEN;
            for j in 0..HIDDEN {
                let w = &mut self.w2[row + j];
                *w -= lr.out * (g * h[j] + DECAY * *w);
            }
            for c in 0..CUE_DIM {
                let v = x[CUES_AT + c];
                if v != 0.0 {
                    let w = &mut self.u[i * CUE_DIM + c];
                    *w -= lr.out * (g * v + DECAY * *w);
                }
            }
            self.b2[i] -= lr.out * g;
        }

        // ---- 은닉층 ----
        let mut dpre = [0.0f32; HIDDEN];
        for j in 0..HIDDEN {
            dpre[j] = dh[j] * (1.0 - h[j] * h[j]);
        }
        let n = tr.emb.len();
        let mut dpooled = [0.0f32; EDIM];
        if n > 0 {
            for j in 0..HIDDEN {
                for d in 0..EDIM {
                    dpooled[d] += dpre[j] * self.wc[j * EDIM + d];
                }
            }
        }
        for j in 0..HIDDEN {
            let g = dpre[j];
            if g != 0.0 {
                let row = &mut self.w1[j * IN..(j + 1) * IN];
                for (w, xv) in row.iter_mut().zip(x.iter()) {
                    if *xv != 0.0 {
                        *w -= lr.hidden * (g * xv + DECAY * *w);
                    }
                }
                if n > 0 {
                    for d in 0..EDIM {
                        let w = &mut self.wc[j * EDIM + d];
                        *w -= lr.hidden * (g * tr.pooled[d] + DECAY * *w);
                    }
                }
            }
            self.b1[j] -= lr.hidden * g;
        }

        if n == 0 {
            return (loss, dpersona);
        }

        // ---- 본 Attention → 어절 뜻 → n-gram 표 ----
        let sel = &tr.selected;
        let mut dalpha = vec![0.0f32; sel.len()];
        let mut de = vec![[0.0f32; EDIM]; n];
        for (i, &t) in sel.iter().enumerate() {
            dalpha[i] = dot(&dpooled, &tr.emb[t]);
            for d in 0..EDIM {
                de[t][d] += tr.alpha[i] * dpooled[d];
            }
        }
        let mean: f32 = (0..sel.len()).map(|i| tr.alpha[i] * dalpha[i]).sum();
        let mut dq = [0.0f32; AK];
        let mut dk_all = vec![0.0f32; AK * EDIM];
        for (i, &t) in sel.iter().enumerate() {
            let ds = tr.alpha[i] * (dalpha[i] - mean);
            if ds == 0.0 {
                continue;
            }
            self.att_pos[tr.pos[t]] -= lr.attn * ds;
            for a in 0..AK {
                dq[a] += ds * tr.keys[i][a] * INV_SQRT_AK;
                let dk = ds * self.att_q[a] * INV_SQRT_AK;
                for d in 0..EDIM {
                    dk_all[a * EDIM + d] += dk * tr.emb[t][d];
                    de[t][d] += dk * self.att_k[a * EDIM + d];
                }
            }
        }
        for a in 0..AK {
            self.att_q[a] -= lr.attn * (dq[a] + DECAY * self.att_q[a]);
            for d in 0..EDIM {
                let w = &mut self.att_k[a * EDIM + d];
                *w -= lr.attn * (dk_all[a * EDIM + d] + DECAY * *w);
            }
        }
        for (t, tok) in toks.iter().enumerate().take(n) {
            self.engram.update(tok, &de[t], lr.emb);
        }

        // ---- Indexer 증류: "전부 읽었다면 어디에 주의했을까"를 흉내 낸다 ----
        if self.cfg.sparse && n >= 2 {
            let mut full = vec![0.0f32; n];
            let mut k = [0.0f32; AK];
            for t in 0..n {
                full[t] = self.attention_logit(&tr.emb[t], tr.pos[t], &mut k);
            }
            softmax_slice(&mut full);
            let mut beta = tr.index_score.clone();
            softmax_slice(&mut beta);
            for t in 0..n {
                let g = beta[t] - full[t];
                self.idx_pos[tr.pos[t]] -= lr.attn * g;
                for d in 0..EDIM {
                    self.idx_a[d] -= lr.attn * g * tr.emb[t][d];
                }
            }
        }
        (loss, dpersona)
    }
}

pub fn softmax(v: &mut [f32; OUT]) {
    softmax_slice(v);
}

pub fn softmax_slice(v: &mut [f32]) {
    if v.is_empty() {
        return;
    }
    let max = v.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
    let mut sum = 0.0f32;
    for x in v.iter_mut() {
        *x = (*x - max).exp();
        sum += *x;
    }
    if sum > 0.0 {
        for x in v.iter_mut() {
            *x /= sum;
        }
    }
}

pub fn argmax(v: &[f32; OUT]) -> usize {
    let mut best = 0;
    for i in 1..OUT {
        if v[i] > v[best] {
            best = i;
        }
    }
    best
}

/// 감정별 확률 합(강도 4개를 더한 값)
pub fn emotion_sums(v: &[f32; OUT]) -> [f32; EMOTION_COUNT] {
    let mut s = [0.0f32; EMOTION_COUNT];
    for (i, p) in v.iter().enumerate() {
        s[i / VARIANT_COUNT] += *p;
    }
    s
}

/// 먼저 감정(합)을 고르고 그 안에서 강도를 고른다.
pub fn decode(v: &[f32; OUT]) -> (usize, f32) {
    let sums = emotion_sums(v);
    let mut e = 0;
    for i in 1..EMOTION_COUNT {
        if sums[i] > sums[e] {
            e = i;
        }
    }
    let mut best = e * VARIANT_COUNT;
    for i in e * VARIANT_COUNT + 1..(e + 1) * VARIANT_COUNT {
        if v[i] > v[best] {
            best = i;
        }
    }
    (best, sums[e])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::encoder::encode;
    use crate::tokens::tokenize;

    fn lr() -> Lr {
        Lr { out: 0.5, hidden: 0.1, emb: 0.5, attn: 0.1, expert: 0.3, router: 0.3 }
    }

    #[test]
    fn base_config_has_the_old_parameter_count() {
        let m = Model::seeded(Config::BASE, 1);
        assert_eq!(m.param_count(), 64_248);
    }

    #[test]
    fn probabilities_sum_to_one_in_every_config() {
        let text = "포기하지 말고 끝까지 힘내자";
        let x = encode(text);
        let t = tokenize(text);
        for bits in 0..8u8 {
            let m = Model::seeded(Config::from_bits(bits), 2);
            let pb = [0.5f32; EXPERTS];
            let p = m.probs(&x, &t, Some(&pb));
            let s: f32 = p.iter().sum();
            assert!((s - 1.0).abs() < 1e-4, "bits {bits}: {s}");
        }
    }

    #[test]
    fn indexer_reads_at_most_topk_words() {
        let text = "아침에 버스 타고 학교 가서 급식 먹고 체육 하고 집에 와서 숙제했어";
        let m = Model::seeded(Config::FULL, 3);
        let tr = m.forward(&encode(text), &tokenize(text), None);
        assert!(tr.emb.len() > TOPK);
        assert_eq!(tr.selected.len(), TOPK);
        assert!((tr.alpha.iter().sum::<f32>() - 1.0).abs() < 1e-4);
    }

    #[test]
    fn moe_uses_exactly_two_experts_with_persona_only() {
        let m = Model::seeded(Config::FULL, 4);
        let x = encode("안녕");
        let t = tokenize("안녕");
        assert_eq!(m.forward(&x, &t, None).used, 0);
        let mut pb = [-2.0f32; EXPERTS];
        pb[3] = 2.0;
        let tr = m.forward(&x, &t, Some(&pb));
        assert_eq!(tr.used, TOP_E);
        assert_eq!(tr.experts[0].0, 3, "성격이 가리키는 전문가가 먼저 뽑혀야 한다");
        assert!((tr.experts[0].1 + tr.experts[1].1 - 1.0).abs() < 1e-5);
    }

    #[test]
    fn training_moves_toward_target_in_full_config() {
        let mut m = Model::seeded(Config::FULL, 5);
        let text = "블루베리 파이 먹으러 가자";
        let x = encode(text);
        let t = tokenize(text);
        let mut pb = [-2.0f32; EXPERTS];
        pb[1] = 2.0;
        let mut target = [0.0f32; OUT];
        target[77] = 1.0;
        let before = m.probs(&x, &t, Some(&pb))[77];
        for _ in 0..6 {
            m.train_step(&x, &t, Some(&pb), &target, lr());
        }
        let after = m.probs(&x, &t, Some(&pb))[77];
        assert!(after > before, "{before} -> {after}");
        assert_eq!(argmax(&m.probs(&x, &t, Some(&pb))), 77);
    }

    /// 손으로 짠 역전파가 맞는지 수치 미분으로 확인한다(n-gram 표 한 칸).
    #[test]
    fn engram_gradient_matches_numeric() {
        let text = "오늘 하루 정말 길었다";
        let x = encode(text);
        let t = tokenize(text);
        let mut m0 = Model::seeded(Config { engram: true, sparse: false, moe: false }, 6);
        for tok in &t {
            m0.engram.mark(tok);
        }
        let mut target = [0.0f32; OUT];
        target[5] = 1.0;
        let loss = |m: &Model| -> f32 { -m.probs(&x, &t, None)[5].ln() };
        let row = crate::engram::rows(&t[1])[0];
        let idx = row * EDIM + 3;
        let eps = 1e-2;
        let mut mp = m0.clone();
        mp.engram.table[idx] += eps;
        let mut mm = m0.clone();
        mm.engram.table[idx] -= eps;
        let numeric = (loss(&mp) - loss(&mm)) / (2.0 * eps);
        let mut m1 = m0.clone();
        let tiny = Lr { out: 0.0, hidden: 0.0, emb: 1.0, attn: 0.0, expert: 0.0, router: 0.0 };
        m1.train_step(&x, &t, None, &target, tiny);
        // 갱신량 = -(grad + decay*w) → grad ≈ -(Δ) - decay*w
        let analytic = -(m1.engram.table[idx] - m0.engram.table[idx]) - 1e-5 * m0.engram.table[idx];
        assert!(numeric.abs() > 1e-5, "경사가 0 이면 검사가 의미 없다");
        // 같은 줄이 다른 열쇠와 겹칠 수 있어 머리 둘의 합일 수 있다 — 부호와 크기만 본다.
        assert!((numeric - analytic).abs() < 0.02 + 0.2 * numeric.abs(), "numeric {numeric} analytic {analytic}");
    }
}
