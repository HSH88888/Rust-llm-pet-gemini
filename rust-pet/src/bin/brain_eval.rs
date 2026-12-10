//! 시드 가중치 학습기 + 비교표(펫 안에 들어간 새 뇌를 같은 기준으로 다시 잰다).
//!
//!     cargo run --release --bin train            # 네 가지 구성을 모두 학습·비교, 옛 뇌·새 뇌 저장
//!     cargo run --release --bin train -- quick    # 새 뇌만
//!
//! 같은 말뭉치·같은 학습 횟수로 구성만 바꿔 학습하므로, 점수 차이는 구조 차이에서 온다.

use std::time::Instant;

use rust_pet::corpus::{full_corpus, seed_corpus, Sample, HELDOUT, SITUATION_HELDOUT};
use rust_pet::encoder::{encode, DIM};
use rust_pet::eval::{HARD, LONG};
use rust_pet::model::{argmax, decode, Config, Lr, Model, EXPERTS};
use rust_pet::persona::{roster, style_target};
use rust_pet::rng::Rng;
use rust_pet::states::{state, VARIANT_COUNT};
use rust_pet::brainstore::{self as store, Saved};
use rust_pet::teacher;
use rust_pet::tokens::{tokenize, Token};

const EPOCHS: usize = 320;

/// 바퀴 수를 바꿔 볼 수 있게(실험용). 없으면 320.
fn epochs() -> usize {
    std::env::var("RLLM_EPOCHS").ok().and_then(|v| v.parse().ok()).filter(|n| *n > 0).unwrap_or(EPOCHS)
}

fn drop_hash(x: &mut [f32; DIM], rng: &mut Rng, rate: f32) {
    let keep = 1.0 / (1.0 - rate);
    for v in x.iter_mut().take(512) {
        if rng.f32() < rate {
            *v = 0.0;
        } else {
            *v *= keep;
        }
    }
}

/// 처음 보는 n-gram 을 흉내: 열쇠 일부를 "지움"으로 바꾼다(표에서 아무것도 안 나온다).
fn noisy(toks: &[Token], rng: &mut Rng, rate: f32) -> Vec<Token> {
    let mut out = toks.to_vec();
    for t in out.iter_mut() {
        for k in t.keys.iter_mut() {
            if rng.f32() < rate {
                *k = rust_pet::engram::DROPPED;
            }
        }
    }
    out
}

fn emotion_acc(m: &Model, set: &[(&str, usize)]) -> f32 {
    let ok = set
        .iter()
        .filter(|(t, e)| decode(&m.probs(&encode(t), &tokenize(t), None)).0 / VARIANT_COUNT == *e)
        .count();
    ok as f32 / set.len() as f32
}

fn train(cfg: Config, corpus: &[Sample], epochs: usize) -> Model {
    let mut m = Model::seeded(cfg, 20261208);
    learn(&mut m, corpus, epochs, 1.0, cfg.engram);
    m
}

/// 이어 배우기 — 이미 배운 뇌에 더 큰 말뭉치를 낮은 학습률로 더 배운다.
///
/// 한 번에 2.6배 말뭉치를 배우면 n-gram 표의 칸들이 여러 말뜻을 함께 떠안아
/// 은닉층이 새 말을 배우지 못한다(2026-12-09: 학습 100%→37%).
/// 그래서 작은 말뭉치로 먼저 배운 뒤, 표는 얼려 두고 새 문장을 조금씩 더한다.
fn continue_train(m: &mut Model, corpus: &[Sample], epochs: usize, scale: f32) {
    learn(m, corpus, epochs, scale, false);
}

