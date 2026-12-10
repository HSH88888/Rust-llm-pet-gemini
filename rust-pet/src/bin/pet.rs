//! PC용 펫 CLI — 말을 걸면 어떤 표정을 짓는지 바로 볼 수 있다.
//!
//!     cargo run --release --bin pet -- "오늘 진짜 기분 좋아"
//!     cargo run --release --bin pet -- --teach 73 "블루베리 파이"
//!     cargo run --release --bin pet -- --repl

use std::io::{self, BufRead, Write};

use rust_pet::brain::{PetBrain, Reaction};
use rust_pet::net::{top_emotions, OUT};
use rust_pet::states::{state, states};
use rust_pet::world::World;

fn print_reaction(r: &Reaction) {
    let s = state(r.state);
    let tops = top_emotions(&r.probs, 3)
        .into_iter()
        .map(|(id, p)| format!("{} 감정 {:.1}%", state(id).name, p * 100.0))
        .collect::<Vec<_>>()
        .join(" · ");
    println!(
        "  반응: {}  (id {}, 감정 {:.1}% / 상태 {:.1}%)\n  다음: {}\n  기분: {} · 추론 {:.3}ms · 학습 {}회(교정 {}·칭찬 {})",
        s.name,
        s.id,
        r.emotion_confidence() * 100.0,
        r.confidence() * 100.0,
        tops,
        state(r.mood_state).name,
        r.infer_ns as f64 / 1_000_000.0,
        r.learn_steps,
        r.corrections,
        r.praise
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut brain = PetBrain::in_memory();

    if args.is_empty() || args[0] == "--demo" {
        println!("🐾 rust-pet v{} — 120개 상태, 파라미터 {}개\n", rust_pet::VERSION, brain.param_count());
        for line in [
            "안녕",
            "오늘 진짜 기분 좋아!",
            "너무 슬프고 힘들어",
            "이게 뭐야?",
            "졸려 죽겠어...",
            "헐, 대박",
            "나 지금 화났어",
            "괜찮아, 토닥토닥",
            "누구세요?",
        ] {
            println!("“{line}”");
            print_reaction(&brain.react(line));
            println!();
        }
        println!("상태 120개: {} … {}", states()[0].name, states()[119].name);
        return;
    }

    if args[0] == "--world" {
        let text = if args.len() > 1 {
            args[1..].join(" ")
        } else {
            "오늘 너무 졸려 죽겠어".to_string()
        };
        let mut brain = PetBrain::in_memory();
        let mut w = World::new();
        println!("🐾 10마리 3D 월드 — \"{text}\"");
        w.hear(&mut brain, &text);
        for p in &w.pets {
            println!(
                "  {:<4} {:<6} → {:<10} (x {:+.2}, z {:+.2})",
                p.name,
                p.personality,
                state(p.state_id as usize).name,
                p.pos[0],
                p.pos[2]
            );
        }
        for _ in 0..40 {
            w.tick(1.0);
        }
        println!("\n30초 생활 후 교류:");
        for l in w.log.iter().rev().take(6).collect::<Vec<_>>().into_iter().rev() {
            println!("  · {}", l.text);
        }
        println!("\n요약: {}", w.summary());
        return;
    }

    if args[0] == "--json" {
        // 화면(Three.js) 개발·검증용: 대화가 벌어진 순간의 월드 JSON 한 장을 그대로 내보낸다.
        let mut w = World::new();
        for _ in 0..8 {
            w.tick(0.5);
        }
        for _ in 0..8 {
            w.pets[0].pos = [-1.80, 0.0, 0.60];
            w.pets[1].pos = [-1.05, 0.0, 1.15];
            w.pets[3].pos = [1.70, 0.0, -0.90];
            w.pets[4].pos = [2.30, 0.0, -1.40];
            w.tick(0.5);
        }
        println!("{}", rust_pet::json::world_json(&w));
        return;
    }

    if args[0] == "--table" {
        println!("| id | 상태 | 색 | 눈 | 입 | 볼 | 이펙트 | 귀 | 꼬리 | 바운스 | 떨림 | 호흡Hz | 파동 |");
        println!("|---:|---|---|---|---|---|---|---|---|---:|---:|---:|---:|");
        for s in states() {
            println!(
                "| {} | {} | #{:02X}{:02X}{:02X} | {} {:.2} | {} {:.2} | {} | {} ×{} | {} {:.0}° | {} {:.2} | {:.2} | {:.2} | {:.2} | {:.2} |",
                s.id,
                s.name,
                s.color[0], s.color[1], s.color[2],
                s.face.eye, s.face.eye_size,
                s.face.mouth, s.face.mouth_open,
                s.face.cheek,
                s.face.effect, s.face.effect_count,
                s.face.ear, s.face.ear_angle,
                s.face.tail, s.face.tail_wag,
                s.motion.bounce, s.motion.tremor, s.motion.breath_hz, s.motion.ripple
            );
        }
        return;
    }

    if args[0] == "--why" {
        let text = args[1..].join(" ");
        let mut infer_ns = 0u64;
        let p = brain.predict(&text, &mut infer_ns);
        println!("“{text}”");
        for e in 0..10 {
            let sum: f32 = p[e * 10..e * 10 + 10].iter().sum();
            let best = (e * 10..e * 10 + 10)
                .max_by(|a, b| p[*a].partial_cmp(&p[*b]).unwrap())
                .unwrap();
            println!(
                "  {:<4} {:5.1}%  (최고 {})",
                states()[e * 10].emotion_name,
                sum * 100.0,
                state(best).name
            );
        }
        println!("  추론 {:.3}ms", infer_ns as f64 / 1_000_000.0);
        return;
    }

    if args[0] == "--teach" {
        let id: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
        let text = args.get(2).cloned().unwrap_or_else(|| "안녕".to_string());
        println!("“{text}” → {}", state(id).name);
        print_reaction(&brain.learn_reaction(&text, id));
        println!("다시 들으면:");
        print_reaction(&brain.react(&text));
        return;
    }

    if args[0] == "--praise" {
        let text = args.get(1).cloned().unwrap_or_else(|| "안녕".to_string());
        print_reaction(&brain.praise(&text));
        return;
    }

    if args[0] == "--repl" {
        println!("말을 걸어 보세요. :teach <0-99> <문장> / :praise / :reset / :quit");
        let stdin = io::stdin();
        let mut pending: Option<String> = None;
        for line in stdin.lock().lines() {
            let line = match line {
                Ok(l) => l,
                Err(_) => break,
            };
            let line = line.trim().to_string();
            if line.is_empty() {
                continue;
            }
            if line == ":quit" || line == ":q" {
                break;
            }
            if line == ":reset" {
                brain.reset();
                println!("  시드 상태로 되돌렸습니다.");
                continue;
            }
            if line == ":praise" {
                if let Some(t) = &pending {
                    print_reaction(&brain.praise(t));
                } else {
                    println!("  먼저 말을 걸어 주세요.");
                }
                continue;
            }
            if let Some(rest) = line.strip_prefix(":teach ") {
                let mut parts = rest.splitn(2, ' ');
                let id: usize = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
                if let Some(t) = parts.next() {
                    println!("“{t}” → {}", state(id).name);
                    print_reaction(&brain.learn_reaction(t, id));
                    pending = Some(t.to_string());
                } else {
                    println!("  사용법: :teach <0-99> <문장>");
                }
                continue;
            }
            pending = Some(line.clone());
            print_reaction(&brain.react(&line));
            let _ = io::stdout().flush();
        }
        return;
    }

    let text = args.join(" ");
    let r = brain.react(&text);
    println!("“{text}”");
    print_reaction(&r);
    // 확률 배열 길이 확인(컴파일 타임 상수와 일치)
    debug_assert_eq!(r.probs.len(), OUT);
}
