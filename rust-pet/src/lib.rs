//! 🐾 rust-pet — 말은 하지 않고, 듣고, 표정으로 답하는 순수 러스트 120-상태 감정 펫.
//!
//! * [`states`] — 30감정 × 4강도 = 120개 상태(이름·색·표정·귀/꼬리·움직임)
//! * [`encoder`] — 한국어 글자/자모 n-gram + 감정 단서 656차원 귀
//! * [`net`] — 옛 뇌(656→64→120, 64,248 파라미터) — 비교용으로 남긴다
//! * [`brain`] — 즉각 반응, 기분 관성, Cross-Entropy 즉석 학습, 저장/복원
//! * [`world`] — 3D 공간의 로봇 마을: 성향·이동·친밀도·감정 전염·생활 틱
//! * [`econ`] — 마을 경제: 지갑·두 종류 경주·상가·차고·수리소·놀이공원·공장 생산 배당
//! * [`voice`] — 로봇 성향(8축 벡터)과 1,000가지가 넘는 한국어 표현 엔진
//! * [`brain_v2`] — 새 뇌(n-gram 표 · Sparse Attention · 로봇별 MoE, 파라미터 374,768)
//! * 3D 마을은 앱의 Three.js(WebView)가 그린다 — 좌표·생활·경제·판단만 러스트가 맡는다.
//!
//! 외부 크레이트는 0개다. `Cargo.toml` 의 `[dependencies]` 가 비어 있어야 한다.

pub mod brain;
pub mod brain_v2;
pub mod brainstore;
pub mod chest;
pub mod corpus;
pub mod corpus_extra;
pub mod corpus_twist;
pub mod corpus_wide;
pub mod econ;
pub mod encoder;
pub mod engram;
pub mod eval;
pub mod model;
pub mod persona;
pub mod tokens;
pub mod json;
pub mod layout;
pub mod lexicon;
pub mod net;
pub mod rng;
pub mod selfplay;
pub mod signals;
pub mod states;
pub mod store;
pub mod teacher;
pub mod voice;
pub mod world;

#[cfg(any(target_os = "android", feature = "jni-host", test))]
pub mod jni;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// 외부 크레이트 없이 컴파일되는지 스스로 확인하는 컴파일 타임 표식.
pub const PURE_STD_ONLY: bool = true;

#[cfg(test)]
mod smoke_tests {
    use super::*;

    #[test]
    fn whole_pipeline_runs() {
        let mut b = brain::PetBrain::in_memory();
        let r = b.react("안녕, 오늘 좀 피곤하지");
        let j = json::reaction_json(&r);
        assert!(j.contains("\"state\":"));
        assert_eq!(states::states().len(), 120);
        assert_eq!(net::Net::zeros().param_count(), net::PARAM_COUNT);
    }

    #[test]
    fn state_ids_line_up_with_emotions() {
        assert_eq!(states::state(97).name, "삐짐·조금");
        assert_eq!(states::state(97).emotion, 24);
    }
}
