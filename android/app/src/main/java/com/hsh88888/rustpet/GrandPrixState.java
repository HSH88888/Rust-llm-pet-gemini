package com.hsh88888.rustpet;

import java.util.List;
import java.util.Map;

/**
 * 그랑프리 한 판 — 4~8마리 · 자동차 40~50바퀴 · 심판 판정 · 상금(v4.1.0).
 *
 * <p>1:1 내기({@link RaceState})와 달리 여럿이 함께 달린다. 화면(Three.js)이 이미
 * 출전 로봇을 트랙에 세우므로, 여기서는 장부·알림에 한 줄로 보여 줄 요약만 만든다.</p>
 */
public final class GrandPrixState {
    public String phase = "";
    public String kindLabel = "";
    public int laps = 0;
    public int count = 0;
    public long purse;
    public String note = "";
    public int leader = 0;
    public int winnerId = -1;
    /** 출전 로봇 이름·바퀴·상금 */
    public List<Object> entrants;

    public static GrandPrixState parse(Object root) {
        if (!(root instanceof Map)) return null;
        Map<String, Object> m = MiniJson.asObject(root);
        GrandPrixState g = new GrandPrixState();
        g.phase = MiniJson.str(m.get("phase"), "");
        g.kindLabel = MiniJson.str(m.get("kindLabel"), "그랑프리");
        g.laps = MiniJson.i(m.get("laps"), 0);
        g.count = MiniJson.i(m.get("count"), 0);
        g.purse = MiniJson.l(m.get("purse"), 0L);
        g.note = MiniJson.str(m.get("note"), "");
        g.leader = MiniJson.i(m.get("progressLeader"), 0);
        g.winnerId = MiniJson.i(m.get("winnerId"), -1);
        g.entrants = MiniJson.asArray(m.get("entrants"));
        return g.count > 0 ? g : null;
    }

    /** 장부·알림에 붙는 한 줄. */
    public String line() {
        String where = "call".equals(phase) ? "출발 준비" : "run".equals(phase) ? "달리는 중" : "시상";
        StringBuilder b = new StringBuilder();
        b.append("🏁 그랑프리 · ").append(kindLabel).append(" · ").append(count).append("마리 · ")
                .append(laps).append("바퀴 (").append(where).append(")");
        if (note != null && !note.isEmpty()) b.append(" — ").append(note);
        if (purse > 0) b.append(" · 상금 ").append(money(purse));
        return b.toString();
    }

    private static String money(long v) {
        if (v >= 100_000_000L) return (v / 100_000_000L) + "억";
        if (v >= 10_000L) return (v / 10_000L) + "만";
        return String.valueOf(v);
    }
}
