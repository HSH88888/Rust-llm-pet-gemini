//! 손으로 쓰는 작은 JSON 출력기 — 외부 크레이트 없이 Java 쪽으로 상태를 넘긴다.
//!
//! 값은 모두 신뢰할 수 있는 내부 데이터(상태 표·확률)라서, 문자열만 escape 하면 된다.

use crate::brain::Reaction;
use crate::net::top_emotions;
use crate::brain::PARAM_COUNT;
use crate::signals::{Signal, Tone};
use crate::states::{state, states, State, EMOTIONS, STATE_COUNT};
use crate::world::{World, ACTOR_COUNT, PET_COUNT};
use crate::voice;

pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn num(v: f32) -> String {
    if !v.is_finite() {
        return "0".into();
    }
    format!("{:.4}", v)
}

fn color(c: [u8; 3]) -> String {
    format!("[{},{},{}]", c[0], c[1], c[2])
}

/// 방향각을 -π..π 로 접는다.
fn wrap_pi(mut a: f32) -> f32 {
    while a > std::f32::consts::PI {
        a -= std::f32::consts::TAU;
    }
    while a < -std::f32::consts::PI {
        a += std::f32::consts::TAU;
    }
    a
}

/// 로봇 신호의 비프 패턴 [[주파수 배수, 길이(초)], ...] — Web Audio 가 그대로 연주한다.
fn pattern_json(p: &[Tone; 6], len: usize) -> String {
    let mut out = String::from("[");
    for i in 0..len.min(6) {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!("[{:.3},{:.3}]", p[i].ratio, p[i].dur));
    }
    out.push(']');
    out
}

fn signal_json(s: &Signal, prefix: &str) -> String {
    format!(
        "\"{}Code\":\"{}\",\"{}Glyph\":\"{}\",\"{}Rhythm\":\"{}\",\"{}Tone\":{},\"{}Pattern\":{}",
        prefix,
        esc(s.code),
        prefix,
        esc(s.glyph),
        prefix,
        esc(s.rhythm),
        prefix,
        num(s.tone),
        prefix,
        pattern_json(&s.pattern, s.len)
    )
}

pub fn face_json(s: &State) -> String {
    format!(
        "{{\"eye\":\"{}\",\"eyeSize\":{},\"eyeTilt\":{},\"eyeGap\":{},\"mouth\":\"{}\",\"mouthOpen\":{},\"mouthWidth\":{},\"cheek\":\"{}\",\"effect\":\"{}\",\"effectCount\":{},\"ear\":\"{}\",\"earAngle\":{},\"tail\":\"{}\",\"tailWag\":{},\"paw\":{}}}",
        s.face.eye,
        num(s.face.eye_size),
        num(s.face.eye_tilt),
        num(s.face.eye_gap),
        s.face.mouth,
        num(s.face.mouth_open),
        num(s.face.mouth_width),
        s.face.cheek,
        s.face.effect,
        s.face.effect_count,
        s.face.ear,
        num(s.face.ear_angle),
        s.face.tail,
        num(s.face.tail_wag),
        num(s.face.paw)
    )
}

pub fn motion_json(s: &State) -> String {
    format!(
        "{{\"bounce\":{},\"tremor\":{},\"breathHz\":{},\"ripple\":{},\"tilt\":{},\"spin\":{},\"blinkRate\":{}}}",
        num(s.motion.bounce),
        num(s.motion.tremor),
        num(s.motion.breath_hz),
        num(s.motion.ripple),
        num(s.motion.tilt),
        num(s.motion.spin),
        num(s.motion.blink_rate)
    )
}

pub fn state_json(s: &State) -> String {
    format!(
        "{{\"id\":{},\"name\":\"{}\",\"emotion\":\"{}\",\"variant\":\"{}\",\"emotionKey\":\"{}\",\"variantKey\":\"{}\",\"color\":{},\"accent\":{},\"bg\":{},\"face\":{},\"motion\":{}}}",
        s.id,
        esc(&s.name),
        esc(s.emotion_name),
        esc(s.variant_name),
        s.emotion_key,
        s.variant_key,
        color(s.color),
        color(s.accent),
        color(s.bg),
        face_json(s),
        motion_json(s)
    )
}

pub fn states_json() -> String {
    let table = states();
    let mut out = String::with_capacity(58_000);
    out.push('[');
    for (i, s) in table.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&state_json(s));
    }
    out.push(']');
    out
}

pub fn reaction_json(r: &Reaction) -> String {
    let s = state(r.state);
    let mood = state(r.mood_state);
    let top = top_emotions(&r.probs, 3);
    let mut tops = String::new();
    for (i, (id, p)) in top.iter().enumerate() {
        if i > 0 {
            tops.push(',');
        }
        tops.push_str(&format!(
            "{{\"id\":{},\"name\":\"{}\",\"p\":{}}}",
            id,
            esc(&state(*id).name),
            num(*p)
        ));
    }
    format!(
        "{{\"ok\":true,\"version\":\"{}\",\"state\":{},\"id\":{},\"name\":\"{}\",\"emotion\":\"{}\",\"variant\":\"{}\",\"confidence\":{},\"emotionConfidence\":{},\"color\":{},\"accent\":{},\"bg\":{},\"face\":{},\"motion\":{},\"top\":[{}],\"mood\":{},\"moodName\":\"{}\",\"learnSteps\":{},\"corrections\":{},\"praise\":{},\"learned\":{},\"inferNs\":{},\"paramCount\":{}}}",
        crate::VERSION,
        r.state,
        r.state,
        esc(&s.name),
        esc(s.emotion_name),
        esc(s.variant_name),
        num(r.confidence()),
        num(r.emotion_confidence()),
        color(s.color),
        color(s.accent),
        color(s.bg),
        face_json(s),
        motion_json(s),
        tops,
        r.mood_state,
        esc(&mood.name),
        r.learn_steps,
        r.corrections,
        r.praise,
        r.learned,
        r.infer_ns,
        PARAM_COUNT
    )
}