fn learn(m: &mut Model, corpus: &[Sample], epochs: usize, scale: f32, engram_on: bool) {
    let mut order: Vec<&Sample> = corpus.iter().collect();
    let mut rng = Rng::new(777);
    let people = roster();
    for epoch in 0..epochs {
        // 바퀴마다 난수 흐름을 새로 시작해 순서를 고르게 섞는다(같은 흐름을 이어 쓰면
        // 섞임이 한쪽으로 기울어 학습이 무너지는 일이 있었다 — 2026-12-09).
        let mut sh = Rng::new(epoch as u64 + 1);
        sh.shuffle(&mut order);
        let order = &order;
        let decay = (epoch as f32 / epochs as f32).powf(1.5);
        let lr = Lr {
            out: (0.75 * (1.0 - 0.88 * decay) + 0.02) * scale,
            hidden: (0.16 * (1.0 - 0.85 * decay) + 0.004) * scale,
            emb: if engram_on { (0.6 * (1.0 - 0.85 * decay) + 0.01) * scale } else { 0.0 },
            attn: (0.08 * (1.0 - 0.85 * decay) + 0.002) * scale,
            expert: (0.30 * (1.0 - 0.85 * decay) + 0.01) * scale,
            router: (0.10 * (1.0 - 0.85 * decay) + 0.005) * scale,
        };
        for s in order {
            let mut x = encode(&s.text);
            drop_hash(&mut x, &mut rng, 0.35);
            let toks = if engram_on { noisy(&tokenize(&s.text), &mut rng, 0.15) } else { Vec::new() };
            m.train_step(&x, &toks, None, &teacher::target(s.emotion, s.variant), lr);
            if m.cfg.moe {
                // 같은 문장을 아무 로봇 하나의 성격으로 한 번 더 — 전문가는 크게, 공유 뇌는 조금
                let p = &people[rng.below(people.len())];
                let t = style_target(&p.mix, s.emotion, s.variant);
                m.train_step(&x, &toks, Some(&p.bias()), &t, lr.scaled_shared(0.2));
            }
        }
    }
}

struct Row {
    label: String,
    params: usize,
    active: usize,
    train: f32,
    held: f32,
    sit: f32,
    hard: f32,
    long: f32,
    us: f32,
}

fn measure(m: &Model, corpus: &[Sample]) -> Row {
    let train = corpus
        .iter()
        .filter(|s| argmax(&m.probs(&encode(&s.text), &tokenize(&s.text), None)) == s.emotion * VARIANT_COUNT + s.variant)
        .count() as f32
        / corpus.len() as f32;
    let pb = [0.0f32; EXPERTS];
    let t0 = Instant::now();
    let reps = 200;
    for i in 0..reps {
        let (t, _) = LONG[i % LONG.len()];
        std::hint::black_box(m.probs(&encode(t), &tokenize(t), Some(&pb)));
    }
    let us = t0.elapsed().as_secs_f32() * 1e6 / reps as f32;
    Row {
        label: String::new(),
        params: m.param_count(),
        active: m.active_params(6),
        train,
        held: emotion_acc(m, HELDOUT),
        sit: emotion_acc(m, SITUATION_HELDOUT),
        hard: emotion_acc(m, HARD),
        long: emotion_acc(m, LONG),
        us,
    }
}

/// 로봇별 MoE: 성격대로 반응하는 정도와 개성(같은 말에 로봇마다 다른 감정이 나오는 정도)
fn persona_report(m: &Model) {
    let people = roster();
    let mut fit = 0;
    let mut total = 0;
    let mut distinct = 0usize;
    for &(t, e) in HARD.iter().take(90) {
        let x = encode(t);
        let toks = tokenize(t);
        let mut seen = std::collections::HashSet::new();
        for p in &people {
            let got = decode(&m.probs(&x, &toks, Some(&p.bias()))).0 / VARIANT_COUNT;
            let want = decode(&style_target(&p.mix, e, 1)).0 / VARIANT_COUNT;
            if got == want {
                fit += 1;
            }
            total += 1;
            seen.insert(got);
        }
        distinct += seen.len();
    }
    println!(
        "  로봇별 MoE — 성격대로 반응: {:.1}% · 같은 말에 15명이 낸 감정 수(평균): {:.2}가지",
        fit as f32 * 100.0 / total as f32,
        distinct as f32 / 90.0
    );
    let text = "오늘 시험 망해서 기운이 없어";
    print!("  예) \"{text}\" →");
    for (i, p) in people.iter().enumerate().take(7) {
        let got = decode(&m.probs(&encode(text), &tokenize(text), Some(&p.bias()))).0;
        print!("{} {}{}", if i == 0 { "" } else { "," }, p.name, state(got).name);
    }
    println!();
}

fn save(m: &Model, path: &str) {
    if std::env::var("RLLM_SAVE").ok().as_deref() != Some("1") {
        println!("  (저장 건너뜀 — RLLM_SAVE=1 일 때만 assets 를 덮어쓴다)");
        return;
    }
    let bytes = store::encode(&Saved { model: m.clone(), learned: Vec::new(), taught: Vec::new(), affinity: Vec::new() });
    std::fs::create_dir_all("assets").expect("assets");
    std::fs::write(path, &bytes).expect("write");
    println!("  저장: {path} ({} KB)", bytes.len() / 1024);
}

