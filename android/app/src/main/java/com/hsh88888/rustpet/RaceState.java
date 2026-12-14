package com.hsh88888.rustpet;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/**
 * 1:1 경기 한 판 — 맨몸 달리기(타원 트랙) 또는 자동차 레이싱(S자 서킷).
 * 주자·바퀴·진행도·응원·판정.
 */
public final class RaceState {
    public long seq;
    /** call(트랙으로 이동) | run(달리는 중) | done(판정) */
    public String phase = "";
    /** foot | car */
    public String kind = "foot";
    public String kindLabel = "맨몸 달리기";
    public int laps = 1;
    public int aId = -1;
    public int bId = -1;
    public String aName = "";
    public String bName = "";
    public long stake;
    public float progressA;
    public float progressB;
    public int lapA = 1;
    public int lapB = 1;
    public float speedA;
    public float speedB;
    public String note = "";
    public int winnerId = -1;
    public int bets;

    public static RaceState parse(Object root) {
        Map<String, Object> m = MiniJson.asObject(root);
        RaceState r = new RaceState();
        r.seq = MiniJson.l(m.get("seq"), 0L);
        r.phase = MiniJson.str(m.get("phase"), "");
        r.kind = MiniJson.str(m.get("kind"), "foot");
        r.kindLabel = MiniJson.str(m.get("kindLabel"), "맨몸 달리기");
        r.laps = MiniJson.i(m.get("laps"), 1);
        r.aId = MiniJson.i(m.get("aId"), -1);
        r.bId = MiniJson.i(m.get("bId"), -1);
        r.aName = MiniJson.str(m.get("aName"), "");
        r.bName = MiniJson.str(m.get("bName"), "");
        r.stake = MiniJson.l(m.get("stake"), 0L);
        r.progressA = MiniJson.f(m.get("progressA"), 0f);
        r.progressB = MiniJson.f(m.get("progressB"), 0f);
        r.lapA = MiniJson.i(m.get("lapA"), 1);
        r.lapB = MiniJson.i(m.get("lapB"), 1);
        r.speedA = MiniJson.f(m.get("speedA"), 0f);
        r.speedB = MiniJson.f(m.get("speedB"), 0f);
        r.note = MiniJson.str(m.get("note"), "");
        r.winnerId = MiniJson.i(m.get("winnerId"), -1);
        r.bets = MiniJson.asArray(m.get("bets")).size();
        return r;
    }

    public boolean involves(int petId) {
        return petId == aId || petId == bId;
    }

    public boolean running() {
        return "run".equals(phase);
    }

    public boolean finished() {
        return "done".equals(phase);
    }

    private static int pct(float progress, int laps) {
        float lap = progress - (float) Math.floor(progress);
        return Math.round(lap * 100);
    }

    /** 한 줄 — "🏁 🚗 루루 vs 토토 · 45바퀴 · 판돈 45만 · 32% / 28%" */
    public String line() {
        String car = "car".equals(kind) ? "🚗 " : "🏃 ";
        if (finished()) return "🏁 " + car + note;
        StringBuilder b = new StringBuilder("🏁 ").append(car);
        b.append(aName).append(" vs ").append(bName);
        b.append(" · ").append(kindLabel);
        if (laps > 1) b.append(" ").append(laps).append("바퀴");
        if (stake > 0) b.append(" · 판돈 ").append(WorldPet.won(stake));
        if (bets > 0) b.append(" · 응원 ").append(bets).append("명");
        if (running()) {
            if (laps > 1) {
                b.append(" · ").append(lapA).append("바퀴 ").append(pct(progressA, laps)).append("%")
                        .append(" / ").append(lapB).append("바퀴 ").append(pct(progressB, laps)).append("%");
            } else {
                b.append(" · ").append(pct(progressA, laps)).append("% / ").append(pct(progressB, laps)).append("%");
            }
        } else {
            b.append(" · 출발선으로 이동 중");
        }
        return b.toString();
    }

    public List<String> betLines() {
        return new ArrayList<>();
    }
}
