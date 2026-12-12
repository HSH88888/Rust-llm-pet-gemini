//! 두뇌 자기개선 표 — antigravity 하이브리드(경계 탐색 + Holdout 게이트 + EWC)를
//! 펫 뇌에 그대로 돌려 **정확도 변화**를 찍는다(APK 에는 안 들어간다).
//!
//!     cargo run --release --bin brain_selfplay -- [라운드] [경계문장수] [λ]

use rust_pet::brain::PetBrain;
use rust_pet::corpus::{HELDOUT, SEEDS};
use rust_pet::eval::{HARD, LONG};
use rust_pet::states::{EMOTION_COUNT, VARIANT_COUNT};

fn emotion_of(b: &PetBrain, text: &str) -> usize {
    let p = b.predict(text, &mut 0);
    let mut sums = [0.0f32; EMOTION_COUNT];
    for (i, v) in p.iter().enumerate() {
        sums[i / VARIANT_COUNT] += *v;
    }
    let mut best = 0;
    for i in 1..EMOTION_COUNT {
        if sums[i] > sums[best] {
            best = i;
        }
    }
    best
}

fn accuracy(b: &PetBrain, set: &[(&str, usize)]) -> f32 {
    let hit = set.iter().filter(|(t, e)| emotion_of(b, t) == *e).count();
    hit as f32 / set.len().max(1) as f32
}

fn main() {
    let rounds: usize = std::env::args().nth(1).and_then(|v| v.parse().ok()).unwrap_or(2);
    let limit: usize = std::env::args().nth(2).and_then(|v| v.parse().ok()).unwrap_or(48);
    let lambda: f32 = std::env::args().nth(3).and_then(|v| v.parse().ok()).unwrap_or(0.18);

    let mut b = PetBrain::in_memory();
    // 일주일쯤 로봇과 말을 섞은 상태를 흉내 낸다 — 사용자가 가르친 문장 12개.
    // (가르친 문장이 없으면 경계 탐색은 씨앗 문장만으로 돌아 보강할 것이 거의 없다.)
    let lessons: [(&str, usize); 12] = [
        ("오늘 퇴근길에 비를 맞았어", 23),
        ("새로 산 운동화가 발에 딱 맞아", 7),
        ("옆집 강아지가 꼬리를 흔들었어", 0),
        ("보고서가 산더미야", 29),
        ("친구가 생일 케이크를 사 줬어", 3),
        ("버스가 또 지각했어", 28),
        ("창밖에 눈이 소복이 쌓였어", 11),
        ("발표를 무사히 끝냈어", 4),
        ("손톱을 물어뜯을 만큼 긴장돼", 1),
        ("고양이가 무릎에 올라왔어", 2),
        ("냉장고가 텅 비었어", 15),
        ("동생이 내 옷을 말없이 입고 나갔어", 24),
    ];
    for (text, emotion) in lessons {
        b.teach_pet(0, text, emotion * VARIANT_COUNT + 1);
    }
    println!("== 펫 뇌 자기개선 (라운드 {rounds} · 경계문장 {limit} · EWC λ {lambda}) ==");
    println!("파라미터 {} · 가르친 문장 {}", b.param_count(), b.taught_len());
    let rows: [(&str, &[(&str, usize)]); 4] = [
        ("씨앗(학습에 쓴 문장)", SEEDS),
        ("쉬운 평가(HELDOUT)", HELDOUT),
        ("어려운 평가(HARD)", HARD),
        ("긴 글(LONG)", LONG),
    ];
    let before: Vec<f32> = rows.iter().map(|(_, s)| accuracy(&b, s)).collect();
    let r = b.self_improve(rounds, limit, lambda);
    let after: Vec<f32> = rows.iter().map(|(_, s)| accuracy(&b, s)).collect();

    println!();
    println!("| 평가 세트 | 문장 수 | 전 | 후 | 변화 |");
    println!("|---|---:|---:|---:|---:|");
    for (i, (name, set)) in rows.iter().enumerate() {
        println!(
            "| {} | {} | {:.1}% | {:.1}% | {:+.1}%p |",
            name,
            set.len(),
            before[i] * 100.0,
            after[i] * 100.0,
            (after[i] - before[i]) * 100.0
        );
    }
    let s = &r.self_play;
    println!();
    println!(
        "경계 탐색: {}문장 · 보강 {}회 · 확신 {:.3} → {:.3} · 경계 통과 {} → {}",
        s.probes, s.fixed, s.margin_before, s.margin_after, s.probes_ok_before, s.probes_ok_after
    );
    println!(
        "가장 헷갈리는 감정 쌍: {}번 ↔ {}번 (혼동 {:.2})",
        s.closest_pair.0, s.closest_pair.1, s.closest_pair.2
    );
    println!(
        "Holdout 게이트: {} (어려운 {:.1}% → {:.1}% · 쉬운 {:.1}% → {:.1}%) · EWC λ {:.2} (보호 가중치 {})",
        if r.gate.accepted { "받아들임" } else { "되돌림" },
        r.gate.holdout_before * 100.0,
        r.gate.holdout_after * 100.0,
        r.gate.easy_before * 100.0,
        r.gate.easy_after * 100.0,
        r.ewc_lambda,
        r.ewc_params
    );
    println!("{}", PetBrain::describe_self_improve(&r));
}