pub fn state_by_id_json(id: usize) -> String {
    state_json(state(id))
}

pub fn names_json() -> String {
    let mut out = String::with_capacity(3000);
    out.push('[');
    for i in 0..STATE_COUNT {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!("{{\"id\":{},\"name\":\"{}\"}}", i, esc(&state(i).name)));
    }
    out.push(']');
    out
}

/// 월드 전체(열 마리 + 심판 + 상인)를 앱에 내려준다. 펫 하나는 자기 표정과 살림을 들고 있다.
pub fn world_json(w: &World) -> String {
    let night = w.night();
    let mut pets = String::with_capacity(24_000);
    for (i, p) in w.pets.iter().enumerate() {
        if i > 0 {
            pets.push(',');
        }
        let st = state(p.state_id as usize);
        let mut friend = 0usize;
        let mut best = -1.0f32;
        for (j, a) in p.affinity.iter().enumerate() {
            if j != i && *a > best {
                best = *a;
                friend = j;
            }
        }
        // 집 안 — 가구와 지금 하는 일
        let mut furniture = String::new();
        for (k, f) in crate::econ::FURNITURE.iter().enumerate() {
            if p.wallet.has(k) {
                if !furniture.is_empty() {
                    furniture.push(',');
                }
                furniture.push_str(&format!("\"{}\"", f.1));
            }
        }
        let (act_key, act_label) = crate::world::home_activity(p, night, w.clock);
        let errand = match p.errand {
            Some(e) => format!(
                "{{\"shop\":{},\"item\":\"{}\",\"price\":{}}}",
                e.shop(),
                esc(e.name()),
                e.price()
            ),
            None => "null".to_string(),
        };
        let cheer = w.cheer_slot(i).map(|k| k as i64).unwrap_or(-1);
        // 기념품 — 놀이공원에서 받은 것들
        let mut gifts = String::new();
        for (k, g) in crate::econ::SOUVENIRS.iter().enumerate() {
            if p.souvenirs & (1 << k) != 0 {
                if !gifts.is_empty() {
                    gifts.push(',');
                }
                gifts.push_str(&format!("\"{}\"", g));
            }
        }
        // 로봇별 상세 장부 — 최근 10줄과 누적 수입·지출
        let mut ledger = String::new();
        let (mut income, mut spent) = (0i64, 0i64);
        for d in w.deals.iter().filter(|d| d.who == i) {
            if d.amount >= 0 {
                income += d.amount;
            } else {
                spent -= d.amount;
            }
        }
        // v4.1.0 — 33마리 스냅샷이라 로봇별 장부는 최근 4줄만(0.5초마다 내려가는 양을 줄인다).
        for (k, d) in w.deals.iter().filter(|d| d.who == i).rev().take(4).enumerate() {
            if k > 0 {
                ledger.push(',');
            }
            ledger.push_str(&format!(
                "{{\"clock\":{},\"kind\":\"{}\",\"item\":\"{}\",\"amount\":{},\"balance\":{}}}",
                num(d.clock),
                d.kind.key(),
                esc(&d.item),
                d.amount,
                d.balance
            ));
        }
        pets.push_str(&format!(
            "{{\"id\":{},\"name\":\"{}\",\"role\":\"{}\",\"personality\":\"{}\",\"key\":\"{}\",\"color\":{},\"accent\":{},\"x\":{},\"y\":{},\"z\":{},\"yaw\":{},\"face\":{},\"energy\":{},\"homeX\":{},\"homeZ\":{},\"atHome\":{},\"mode\":\"{}\",\"state\":{},\"confidence\":{},\"friend\":\"{}\",\"friendAffinity\":{},\"money\":{},\"worth\":{},\"deposit\":{},\"loan\":{},\"netWorth\":{},\"house\":{},\"houseName\":\"{}\",\"houseStyle\":{},\"houseStyleName\":\"{}\",\"gear\":{},\"gearName\":\"{}\",\"wins\":{},\"races\":{},\"jobs\":{},\"furniture\":[{}],\"room\":{},\"homeActivity\":\"{}\",\"homeActivityLabel\":\"{}\",\"errand\":{},\"cheerSlot\":{},\"chest\":{},\"car\":{},\"carName\":\"{}\",\"motor\":{},\"motorName\":\"{}\",\"tires\":{},\"tireName\":\"{}\",\"parts\":{},\"partsName\":\"{}\",\"carTop\":{},\"carGrip\":{},\"carAccel\":{},\"carCost\":{},\"motorCost\":{},\"tireCost\":{},\"partCost\":{},\"skill\":{},\"skillLevel\":{},\"tendency\":\"{}\",\"tendencyTag\":\"{}\",\"say\":\"{}\",\"ride\":\"{}\",\"rideLabel\":\"{}\",\"driving\":{},\"comfort\":{},\"voiceLines\":{},\"souvenirs\":[{}],\"ledger\":[{}],\"income\":{},\"spent\":{},\"hint\":\"{}\"}}",
            p.id,
            esc(p.name),
            p.role,
            esc(p.personality),
            p.key,
            color(p.color),
            color(p.accent),
            num(p.pos[0]),
            num(p.pos[1]),
            num(p.pos[2]),
            num(p.yaw),
            num(wrap_pi(p.yaw - std::f32::consts::FRAC_PI_2)),
            num(p.energy),
            num(p.home_x),
            num(p.home_z),
            p.at_home,
            p.mode.key(),
            state_json(st),
            num(p.confidence),
            esc(if friend < PET_COUNT { w.pets[friend].name } else { "-" }),
            num(best.max(0.0)),
            p.wallet.money,
            p.wallet.worth(),
            p.wallet.deposit,
            p.wallet.loan,
            p.wallet.worth(),
            p.wallet.house,
            esc(p.wallet.house_name()),
            p.wallet.style.min(9),
            esc(crate::econ::house_style_name(p.wallet.style)),
            p.wallet.gear,
            esc(p.wallet.gear_name()),
            p.wallet.wins,
            p.wallet.races,
            p.wallet.jobs,
            furniture,
            crate::econ::HOUSE_ROOM[(p.wallet.house.clamp(1, 10) - 1) as usize],
            act_key,
            esc(act_label),
            errand,
            cheer,
            crate::chest::chest_json(p, w.clock),
            p.wallet.car,
            esc(p.wallet.car_name()),
            p.wallet.motor,
            esc(p.wallet.motor_name()),
            p.wallet.tires,
            esc(p.wallet.tire_name()),
            p.wallet.parts,
            esc(p.wallet.part_name()),
            num(p.wallet.car_top_speed()),
            num(p.wallet.car_grip()),
            num(p.wallet.car_accel()),
            p.wallet.next_car_cost().unwrap_or(0),
            p.wallet.next_motor_cost().unwrap_or(0),
            p.wallet.next_tire_cost().unwrap_or(0),
            p.wallet.next_part_cost().unwrap_or(0),
            num(p.skill),
            (p.skill * 5.0).floor() as i64 + 1,
            esc(voice::profile(i).name),
            esc(voice::profile(i).tagline),
            esc(&p.say),
            p.ride.map(|r| r.key()).unwrap_or(""),
            p.ride.map(|r| r.label()).unwrap_or(""),
            p.driving,
            num(voice::home_comfort(p.wallet.house, p.wallet.furniture_count())),
            voice::expression_count(),
            gifts,
            ledger,
            income,
            spent,
            esc(&p.hint)
        ));
    }
    let mut log = String::with_capacity(2_000);
    for (i, l) in w.log.iter().enumerate() {
        if i > 0 {
            log.push(',');
        }
        log.push_str(&format!(
            "{{\"tick\":{},\"a\":{},\"b\":{},\"text\":\"{}\"}}",
            l.tick,
            l.a,
            l.b,
            esc(&l.text)
        ));
    }
    // 지금 벌어지고 있는 로봇 신호 대화 — 화면이 광신호·비프로 연출한다.
    let mut talk = String::with_capacity(1_200);
    for (i, t) in w.talks.iter().enumerate() {
        if i > 0 {
            talk.push(',');
        }
        let span = (t.until - t.started).max(0.01);
        let age = (w.clock - t.started).max(0.0);
        let progress = (age / span).clamp(0.0, 1.0);
        talk.push_str(&format!(
            "{{\"seq\":{},\"fromId\":{},\"toId\":{},\"fromName\":\"{}\",\"toName\":\"{}\",\"kind\":\"{}\",\"signalType\":\"{}\",\"decoded\":\"{}\",\"decodedEmotion\":{},\"decodedKey\":\"{}\",{},\"replyType\":\"{}\",{},\"age\":{},\"span\":{},\"progress\":{}}}",
            t.seq,
            t.from,
            t.to,
            esc(w.pets[t.from].name),
            esc(w.pets[t.to].name),
            t.kind,
            t.signal.kind,
            EMOTIONS[t.decoded % EMOTIONS.len()],
            t.decoded,
            crate::states::EMOTION_KEYS[t.decoded % EMOTIONS.len()],
            signal_json(&t.signal, "signal"),
            t.reply.kind,
            signal_json(&t.reply, "reply"),
            num(age),
            num(span),
            num(progress)
        ));
    }
    // ---- 왼쪽 트랙 1:1 내기 — 화면이 주자 위치·응원·판정을 중계한다.
    let race = match &w.race {
        None => "null".to_string(),
        Some(r) => {
            let mut bets = String::new();
            for (i, b) in r.bets.iter().enumerate() {
                if i > 0 {
                    bets.push(',');
                }
                let name = if b.who < w.pets.len() {
                    w.pets[b.who].name
                } else {
                    "-"
                };
                bets.push_str(&format!(
                    "{{\"who\":{},\"name\":\"{}\",\"on\":{},\"amount\":{}}}",
                    b.who,
                    esc(name),
                    b.on,
                    b.amount
                ));
            }
            format!(
                "{{\"seq\":{},\"phase\":\"{}\",\"kind\":\"{}\",\"kindLabel\":\"{}\",\"laps\":{},\"aId\":{},\"bId\":{},\"aName\":\"{}\",\"bName\":\"{}\",\"stake\":{},\"progressA\":{},\"progressB\":{},\"laneA\":{},\"laneB\":{},\"lapA\":{},\"lapB\":{},\"speedA\":{},\"speedB\":{},\"leader\":{},\"leadChanges\":{},\"kickedA\":{},\"kickedB\":{},\"gap\":{},\"t\":{},\"proposer\":{},\"note\":\"{}\",\"winnerId\":{},\"bets\":[{}]}}",
                r.seq,
                r.phase.key(),
                r.kind.key(),
                r.kind.label(),
                r.laps,
                r.a,
                r.b,
                esc(w.pets[r.a].name),
                esc(w.pets[r.b].name),
                r.stake,
                num(r.progress[0].min(r.laps as f32)),
                num(r.progress[1].min(r.laps as f32)),
                num(r.lanes[0]),
                num(r.lanes[1]),
                r.lap_no(0),
                r.lap_no(1),
                num(r.speed[0]),
                num(r.speed[1]),
                r.racer(r.leader as usize),
                r.lead_changes,
                r.kicked[0],
                r.kicked[1],
                num((r.progress[0] - r.progress[1]).abs() * r.kind.lap_len()),
                num(r.t),
                r.proposer,
                esc(&r.note),
                match r.winner {
                    Some(win) => format!("{}", r.racer(win as usize)),
                    None => "-1".to_string(),
                },
                bets
            )
        }
    };
    // ---- 그랑프리(4~8마리 · 자동차 40~50바퀴) — 출전·진행·결승을 중계한다(v4.1.0).
    let grand = match &w.grand_prix {
        None => "null".to_string(),
        Some(g) => {
            let mut rows = String::new();
            for (k, id) in g.entrants.iter().enumerate() {
                if k > 0 {
                    rows.push(',');
                }
                rows.push_str(&format!(
                    "{{\"id\":{},\"name\":\"{}\",\"lane\":{},\"progress\":{},\"lap\":{},\"speed\":{},\"prize\":{}}}",
                    id,
                    esc(w.pets[*id].name),
                    num(g.lane(k)),
                    num(g.progress[k].min(g.laps as f32)),
                    g.lap_no(k),
                    num(g.speed.get(k).copied().unwrap_or(0.0)),
                    g.prize(k.min(g.count().saturating_sub(1)))
                ));
            }
            format!(
                "{{\"seq\":{},\"phase\":\"{}\",\"kind\":\"{}\",\"kindLabel\":\"{}\",\"laps\":{},\"count\":{},\"entry\":{},\"purse\":{},\"sponsor\":{},\"fee\":{},\"progressLeader\":{},\"leadChanges\":{},\"winnerId\":{},\"note\":\"{}\",\"entrants\":[{}]}}",
                g.seq,
                g.phase.key(),
                g.kind.key(),
                g.kind.label(),
                g.laps,
                g.count(),
                g.entry,
                g.purse(),
                g.sponsor,
                g.fee(),
                g.leader(),
                g.lead_changes,
                g.finish.first().map(|k| g.entrants[*k].to_string()).unwrap_or("-1".to_string()),
                esc(&g.note),
                rows
            )
        }
    };
    // ---- 카메라 초점 — 그랑프리가 막 열리면 출발선(심판 자리)으로 부드럽게 옮기라는 신호.
    //      시상식이 열리면 그보다 우선해 포디움으로 카메라를 옮긴다(v4.1.2).
    let focus = match (&w.ceremony, &w.grand_prix) {
        (Some(c), _) if c.t < 1.5 => format!(
            "{{\"kind\":\"podium\",\"seq\":{},\"x\":{},\"z\":{},\"refX\":{},\"refZ\":{}}}",
            c.seq,
            num(crate::layout::PODIUM_X),
            num(crate::layout::PODIUM_Z + 1.0),
            num(crate::layout::PODIUM_X),
            num(crate::layout::PODIUM_Z)
        ),
        (_, Some(g)) if g.phase == crate::econ::Phase::Call && g.t < 8.0 => {
            let (fx, fz) = g.kind.start(0);
            let (rx, rz) = crate::layout::referee_post();
            format!(
                "{{\"kind\":\"grandprix\",\"seq\":{},\"x\":{},\"z\":{},\"refX\":{},\"refZ\":{}}}",
                g.seq,
                num((fx + rx) * 0.5),
                num((fz + rz) * 0.5),
                num(rx),
                num(rz)
            )
        }
        _ => "null".to_string(),
    };
    // ---- 시상식 — 우승자가 포디움에 오르는 몇 초(v4.1.2).
    let ceremony = match &w.ceremony {
        None => "null".to_string(),
        Some(c) => {
            let mut pod = String::new();
            for (place, id) in c.podium.iter().take(3).enumerate() {
                if place > 0 {
                    pod.push(',');
                }
                let (x, y, z, yaw) = crate::layout::podium_step(place);
                let name = w.pets.get(*id).map(|p| p.name).unwrap_or("-");
                pod.push_str(&format!(
                    "{{\"id\":{},\"name\":\"{}\",\"place\":{},\"x\":{},\"y\":{},\"z\":{},\"yaw\":{}}}",
                    id,
                    esc(name),
                    place + 1,
                    num(x),
                    num(y),
                    num(z),
                    num(yaw)
                ));
            }
            format!(
                "{{\"kind\":\"{}\",\"seq\":{},\"label\":\"{}\",\"laps\":{},\"t\":{},\"duration\":{},\"winnerId\":{},\"winnerName\":\"{}\",\"prize\":{},\"x\":{},\"z\":{},\"yaw\":{},\"podium\":[{}]}}",
                c.kind,
                c.seq,
                esc(c.label),
                c.laps,
                num(c.t),
                num(c.duration),
                c.winner,
                esc(w.pets.get(c.winner).map(|p| p.name).unwrap_or("-")),
                c.prize,
                num(crate::layout::PODIUM_X),
                num(crate::layout::PODIUM_Z),
                num(crate::layout::podium_yaw()),
                pod
            )
        }
    };

    // ---- 거래 장부(최근 것이 앞) · 가게별 장사 기록
    let mut deals = String::with_capacity(6_000);
    for (k, d) in w.deals.iter().rev().take(40).enumerate() {
        if k > 0 {
            deals.push(',');
        }
        let who = d.who.min(w.pets.len() - 1);
        let other = d.other.min(w.pets.len() - 1);
        deals.push_str(&format!(
            "{{\"seq\":{},\"clock\":{},\"kind\":\"{}\",\"who\":{},\"whoName\":\"{}\",\"other\":{},\"otherName\":\"{}\",\"shop\":{},\"shopName\":\"{}\",\"item\":\"{}\",\"amount\":{},\"balance\":{}}}",
            d.seq,
            num(d.clock),
            d.kind.key(),
            d.who,
            esc(w.pets[who].name),
            d.other,
            esc(w.pets[other].name),
            d.shop.map(|v| v as i64).unwrap_or(-1),
            esc(d.shop.map(|v| crate::layout::SHOPS[(v as usize).min(crate::layout::SHOP_COUNT - 1)].name).unwrap_or("")),
            esc(&d.item),
            d.amount,
            d.balance
        ));
    }
    let mut shops = String::with_capacity(800);
    for (k, sp) in crate::layout::SHOPS.iter().enumerate() {
        if k > 0 {
            shops.push(',');
        }
        let book = w.shop_books[k];
        let last = w
            .deals
            .iter()
            .rev()
            .find(|d| d.shop == Some(k as u8))
            .map(|d| format!("{} · {}", w.pets[d.who.min(w.pets.len() - 1)].name, d.item))
            .unwrap_or_default();
        // 가게에서 실제로 파는 품목 — 화면 목록과 경제 값이 같은 표에서 나온다.
        let mut goods_list = String::new();
        for (gi, (name, price, effect)) in crate::econ::shop_goods(k).into_iter().enumerate() {
            if gi > 0 {
                goods_list.push(',');
            }
            goods_list.push_str(&format!(
                "{{\"name\":\"{}\",\"price\":{},\"effect\":\"{}\"}}",
                esc(name),
                price,
                esc(&effect)
            ));
        }
        shops.push_str(&format!(
            "{{\"id\":{},\"name\":\"{}\",\"kind\":\"{}\",\"revenue\":{},\"sales\":{},\"last\":\"{}\",\"open\":{},\"goods\":[{}]}}",
            k,
            esc(sp.name),
            sp.kind.key(),
            book.revenue,
            book.sales,
            esc(&last),
            !night,
            goods_list
        ));
    }
    // ---- 마지막으로 들은 말과 그 이유
    let heard = match &w.heard {
        None => "null".to_string(),
        Some(h) => {
            let mut cues = String::new();
            for (k, (word, e, neg)) in h.cues.iter().enumerate() {
                if k > 0 {
                    cues.push(',');
                }
                cues.push_str(&format!(
                    "{{\"word\":\"{}\",\"emotion\":\"{}\",\"negated\":{}}}",
                    esc(word),
                    EMOTIONS[*e % EMOTIONS.len()],
                    neg
                ));
            }
            let mut top = String::new();
            for (k, (e, p)) in h.top.iter().enumerate() {
                if k > 0 {
                    top.push(',');
                }
                top.push_str(&format!(
                    "{{\"emotion\":\"{}\",\"p\":{}}}",
                    EMOTIONS[*e % EMOTIONS.len()],
                    num(*p)
                ));
            }
            let recalled = match &h.recalled {
                Some((t, sim, who)) => format!(
                    "{{\"text\":\"{}\",\"similarity\":{},\"pet\":{}}}",
                    esc(t),
                    num(*sim),
                    who.map(|v| v as i64).unwrap_or(-1)
                ),
                None => "null".to_string(),
            };
            format!(
                "{{\"text\":\"{}\",\"cues\":[{}],\"top\":[{}],\"recalled\":{}}}",
                esc(&h.text),
                cues,
                top,
                recalled
            )
        }
    };
    let hour = w.hour();
    // 공장이 만든 물건별 재고·생산·사용량
    let mut factory_items = String::new();
    for (k, item) in crate::econ::FACTORY_ITEMS.iter().enumerate() {
        if k > 0 {
            factory_items.push(',');
        }
        factory_items.push_str(&format!(
            "{{\"name\":\"{}\",\"stock\":{},\"made\":{},\"used\":{}}}",
            item, w.factory_stock[k], w.factory_made[k], w.factory_used[k]
        ));
    }
    let (work_count, play_count) = w.activity_split();
    let j = format!(
        "{{\"ok\":true,\"version\":\"{}\",\"layoutVersion\":8,\"tick\":{},\"clock\":{},\"selected\":{},\"radius\":{},\"homeRadius\":{},\"parkRadius\":{},\"track\":{{\"radius\":{},\"lap\":{}}},\"time\":{{\"hour\":{},\"daylight\":{},\"night\":{},\"sky\":\"{}\"}},\"race\":{},\"shop\":{{\"visits\":{},\"revenue\":{}}},\"factory\":{{\"vault\":{},\"sales\":{},\"dividends\":{},\"workers\":{},\"merchant\":{},\"wages\":{},\"production\":{},\"items\":[{}]}},\"park\":{{\"visits\":{},\"revenue\":{},\"ticket\":{}}},\"happiness\":{},\"activity\":{{\"work\":{},\"play\":{}}},\"power\":{{\"kw\":{},\"demand\":{},\"ratio\":{},\"supplyRate\":{},\"gen\":{},\"sold\":{},\"bought\":{},\"vault\":{},\"income\":{},\"cost\":{},\"dividends\":{},\"wages\":{}}},\"bank\":{{\"capital\":{},\"deposits\":{},\"loans\":{},\"interest\":{}}},\"shops\":[{}],\"deals\":[{}],\"support\":{},\"heard\":{},\"racesRun\":{},\"totalWorth\":{},\"totalMoney\":{},\"summary\":\"{}\",\"toast\":\"{}\",\"pets\":[{}],\"log\":[{}],\"talk\":[{}],\"paramCount\":{}}}",
        crate::VERSION,
        w.tick,
        num(w.clock),
        w.selected,
        num(crate::world::WORLD_RADIUS),
        num(crate::world::HOUSE_RX),
        num(crate::layout::HOUSE_RZ * crate::layout::PARK_K),
        num(crate::layout::TRACK_RADIUS),
        num(crate::econ::LAP_LENGTH),
        num(hour),
        num(crate::world::daylight(hour)),
        night,
        crate::world::sky_phase(hour),
        race,
        w.shop_visits,
        w.shop_revenue,
        w.factory_vault,
        w.factory_sales,
        w.dividends_paid,
        crate::world::VILLAGER_COUNT,
        w.merchant_fees,
        w.factory_wages,
        w.production_total,
        factory_items,
        w.park_visits,
        w.park_revenue,
        crate::econ::PARK_TICKET,
        num(w.happiness()),
        work_count,
        play_count,
        num(w.power_kw),
        num(w.demand_kw),
        num(w.power_ratio),
        num(if w.power_samples > 0 { (w.power_ratio_sum / w.power_samples as f64) as f32 } else { 1.0 }),
        w.power_gen,
        w.power_sold,
        w.power_bought,
        w.coop_vault,
        w.coop_income,
        w.coop_cost,
        w.coop_dividends,
        w.coop_wages,
        w.bank_capital,
        w.pets.iter().map(|p| p.wallet.deposit).sum::<i64>(),
        w.pets.iter().map(|p| p.wallet.loan).sum::<i64>(),
        w.bank_interest,
        shops,
        deals,
        w.support_total,
        heard,
        w.races_run,
        w.total_worth(),
        w.total_money(),
        esc(&w.summary()),
        esc(w.toast_note.as_deref().unwrap_or("")),
        pets,
        log,
        talk,
        PARAM_COUNT
    );
    // 그랑프리·시상식·카메라 초점은 상점 앞에 끼워 넣는다(거대한 format! 문자열을 건드리지 않게).
    j.replacen(
        "\"shop\":{",
        &format!(
            "\"grand\":{},\"focus\":{},\"ceremony\":{},{}",
            grand, focus, ceremony, "\"shop\":{"
        ),
        1,
    )
}

