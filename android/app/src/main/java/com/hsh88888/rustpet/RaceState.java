package com.hsh88888.rustpet;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/** 왼쪽 트랙에서 벌어지는 1:1 내기 한 판 — 주자·진행도·응원·판정. */
public final class RaceState {
    public long seq;
    /** call(트랙으로 이동) | run(달리는 중) | done(판정) */
    public String phase = "";
    public int aId = -1;
    public int bId = -1;
    public String aName = "";
    public String bName = "";
    public long stake;
    public float progressA;
    public float progressB;
    public String note = "";
    public int winnerId = -1;
    /** 응원 투자한 로봇 수 */
    public int bets;

    public static RaceState parse(Object root) {
        Map<String, Object> m = MiniJson.asObject(root);
        RaceState r = new RaceState();
        r.seq = MiniJson.l(m.get("seq"), 0L);
        r.phase = MiniJson.str(m.get("phase"), "");
        r.aId = MiniJson.i(m.get("aId"), -1);
        r.bId = MiniJson.i(m.get("bId"), -1);
        r.aName = MiniJson.str(m.get("aName"), "");
        r.bName = MiniJson.str(m.get("bName"), "");
        r.stake = MiniJson.l(m.get("stake"), 0L);
        r.progressA = MiniJson.f(m.get("progressA"), 0f);
        r.progressB = MiniJson.f(m.get("progressB"), 0f);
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

    /** 화면 아래 한 줄 — "🏁 루루 vs 토토 · 판돈 45만 · 32% / 28%" */
    public String line() {
        if (finished()) {
            return "🏁 " + note;
        }
        StringBuilder b = new StringBuilder("🏁 ");
        b.append(aName).append(" vs ").append(bName);
        if (stake > 0) b.append(" · 판돈 ").append(WorldPet.won(stake));
        if (bets > 0) b.append(" · 응원 ").append(bets).append("명");
        if (running()) {
            b.append(" · ").append(Math.round(progressA * 100)).append("% / ")
                    .append(Math.round(progressB * 100)).append("%");
        } else {
            b.append(" · 트랙으로 이동 중");
        }
        return b.toString();
    }

    /** 자산표 아래 요약용 — 응원 목록 이름까지 필요하면 여기서 늘린다. */
    public List<String> betLines() {
        return new ArrayList<>();
    }
}