/// 펫 안에 실제로 들어간 시드(assets/seed.bin)를 그대로 재 본다 — 학습 없이.
fn measure_embedded() {
    let bytes = std::fs::read("assets/seed.bin").expect("assets/seed.bin");
    let saved = store::decode(&bytes).expect("시드 형식");
    let m = saved.model;
    let new = full_corpus();
    let r = measure(&m, &new);
    println!("■ 펫에 들어간 시드 그대로 (학습 없이) — 파라미터 {} · 한 번에 계산 {}", r.params, r.active);
    println!("  학습 문장 {:.1}% · 새 문장 30 {:.1}% · 일상 상황 60 {:.1}% · 어려운 문장 100 {:.1}% · 긴 글 10 {:.0}% · 추론 {:.0}µs",
        r.train * 100.0, r.held * 100.0, r.sit * 100.0, r.hard * 100.0, r.long * 100.0, r.us);
    persona_report(&m);
    println!("  시드 파일 {} KB", bytes.len() / 1024);
}

fn main() {
    if std::env::args().any(|a| a == "seed") {
        measure_embedded();
        return;
    }
    let quick = std::env::args().any(|a| a == "quick");
    let old = seed_corpus();
    let new = full_corpus();
    println!("학습 문장: 원래 {}개 / v2 {}개 × {} 바퀴 (평가 문장은 학습에 쓰지 않음)\n", old.len(), new.len(), epochs());
    let mid1 = Config { engram: true, sparse: false, moe: false };
    let mid2 = Config { engram: true, sparse: true, moe: false };
    // (구성, v2 말뭉치를 쓰는가)
    let runs: Vec<(Config, bool)> = if quick {
        vec![(Config::FULL, true)]
    } else {
        vec![
            (Config::BASE, false),
            (mid1, false),
            (mid2, false),
            (Config::FULL, false),
            (Config::BASE, true),
            (Config::FULL, true),
        ]
    };
    let mut rows = Vec::new();
    for (cfg, v2) in runs {
        let t0 = Instant::now();
        let corpus = if v2 { &new } else { &old };
        let m = if v2 {
            // 1단계: 넓은 일상 문장(`corpus_wide`)을 뺀 말뭉치를 충분히 배운다(표가 자란다).
            let warm = rust_pet::corpus::warm_corpus();
            let mut model = train(cfg, &warm, epochs());
            // 2단계: 넓은 문장까지 포함한 전체 말뭉치를 낮은 학습률로 이어 배운다(표는 얼림).
            println!("   (이어 배우기: {}문장 × {}바퀴)", new.len(), (epochs() / 4).max(1));
            continue_train(&mut model, &new, (epochs() / 4).max(1), 0.2);
            model
        } else {
            train(cfg, corpus, epochs())
        };
        let mut r = measure(&m, corpus);
        r.label = format!("{}{}", cfg.label(), if v2 { " · v2 문장" } else { "" });
        println!("■ {} — 학습 {:.0}초", r.label, t0.elapsed().as_secs_f32());
        if cfg.moe {
            persona_report(&m);
        }
        if cfg == Config::BASE && !v2 {
            save(&m, "assets/base.bin");
        }
        if cfg == Config::FULL && v2 {
            save(&m, "assets/seed.bin");
            for &(t, e) in HELDOUT.iter().chain(SITUATION_HELDOUT).chain(HARD).chain(LONG) {
                let got = decode(&m.probs(&encode(t), &tokenize(t), None)).0 / VARIANT_COUNT;
                if got != e {
                    println!("    X \"{t}\" → {} (정답 {})", state(got * 4).emotion_name, state(e * 4).emotion_name);
                }
            }
        }
        rows.push(r);
    }
    println!("\n| 구성 | 파라미터 | 한 번에 계산 | 학습 문장 | 새 문장 30 | 일상 상황 60 | 어려운 문장 100 | 긴 글 10 | 추론 |");
    println!("|---|---|---|---|---|---|---|---|---|");
    for r in &rows {
        println!(
            "| {} | {} | {} | {:.1}% | {:.1}% | {:.1}% | {:.1}% | {:.0}% | {:.0}µs |",
            r.label, r.params, r.active, r.train * 100.0, r.held * 100.0, r.sit * 100.0, r.hard * 100.0, r.long * 100.0, r.us
        );
    }
}
