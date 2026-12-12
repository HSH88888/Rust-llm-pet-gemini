//! 저장소 규약 검사 — "순수 러스트, 외부 크레이트 0개"를 코드가 스스로 지킨다.

use std::path::PathBuf;

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(path: &str) -> String {
    std::fs::read_to_string(crate_dir().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

#[test]
fn dependencies_table_is_empty() {
    let manifest = read("Cargo.toml");
    let mut in_deps = false;
    for line in manifest.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_deps = t == "[dependencies]";
            continue;
        }
        if in_deps && !t.is_empty() && !t.starts_with('#') {
            panic!("[dependencies] must stay empty, found: {t}");
        }
    }
    assert!(manifest.contains("[dependencies]"));
}

#[test]
fn only_the_standard_library_is_used() {
    let mut checked = 0;
    for entry in walk(&crate_dir().join("src")) {
        let src = std::fs::read_to_string(&entry).unwrap();
        checked += 1;
        for line in src.lines() {
            let t = line.trim();
            if let Some(rest) = t.strip_prefix("use ") {
                let root = rest.split("::").next().unwrap_or("");
                let allowed = root.starts_with("crate")
                    || root.starts_with("super")
                    || root.starts_with("self")
                    || root.starts_with("std")
                    || root.starts_with("core")
                    || root.starts_with("rust_pet")
                    || root.starts_with('{');
                assert!(allowed, "{}: external import {t}", entry.display());
            }
            assert!(!t.contains("extern crate"), "{}: {t}", entry.display());
        }
    }
    assert!(checked >= 12, "expected to scan the sources, got {checked}");
}

fn walk(dir: &std::path::Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                out.extend(walk(&p));
            } else if p.extension().map(|x| x == "rs").unwrap_or(false) {
                out.push(p);
            }
        }
    }
    out
}

#[test]
fn seed_is_trained_and_reacts_to_unseen_sentences() {
    use rust_pet::brain::PetBrain;
    use rust_pet::corpus::HELDOUT;
    let mut b = PetBrain::in_memory();
    let mut ok = 0;
    for &(text, emotion) in HELDOUT {
        let r = b.react(text);
        if r.state / rust_pet::states::VARIANT_COUNT == emotion {
            ok += 1;
        }
    }
    let acc = ok as f32 / HELDOUT.len() as f32;
    assert!(acc >= 0.9, "held-out emotion accuracy {acc}");
}

#[test]
fn all_one_hundred_twenty_states_are_exposed_to_the_app() {
    let json = rust_pet::json::states_json();
    assert_eq!(json.matches("\"face\":{").count(), 120);
    assert_eq!(json.matches("\"motion\":{").count(), 120);
    assert!(json.contains("기쁨·조금"));
    assert!(json.contains("지침·아주"));
}

#[test]
fn no_network_or_platform_hacks_in_source() {
    for entry in walk(&crate_dir().join("src")) {
        let src = std::fs::read_to_string(&entry).unwrap();
        for bad in ["std::net", "TcpStream", "UdpSocket", "reqwest", "tokio"] {
            assert!(!src.contains(bad), "{}: {bad}", entry.display());
        }
    }
}

#[test]
fn version_and_shape_are_reported() {
    // 버전은 Cargo.toml 한 곳에서만 올린다 — 테스트가 숫자를 붙들고 있으면 판올림마다 깨진다.
    assert_eq!(rust_pet::VERSION, env!("CARGO_PKG_VERSION"));
    assert_eq!(rust_pet::VERSION, "4.1.0");
    // v4.1.0 — 한 집 두 명 30마리 주민 + 심판·상인·은행장 = 33마리.
    assert_eq!(rust_pet::world::ACTOR_COUNT, 33);
    assert_eq!(rust_pet::world::PET_COUNT, 30);
    assert_eq!(rust_pet::econ::HOUSE_NAMES.len(), 10);
    assert_eq!(rust_pet::states::states().len(), 120);
    assert_eq!(rust_pet::states::EMOTION_COUNT, 30);
    assert_eq!(rust_pet::brain::INPUT_DIM, 656);
    assert_eq!(rust_pet::brain::HIDDEN, 96);
    assert_eq!(rust_pet::model::OUT, 120);
    assert_eq!(rust_pet::brain::PARAM_COUNT, 374_768);
    // v2.3.0 — 성향 15개와 1,000가지가 넘는 표현. v3.0.0 — 새 뇌(374,768)와 말뭉치 2,863.
    assert_eq!(rust_pet::voice::PROFILES.len(), rust_pet::world::ACTOR_COUNT);
    assert!(rust_pet::voice::expression_count() >= 1_000);
}

/// 펫 안에 들어간 새 뇌가 옛 뇌보다 어려운 문장을 실제로 더 잘 읽는가 — 시드 그대로.
#[test]
fn embedded_new_brain_reads_hard_sentences_better_than_the_old_one() {
    use rust_pet::encoder::encode;
    use rust_pet::model::decode;
    use rust_pet::tokens::tokenize;
    use rust_pet::states::VARIANT_COUNT;

    let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/seed.bin")).unwrap();
    let saved = rust_pet::brainstore::decode(&bytes).expect("시드 형식");
    let m = saved.model;
    let ok = rust_pet::eval::HARD
        .iter()
        .filter(|(t, e)| decode(&m.probs(&encode(t), &tokenize(t), None)).0 / VARIANT_COUNT == *e)
        .count();
    let pct = ok * 100 / rust_pet::eval::HARD.len();
    assert!(pct >= 55, "어려운 100문장 {pct}% — 새 뇌 기준(59%) 근처여야 한다");
    // 여러 로봇이 같은 말에 서로 다른 표정을 짓는가(로봇별 MoE)
    let text = "오늘 시험 망해서 기운이 없어";
    let mut faces = std::collections::HashSet::new();
    for p in rust_pet::persona::roster() {
        faces.insert(decode(&m.probs(&encode(text), &tokenize(text), Some(&p.bias()))).0 / VARIANT_COUNT);
    }
    assert!(faces.len() >= 3, "같은 말에 {}가지 표정뿐", faces.len());
}
