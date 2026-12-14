package com.hsh88888.rustpet;

import java.util.List;
import java.util.Map;

/**
 * 경기 뒤 시상식 — 우승자가 포디움에 오르는 몇 초(v4.1.2).
 *
 * <p>3D 화면(pet3d.js)이 포디움·트로피·꽃가루를 그리는 동안, 여기서는 장부·알림에
 * "🏆 시상식 — 우승 ○○ · 45바퀴" 한 줄을 만들기 위한 값만 받는다.</p>
 */
public final class CeremonyState {
    /** race | grand */
    public String kind = "";
    public long seq;
    /** "자동차 레이싱" / "자동차 그랑프리" */
    public String label = "";
    public int laps;
    public int winnerId = -1;
    public String winnerName = "";
    public long prize;
    /** 흐른 시간·전체 길이(초) */
    public float t;
    public float duration;
    /** 1·2·3위 (place 순서) */
    public List<Object> podium;

    public static CeremonyState parse(Object root) {
        if (!(root instanceof Map)) return null;
        Map<String, Object> m = MiniJson.asObject(root);
        CeremonyState c = new CeremonyState();
        c.kind = MiniJson.str(m.get("kind"), "");
        if (c.kind.isEmpty()) return null;
        c.seq = MiniJson.l(m.get("seq"), 0L);
        c.label = MiniJson.str(m.get("label"), "레이싱");
        c.laps = MiniJson.i(m.get("laps"), 0);
        c.winnerId = MiniJson.i(m.get("winnerId"), -1);
        c.winnerName = MiniJson.str(m.get("winnerName"), "");
        c.prize = MiniJson.l(m.get("prize"), 0L);
        c.t = MiniJson.f(m.get("t"), 0f);
        c.duration = MiniJson.f(m.get("duration"), 0f);
        c.podium = MiniJson.asArray(m.get("podium"));
        return c.winnerId >= 0 ? c : null;
    }

    /** 지금 시상식 중인가 — 화면에 알리는 한 줄. */
    public String line() {
        StringBuilder b = new StringBuilder("🏆 시상식 — ");
        b.append(label.isEmpty() ? "레이싱" : label);
        b.append(" 우승 ").append(winnerName.isEmpty() ? "-" : winnerName);
        if (laps > 0) b.append(" · ").append(laps).append("바퀴 완주");
        if (prize > 0) b.append(" · 상금 ").append(WorldPet.won(prize));
        b.append(" · 포디움에서 트로피를 들어 올려요");
        return b.toString();
    }
}