/// 화면이 처음 한 번 받는 장면 정보 — 마을 배치와 가슴 LED 프레임 표.
pub fn scene_json() -> String {
    format!(
        "{{\"ok\":true,\"layout\":{},\"chest\":{}}}",
        crate::layout::layout_json(),
        crate::chest::chest_table_json()
    )
}

pub fn error_json(msg: &str) -> String {
    format!("{{\"ok\":false,\"error\":\"{}\"}}", esc(msg))
}

pub fn stats_json(learn_steps: u32, corrections: u32, praise: u32, mood: usize, learned: bool) -> String {
    format!(
        "{{\"ok\":true,\"learnSteps\":{},\"corrections\":{},\"praise\":{},\"mood\":{},\"moodName\":\"{}\",\"learned\":{},\"states\":{},\"paramCount\":{},\"version\":\"{}\"}}",
        learn_steps,
        corrections,
        praise,
        mood,
        esc(&state(mood).name),
        learned,
        STATE_COUNT,
        PARAM_COUNT,
        crate::VERSION
    )
}

pub fn version_json() -> String {
    format!(
        "{{\"ok\":true,\"name\":\"rust-pet\",\"version\":\"{}\",\"states\":{},\"inputs\":{},\"hidden\":{},\"outputs\":{},\"params\":{}}}",
        crate::VERSION,
        STATE_COUNT,
        crate::brain::INPUT_DIM,
        crate::brain::HIDDEN,
        crate::net::OUT,
        PARAM_COUNT
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_quotes_and_controls() {
        assert_eq!(esc("a\"b"), "a\\\"b");
        assert_eq!(esc("a\\b"), "a\\\\b");
        assert_eq!(esc("줄\n바꿈"), "줄\\n바꿈");
        assert_eq!(esc("\u{1}"), "\\u0001");
    }

    #[test]
    fn state_json_has_every_parameter_group() {
        let j = state_json(state(0));
        for key in [
            "\"id\":0",
            "\"name\":\"기쁨·살짝\"",
            "\"color\":[255,207,98]",
            "\"face\":{",
            "\"eye\":\"happy_arc\"",
            "\"motion\":{",
            "\"breathHz\"",
        ] {
            assert!(j.contains(key), "missing {key} in {j}");
        }
    }

    #[test]
    fn all_120_states_are_in_the_list() {
        let j = states_json();
        assert!(j.starts_with('['));
        assert!(j.ends_with(']'));
        for id in 0..120 {
            assert!(j.contains(&format!("\"id\":{id},")), "id {id}");
        }
        // 대략적인 크기 — 앱이 한 번에 받아도 부담 없음
        assert!(j.len() < 120_000, "{}", j.len());
    }

    #[test]
    fn reaction_json_is_wellformed_enough_for_the_app() {
        let mut b = crate::brain::PetBrain::in_memory();
        let r = b.react("오늘 너무 좋아!");
        let j = reaction_json(&r);
        assert!(j.contains("\"ok\":true"));
        assert!(j.contains("\"face\":{"));
        assert!(j.contains("\"top\":["));
        assert!(j.contains("\"learned\":false"));
        assert!(j.contains("\"paramCount\":374768"));
        // 중괄호 짝이 맞는지
        let mut depth = 0i32;
        let mut in_str = false;
        let mut esc = false;
        for c in j.chars() {
            if in_str {
                if esc {
                    esc = false;
                } else if c == '\\' {
                    esc = true;
                } else if c == '"' {
                    in_str = false;
                }
                continue;
            }
            match c {
                '"' => in_str = true,
                '{' | '[' => depth += 1,
                '}' | ']' => depth -= 1,
                _ => {}
            }
            assert!(depth >= 0, "unbalanced: {j}");
        }
        assert_eq!(depth, 0);
    }

    #[test]
    fn world_json_carries_the_robot_signal_dialogue() {
        let mut w = World::new();
        w.pets[0].pos = [0.0, 0.0, 0.0];
        w.pets[1].pos = [0.4, 0.0, 0.0];
        w.pets[0].energy = 0.85;
        w.meet_once(0, 1);
        let j = world_json(&w);
        for key in [
            "\"talk\":[",
            "\"fromId\":",
            "\"toId\":",
            "\"signalType\":",
            "\"signalCode\":",
            "\"signalGlyph\":",
            "\"signalPattern\":[[",
            "\"replyCode\":",
            "\"replyPattern\":[[",
            "\"decoded\":",
            "\"progress\":",
            "\"face\":",
        ] {
            assert!(j.contains(key), "missing {key}");
        }
        // 패턴은 4~6음짜리 [[배수,길이],...] 배열이다.
        let at = j.find("\"signalPattern\":").expect("pattern");
        let tail = &j[at..];
        let end = tail.find("]]").map(|e| e + 2).expect("array end");
        let arr = &tail[..end];
        let notes = arr.matches("],[").count() + 1;
        assert!((4..=6).contains(&notes), "notes {notes}: {arr}");
    }

    #[test]
    fn world_json_reports_the_track_race_and_the_shop() {
        let mut w = World::new();
        for i in 0..PET_COUNT {
            w.pets[i].energy = 1.0;
            for j in 0..PET_COUNT {
                w.pets[i].affinity[j] = 0.9;
            }
        }
        let mut started = false;
        for _ in 0..400 {
            w.race_cool = 0.0;
            if w.try_race_proposal(1, 5) {
                started = true;
                break;
            }
        }
        assert!(started, "내기가 열려야 한다");
        let j = world_json(&w);
        for key in [
            "\"race\":{",
            "\"phase\":\"call\"",
            "\"stake\":",
            "\"progressA\":",
            "\"bets\":[",
            "\"track\":{",
            "\"leader\":",
            "\"leadChanges\":",
            "\"shop\":{",
            "\"shops\":[",
            "\"deals\":[",
            "\"time\":{",
            "\"totalWorth\":",
        ] {
            assert!(j.contains(key), "missing {key}");
        }
        // 살림이 로봇마다 실린다 — 10마리 + 심판 + 상인
        for key in ["\"money\":", "\"house\":", "\"gear\":", "\"races\":", "\"role\":"] {
            assert_eq!(j.matches(key).count(), ACTOR_COUNT, "{key}");
        }
        assert!(j.contains("\"role\":\"referee\""));
        assert!(j.contains("\"role\":\"merchant\""));
        assert!(j.contains("\"money\":10000000"));
        assert!(j.contains("\"houseName\":\"텐트\""));
        // 가게 5곳·집 안·가슴 창
        assert_eq!(j.matches("\"revenue\":").count(), 8, "상가 전체 1 + 가게 6 + 놀이공원 1");
        for key in ["\"furniture\":[", "\"homeActivity\":", "\"chest\":{", "\"errand\":", "\"cheerSlot\":", "\"carName\":", "\"partsName\":", "\"skill\":", "\"ledger\":[", "\"souvenirs\":["] {
            assert_eq!(j.matches(key).count(), ACTOR_COUNT, "{key}");
        }
    }

    #[test]
    fn world_json_has_all_ten_pets_and_a_log() {
        let mut w = World::new();
        w.hear(&mut crate::brain::PetBrain::in_memory(), "안녕");
        let j = world_json(&w);
        assert!(j.contains("\"ok\":true"));
        assert_eq!(j.matches("\"personality\":").count(), ACTOR_COUNT);
        assert_eq!(j.matches("\"state\":{").count(), ACTOR_COUNT);
        // v1.2.0 마을 — 집 좌표와 '집에서 쉬는 중' 상태가 함께 내려간다.
        assert_eq!(j.matches("\"homeX\":").count(), ACTOR_COUNT);
        assert_eq!(j.matches("\"atHome\":").count(), ACTOR_COUNT);
        assert!(j.contains("\"radius\":118"), "{}", &j[..120]);
        assert!(j.contains("\"heard\":{\"text\":\"안녕\""), "들은 말과 이유가 실린다");
        for name in ["모모", "루루", "코코", "보리", "나나", "토토", "깜이", "별이", "두두", "포포"] {
            assert!(j.contains(name), "missing {name}");
        }
        let mut depth = 0i32;
        let mut in_str = false;
        let mut esc = false;
        for c in j.chars() {
            if in_str {
                if esc {
                    esc = false;
                } else if c == '\\' {
                    esc = true;
                } else if c == '"' {
                    in_str = false;
                }
                continue;
            }
            match c {
                '"' => in_str = true,
                '{' | '[' => depth += 1,
                '}' | ']' => depth -= 1,
                _ => {}
            }
            assert!(depth >= 0, "unbalanced world json");
        }
        assert_eq!(depth, 0);
    }

    #[test]
    fn version_json_reports_shape() {
        let j = version_json();
        assert!(j.contains("\"states\":120"));
        assert!(j.contains("\"inputs\":656"));
        assert!(j.contains("\"hidden\":96"));
        assert!(j.contains("\"params\":374768"));
    }

    // ---------------------------------------------------------------- 엄격한 JSON 검사

    /// 아주 엄격한 JSON 문법 검사기 — 앱의 `MiniJson` 과 같은 규칙으로 읽는다.
    ///
    /// `{`·`[` 의 **쉼표가 하나만 빠져도** 실패한다. v2.3.0 에서 로봇 객체의 키 사이
    /// 쉼표가 빠진 바람에 앱이 첫 화면에서 죽었으므로, 이제 화면에 나가는 JSON 은
    /// 전부 이 검사기를 통과해야 한다.
    fn strict_json(text: &str) -> Result<(), String> {
        struct P<'a> {
            s: &'a [u8],
            i: usize,
        }
        impl<'a> P<'a> {
            fn ws(&mut self) {
                while self.i < self.s.len()
                    && matches!(self.s[self.i], b' ' | b'\t' | b'\n' | b'\r')
                {
                    self.i += 1;
                }
            }

            fn value(&mut self) -> Result<(), String> {
                self.ws();
                let c = *self.s.get(self.i).ok_or_else(|| {
                    format!("값이 있어야 할 자리({}번째)에서 끝났다", self.i)
                })?;
                match c {
                    b'{' => self.object(),
                    b'[' => self.array(),
                    b'"' => self.string(),
                    b't' => self.literal("true"),
                    b'f' => self.literal("false"),
                    b'n' => self.literal("null"),
                    b'-' | b'0'..=b'9' => self.number(),
                    other => Err(format!("{}번째 글자 {:?} 는 값이 될 수 없다", self.i, other as char)),
                }
            }

            fn literal(&mut self, want: &str) -> Result<(), String> {
                if self.s[self.i..].starts_with(want.as_bytes()) {
                    self.i += want.len();
                    Ok(())
                } else {
                    Err(format!("{} 가 아니다({}번째)", want, self.i))
                }
            }

            fn number(&mut self) -> Result<(), String> {
                let start = self.i;
                while self.i < self.s.len()
                    && matches!(self.s[self.i], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9')
                {
                    self.i += 1;
                }
                if self.i == start {
                    Err(format!("{}번째에 숫자가 없다", start))
                } else {
                    Ok(())
                }
            }

            fn string(&mut self) -> Result<(), String> {
                self.i += 1;
                while self.i < self.s.len() {
                    match self.s[self.i] {
                        b'\\' => self.i += 2,
                        b'"' => {
                            self.i += 1;
                            return Ok(());
                        }
                        _ => self.i += 1,
                    }
                }
                Err("문자열이 닫히지 않았다".to_string())
            }

            fn object(&mut self) -> Result<(), String> {
                self.i += 1;
                self.ws();
                if self.s.get(self.i) == Some(&b'}') {
                    self.i += 1;
                    return Ok(());
                }
                loop {
                    self.ws();
                    if self.s.get(self.i) != Some(&b'"') {
                        return Err(format!(
                            "{}번째: 키는 문자열이어야 한다(앞의 쉼표가 빠졌을 수 있다)",
                            self.i
                        ));
                    }
                    self.string()?;
                    self.ws();
                    if self.s.get(self.i) != Some(&b':') {
                        return Err(format!("{}번째: 키 뒤에 ':' 가 없다", self.i));
                    }
                    self.i += 1;
                    self.value()?;
                    self.ws();
                    match self.s.get(self.i) {
                        Some(b',') => self.i += 1,
                        Some(b'}') => {
                            self.i += 1;
                            return Ok(());
                        }
                        _ => {
                            return Err(format!(
                                "{}번째: 값 뒤에 ',' 나 '}}' 가 없다(쉼표가 빠졌을 수 있다)",
                                self.i
                            ))
                        }
                    }
                }
            }

            fn array(&mut self) -> Result<(), String> {
                self.i += 1;
                self.ws();
                if self.s.get(self.i) == Some(&b']') {
                    self.i += 1;
                    return Ok(());
                }
                loop {
                    self.value()?;
                    self.ws();
                    match self.s.get(self.i) {
                        Some(b',') => self.i += 1,
                        Some(b']') => {
                            self.i += 1;
                            return Ok(());
                        }
                        _ => {
                            return Err(format!(
                                "{}번째: 배열 원소 뒤에 ',' 나 ']' 가 없다",
                                self.i
                            ))
                        }
                    }
                }
            }
        }

        let mut p = P { s: text.as_bytes(), i: 0 };
        p.value()?;
        p.ws();
        if p.i != p.s.len() {
            return Err(format!("{}번째에 남는 글자가 있다", p.i));
        }
        Ok(())
    }

    /// 검사기 자체가 쉼표 빠짐을 실제로 잡아내는지 먼저 확인한다.
    #[test]
    fn the_strict_checker_catches_a_missing_comma() {
        assert!(strict_json("{\"a\":1,\"b\":[]}").is_ok());
        assert!(strict_json("[1,2,3]").is_ok());
        assert!(strict_json("{}").is_ok());
        assert!(strict_json("\"가\"").is_ok());
        assert!(strict_json("{\"a\":1 \"b\":2}").is_err(), "쉼표 빠짐을 못 잡는다");
        assert!(strict_json("{\"a\" 1}").is_err());
        assert!(strict_json("[1 2]").is_err());
        assert!(strict_json("{} {}").is_err(), "뒤에 붙은 글자를 못 잡는다");
    }

    /// 앱 첫 화면이 읽는 월드 JSON — 어떤 생활 단계에서도 문법이 온전해야 한다.
    #[test]
    fn world_json_is_strict_json_at_every_life_stage() {
        let mut w = World::new();
        for step in 0..160 {
            w.tick(0.5);
            if step % 10 == 0 || step == 159 {
                let j = world_json(&w);
                strict_json(&j).unwrap_or_else(|e| {
                    let at = j.len().min(400);
                    panic!("{step}번째 틱의 월드 JSON 이 깨졌다: {e}\n앞부분: {}", &j[..at])
                });
            }
        }
        // 말을 걸고·고르고·가르친 뒤의 응답도 같은 형식이어야 한다.
        let mut brain = crate::brain::PetBrain::in_memory();
        strict_json(&world_json(&w)).expect("말 걸기 전");
        w.hear(&mut brain, "안녕");
        strict_json(&world_json(&w)).unwrap_or_else(|e| panic!("말을 건 뒤: {e}"));
    }

    /// 화면이 쓰는 나머지 JSON(상태 목록·반응·버전)도 같은 규칙을 지킨다.
    #[test]
    fn every_json_the_app_reads_is_strict() {
        strict_json(&states_json()).unwrap_or_else(|e| panic!("상태 목록: {e}"));
        strict_json(&version_json()).unwrap_or_else(|e| panic!("버전: {e}"));
        let mut b = crate::brain::PetBrain::in_memory();
        let r = b.react("오늘 너무 좋아!");
        strict_json(&reaction_json(&r)).unwrap_or_else(|e| panic!("반응: {e}"));
    }
}
