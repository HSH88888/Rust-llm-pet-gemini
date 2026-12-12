//! 태양광 협동조합 경제 72시간 시뮬레이션 — 전/후 비교표를 낸다(APK 에는 안 들어간다).
//!
//!     cargo run --release --bin coop_sim -- [시간] [dt]
//!
//! 전(前) = 태양광 없이 v2.4 방식(전기 걱정 없이 공장이 돌고, 협동조합 배당 없음).
//! 후(後) = 태양광 11열 → 배전실 → 공장 수전실, 남는 전기는 협동조합이 사들이고
//!          그 수익을 로봇 15마리에 노동·출자 비중으로 나눈다.

use rust_pet::world::World;

fn gini(values: &[f64]) -> f64 {
    let n = values.len();
    if n == 0 {
        return 0.0;
    }
    let mut v = values.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let sum: f64 = v.iter().sum();
    if sum <= 0.0 {
        return 0.0;
    }
    let mut acc = 0.0;
    for (i, x) in v.iter().enumerate() {
        acc += (i as f64 + 1.0) * x;
    }
    2.0 * acc / (n as f64 * sum) - (n as f64 + 1.0) / n as f64
}

fn run(hours: f32, dt: f32, solar: bool) -> Vec<String> {
    let mut w = World::new();
    w.solar_enabled = solar;
    w.time_override = Some(6.0); // 아침 6시에 시작해 시뮬레이션 시계로 밤낮을 겪는다
    let day_ticks = (86_400.0 / dt) as usize;
    let mut out = Vec::new();
    let mut worst = f64::MAX;
    let mut bankrupt_days = 0;
    let mut work_sum = 0.0;
    let mut play_sum = 0.0;
    let mut samples = 0u64;
    let mut max_div_share = 0.0f64;
    let mut div_total = 0i64;
    for day in 1..=(hours / 24.0).ceil() as usize {
        for k in 0..day_ticks {
            // 시뮬레이션 시계가 하루를 돌게 한다(앱에서는 실제 시각).
            w.time_override = Some((6.0 + w.clock / 3600.0) % 24.0);
            w.tick(dt);
            if k % 30 == 0 {
                let (a, b) = w.activity_split();
                work_sum += a as f64;
                play_sum += b as f64;
                samples += 1;
            }
        }
        let villagers: Vec<&rust_pet::world::Pet> = w.pets.iter().filter(|p| p.role == "villager").collect();
        let worth: Vec<f64> = villagers.iter().map(|p| p.wallet.worth() as f64).collect();
        let money: Vec<f64> = villagers.iter().map(|p| p.wallet.money as f64).collect();
        let poor = villagers.iter().filter(|p| p.wallet.money < rust_pet::econ::POOR_LINE).count();
        let very_poor = villagers.iter().filter(|p| p.wallet.money < 0 || p.wallet.worth() < 0).count();
        if very_poor > 0 {
            bankrupt_days += 1;
        }
        for m in &money {
            if *m < worst && *m > 0.0 {
                worst = *m;
            }
        }
        let avg = money.iter().sum::<f64>() / money.len().max(1) as f64;
        let (work_avg, play_avg) = (work_sum / samples.max(1) as f64, play_sum / samples.max(1) as f64);
        let supply = if w.power_samples > 0 { w.power_ratio_sum / w.power_samples as f64 } else { 1.0 };
        let richest = villagers.iter().max_by_key(|p| p.wallet.money).map(|p| p.wallet.money).unwrap_or(0);
        let _ = richest;
        out.push(format!(
            "{}일차 | 행복 {:.3} | 평균 잔고 {:>10} | 최저 {:>9} | 가난(50만↓) {} | 자산 Gini {:.3} | 일 {}%·여가 {}% | 전력 자급 {:.0}% | 협동조합 수입 {:<10} 비용 {:<9} 배당 {:<10} 금고 {:>9} | 축전 {:.0} kWh | 공장 생산 {}",
            day,
            w.happiness(),
            rust_pet::econ::short_money(avg as i64),
            rust_pet::econ::short_money(worst.max(0.0) as i64),
            poor,
            gini(&worth),
            (work_avg * 100.0 / (work_avg + play_avg).max(1.0)) as usize,
            (play_avg * 100.0 / (work_avg + play_avg).max(1.0)) as usize,
            supply.min(1.0) * 100.0,
            rust_pet::econ::short_money(w.coop_income),
            rust_pet::econ::short_money(w.coop_cost),
            rust_pet::econ::short_money(w.coop_dividends),
            rust_pet::econ::short_money(w.coop_vault),
            w.power_stored / 3600.0,
            rust_pet::econ::short_money(w.production_total)
        ));
        // 배당이 한 로봇에 몰리지 않는지 — 이번 날 받은 배당의 최대 비중
        let day_div: i64 = w.coop_last.iter().sum();
        if day_div > 0 {
            let top = *w.coop_last.iter().max().unwrap_or(&0);
            max_div_share = max_div_share.max(top as f64 / day_div as f64);
        }
        div_total += day_div;
        let _ = div_total;
    }
    // 마지막 배당의 로봇별 몫과 잔고 — 한 곳에 몰리지 않는지 눈으로 본다.
    let mut per = String::from("로봇별 |");
    for (i, p) in w.pets.iter().enumerate().filter(|(_, p)| p.role == "villager") {
        per.push_str(&format!(
            " {}(배당 {}·잔고 {})",
            p.name,
            rust_pet::econ::short_money(w.coop_last[i]),
            rust_pet::econ::short_money(p.wallet.money)
        ));
    }
    out.push(per);
    // v4.1.0 — 그랑프리(4~8마리 · 20~30바퀴)도 함께 센다.
    let gp_prize = w.grand_prizes_paid;
    let gp_top = w.grand_best_prize;
    out.push(format!(
        "그랑프리 | {}판 · 출전 {}마리 · 참가비+후원금 상금 {} · 우승 상금 최대 {} · 후원 {}",
        w.grands_run,
        w.grands_run as usize * 6,
        rust_pet::econ::short_money(gp_prize),
        rust_pet::econ::short_money(gp_top),
        rust_pet::econ::short_money(w.grand_sponsor_total)
    ));
    out.push(format!(
        "합계 | 파산일 {} · 협동조합 배당 {} (한 로봇 최대 {:.0}%) · 태양광 알바 품삯 {} · 전력 판매 {:.0} kW·h · 구입 {:.0} kW·h · 발전 {:.0} kW·h · 축전 방전 {:.0} kW·h",
        bankrupt_days,
        rust_pet::econ::short_money(w.coop_dividends),
        max_div_share * 100.0,
        rust_pet::econ::short_money(w.coop_wages),
        w.power_sold / 3.6,
        w.power_bought / 3.6,
        w.power_gen / 3.6,
        w.power_discharged / 3.6
    ));
    out
}

fn main() {
    let hours: f32 = std::env::args().nth(1).and_then(|v| v.parse().ok()).unwrap_or(72.0);
    let dt: f32 = std::env::args().nth(2).and_then(|v| v.parse().ok()).unwrap_or(2.0);
    println!("== 전(前): 태양광 없이 v2.4 방식 ==");
    let before = run(hours, dt, false);
    for line in &before {
        println!("{line}");
    }
    println!("\n== 후(後): 태양광 협동조합 v3.0.0 ==");
    let after = run(hours, dt, true);
    for line in &after {
        println!("{line}");
    }
}
