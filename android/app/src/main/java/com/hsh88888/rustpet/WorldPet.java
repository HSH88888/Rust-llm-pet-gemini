package com.hsh88888.rustpet;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/**
 * 3D 월드에 사는 로봇 한 마리 — 위치·성향·지금 표정·살림(돈·집·부품·자동차·튜닝·전적)과
 * 인벤토리(가구·기념품), 최근 거래 장부.
 */
public final class WorldPet {
    public int id;
    public String name = "";
    public String personality = "";
    /** villager | referee | merchant | banker */
    public String role = "villager";
    public String key = "";
    public int[] color = {255, 196, 140};
    public int[] accent = {255, 235, 200};
    public float x;
    public float y;
    public float z;
    public float yaw;
    public float energy = 0.5f;
    public float confidence;
    /** 이 로봇의 개인 보금자리(집 앞마당) 좌표와 '집에서 쉬는 중' 여부 */
    public float homeX;
    public float homeZ;
    public boolean atHome;
    /** idle | shop | job | bank | garage | tune | park */
    public String mode = "idle";
    public String friend = "";
    public float friendAffinity;
    public String hint = "";
    public PetState state = new PetState();

    // ---- 살림
    public long money;
    public long worth;
    /** 1 텐트 … 10 스마트 타워 */
    public int house = 1;
    public String houseName = "텐트";
    /** 0 없음 / 1 운동화 / 2 터보칩 / 3 부스터 / 4 워프코어 */
    public int gear;
    public String gearName = "없음";
    public int wins;
    public int races;
    public int jobs;
    public long deposit;
    public long loan;

    // ---- 로봇 부품 · 자동차(v2.0)
    public int parts;
    public String partsName = "기본 관절";
    public int car;
    public String carName = "걸어 다님";
    public int motor;
    public String motorName = "순정 모터";
    public int tires;
    public String tireName = "순정 타이어";
    /** 지금 성능 — 최고 속도(m/s) · 코너링(g) · 가속(m/s²) (v4.1.4) */
    public float carTop;
    public float carGrip;
    public float carAccel;
    /** 다음 단계 값(원) — 0 이면 더 올릴 수 없다 */
    public long carCost;
    public long motorCost;
    public long tireCost;
    public long partCost;
    /** LLM 학습 숙련도 0..1 과 표시용 등급(1..6) */
    public float skill;
    public int skillLevel = 1;
    /** 성향 이름(예: "호기심 탐험가")과 한 줄 소개 — 1,000가지 표현의 말투를 정한다 */
    public String tendency = "";
    public String tendencyTag = "";
    /** 지금 하고 있는 한마디(1,000가지 표현 중 고른 문장) */
    public String say = "";
    /** 타고 있는 놀이기구 키(coaster/ferris/carousel)와 이름 — 안 타고 있으면 빈 문자열 */
    public String ride = "";
    public String rideLabel = "";
    /** 집에서 느끼는 만족감 0..1 — 집 등급·가구가 좋을수록 크다 */
    public float comfort;
    /** 이 엔진이 만들 수 있는 표현 수(1,000 이상) */
    public int voiceLines;
    /** 놀이공원에서 받은 기념품 */
    public final List<String> souvenirs = new ArrayList<>();
    /** 최근 거래 장부 */
    public final List<Deal> ledger = new ArrayList<>();
    public long income;
    public long spent;
    /** 보유 가구 이름 */
    public final List<String> furniture = new ArrayList<>();

    /** 장부 한 줄. */
    public static final class Deal {
        public String kind = "";
        public String item = "";
        public long amount;
        public long balance;
        public float clock;

        public String line() {
            String sign = amount >= 0 ? "+" : "-";
            return item + "  " + sign + WorldPet.won(Math.abs(amount))
                    + (kind.isEmpty() ? "" : "  (" + kindLabel(kind) + ")");
        }
    }

    public static String kindLabel(String kind) {
        switch (kind) {
            case "buy": return "상가";
            case "race": return "경주";
            case "cheer": return "응원";
            case "job": return "알바";
            case "support": return "지원금";
            case "factory": return "공장 생산";
            case "dividend": return "생산 배당";
            case "deposit": return "예금";
            case "interest": return "이자";
            case "loan": return "대출";
            case "vehicle": return "차 구매";
            case "tune": return "튜닝";
            case "repair": return "수리";
            case "park": return "놀이공원";
            default: return kind;
        }
    }

    // 화면 보간용
    public float shownX;
    public float shownZ;
    public float shownYaw;

    public static WorldPet parse(Object root) {
        Map<String, Object> m = MiniJson.asObject(root);
        WorldPet p = new WorldPet();
        p.id = MiniJson.i(m.get("id"), 0);
        p.name = MiniJson.str(m.get("name"), "");
        p.personality = MiniJson.str(m.get("personality"), "");
        p.role = MiniJson.str(m.get("role"), "villager");
        p.key = MiniJson.str(m.get("key"), "");
        p.color = rgb(m.get("color"), p.color);
        p.accent = rgb(m.get("accent"), p.accent);
        p.x = MiniJson.f(m.get("x"), 0f);
        p.y = MiniJson.f(m.get("y"), 0f);
        p.z = MiniJson.f(m.get("z"), 0f);
        p.yaw = MiniJson.f(m.get("yaw"), 0f);
        p.energy = MiniJson.f(m.get("energy"), 0.5f);
        p.homeX = MiniJson.f(m.get("homeX"), 0f);
        p.homeZ = MiniJson.f(m.get("homeZ"), 0f);
        p.atHome = MiniJson.bool(m.get("atHome"), false);
        p.mode = MiniJson.str(m.get("mode"), "idle");
        p.confidence = MiniJson.f(m.get("confidence"), 0f);
        p.friend = MiniJson.str(m.get("friend"), "");
        p.friendAffinity = MiniJson.f(m.get("friendAffinity"), 0f);
        p.hint = MiniJson.str(m.get("hint"), "");
        p.tendency = MiniJson.str(m.get("tendency"), "");
        p.tendencyTag = MiniJson.str(m.get("tendencyTag"), "");
        p.say = MiniJson.str(m.get("say"), "");
        p.ride = MiniJson.str(m.get("ride"), "");
        p.rideLabel = MiniJson.str(m.get("rideLabel"), "");
        p.comfort = MiniJson.f(m.get("comfort"), 0f);
        p.voiceLines = MiniJson.i(m.get("voiceLines"), 0);
        p.state = PetState.parse(m.get("state"));
        p.money = MiniJson.l(m.get("money"), 0L);
        p.worth = MiniJson.l(m.get("worth"), p.money);
        p.house = MiniJson.i(m.get("house"), 1);
        p.houseName = MiniJson.str(m.get("houseName"), "텐트");
        p.gear = MiniJson.i(m.get("gear"), 0);
        p.gearName = MiniJson.str(m.get("gearName"), "없음");
        p.wins = MiniJson.i(m.get("wins"), 0);
        p.races = MiniJson.i(m.get("races"), 0);
        p.jobs = MiniJson.i(m.get("jobs"), 0);
        p.deposit = MiniJson.l(m.get("deposit"), 0L);
        p.loan = MiniJson.l(m.get("loan"), 0L);
        p.parts = MiniJson.i(m.get("parts"), 0);
        p.partsName = MiniJson.str(m.get("partsName"), "기본 관절");
        p.car = MiniJson.i(m.get("car"), 0);
        p.carName = MiniJson.str(m.get("carName"), "걸어 다님");
        p.motor = MiniJson.i(m.get("motor"), 0);
        p.motorName = MiniJson.str(m.get("motorName"), "순정 모터");
        p.tires = MiniJson.i(m.get("tires"), 0);
        p.tireName = MiniJson.str(m.get("tireName"), "순정 타이어");
        p.carTop = MiniJson.f(m.get("carTop"), 0f);
        p.carGrip = MiniJson.f(m.get("carGrip"), 0f);
        p.carAccel = MiniJson.f(m.get("carAccel"), 0f);
        p.carCost = MiniJson.l(m.get("carCost"), 0L);
        p.motorCost = MiniJson.l(m.get("motorCost"), 0L);
        p.tireCost = MiniJson.l(m.get("tireCost"), 0L);
        p.partCost = MiniJson.l(m.get("partCost"), 0L);
        p.skill = MiniJson.f(m.get("skill"), 0f);
        p.skillLevel = MiniJson.i(m.get("skillLevel"), 1);
        for (Object o : MiniJson.asArray(m.get("souvenirs"))) p.souvenirs.add(MiniJson.str(o, ""));
        for (Object o : MiniJson.asArray(m.get("furniture"))) p.furniture.add(MiniJson.str(o, ""));
        for (Object o : MiniJson.asArray(m.get("ledger"))) {
            Map<String, Object> d = MiniJson.asObject(o);
            Deal deal = new Deal();
            deal.kind = MiniJson.str(d.get("kind"), "");
            deal.item = MiniJson.str(d.get("item"), "");
            deal.amount = MiniJson.l(d.get("amount"), 0L);
            deal.balance = MiniJson.l(d.get("balance"), 0L);
            deal.clock = MiniJson.f(d.get("clock"), 0f);
            p.ledger.add(deal);
        }
        p.income = MiniJson.l(m.get("income"), 0L);
        p.spent = MiniJson.l(m.get("spent"), 0L);
        p.shownX = p.x;
        p.shownZ = p.z;
        p.shownYaw = p.yaw;
        return p;
    }

    private static int[] rgb(Object o, int[] fallback) {
        List<Object> list = MiniJson.asArray(o);
        if (list.size() < 3) return fallback;
        return new int[]{
                MiniJson.i(list.get(0), fallback[0]),
                MiniJson.i(list.get(1), fallback[1]),
                MiniJson.i(list.get(2), fallback[2])
        };
    }

    public String roleLabel() {
        if ("referee".equals(role)) return "심판";
        if ("merchant".equals(role)) return "상인";
        if ("banker".equals(role)) return "은행장";
        return "";
    }

    /** 만 원 단위 짧은 금액 — "1,024만" / "9,800원" */
    public static String won(long money) {
        long m = Math.max(0L, money);
        if (m >= 10000L) {
            long man = Math.round(m / 10000.0);
            return String.format(java.util.Locale.KOREA, "%,d만", man);
        }
        return String.format(java.util.Locale.KOREA, "%,d원", m);
    }

    public String record() {
        return races > 0 ? (wins + "승/" + races + "전") : "—";
    }

    /** 살림 한 줄: "💰 1,024만 · 정원 저택 · 랠리카 · 3승/5전" */
    public String walletLine() {
        String s = "💰 " + won(money) + " · " + houseName + " · " + carName + " · " + record();
        if (deposit > 0) s += " · 예금 " + won(deposit);
        if (loan > 0) s += " · 빚 " + won(loan);
        return s;
    }

    /** 한 줄 요약: "모모 · 다정형 · 위로·조금 · 단짝 코코" */
    public String describe() {
        String s = name + " · " + personality + " · " + state.name;
        if (atHome) s += " · 보금자리에서 쉬는 중";
        if (friend != null && !friend.isEmpty() && !friend.equals("-")) s += " · 단짝 " + friend;
        return s;
    }

    /** 상단 칩 아래 한 줄 — "모모 · 614만 · 정원 저택" */
    public String chipLine() {
        return name + " · " + won(money) + " · " + houseName;
    }

    /** 인벤토리 — 집·가구·차·튜닝·부품·기념품을 한눈에. */
    public String inventoryText() {
        StringBuilder b = new StringBuilder();
        b.append("🏠 집  ").append(house).append("단계 · ").append(houseName).append('\n');
        b.append("🪑 가구  ");
        if (furniture.isEmpty()) b.append("없음");
        else {
            for (int i = 0; i < furniture.size(); i++) {
                if (i > 0) b.append(", ");
                b.append(furniture.get(i));
            }
        }
        b.append('\n');
        b.append("🦿 로봇 부품  ").append(parts).append("등급 · ").append(partsName).append('\n');
        b.append("🚗 자동차  ").append(car == 0 ? "없음(걸어 다님)" : car + "등급 · " + carName).append('\n');
        b.append("⚙ 모터  ").append(motor).append("등급 · ").append(motorName)
                .append("   🛞 타이어 ").append(tires).append("등급 · ").append(tireName).append('\n');
        b.append("🧠 LLM 숙련도  Lv.").append(skillLevel).append(" (").append(Math.round(skill * 100)).append("%)")
                .append(voiceLines > 0 ? "  ·  표현 " + String.format(java.util.Locale.KOREA, "%,d", voiceLines) + "가지" : "").append('\n');
        b.append("🎭 성향  ").append(tendency.isEmpty() ? personality : tendency);
        if (!tendencyTag.isEmpty()) b.append(" — ").append(tendencyTag);
        b.append('\n');
        b.append("🏠 집 만족감  ").append(Math.round(comfort * 100)).append("% · ")
                .append(houseName).append(" · 가구 ").append(furniture.size()).append('\n');
        if (rideLabel != null && !rideLabel.isEmpty()) {
            b.append("🎢 지금  ").append(rideLabel).append(" 타는 중").append('\n');
        } else if (atHome) {
            b.append("🛋 지금  집에서 쉬는 중").append('\n');
        }
        if (say != null && !say.isEmpty()) b.append("💬 \"").append(say).append("\"\n");
        b.append("🏁 달리기 ").append(record()).append("   자동차 ").append(carRecord()).append('\n');
        b.append("🎁 기념품  ");
        if (souvenirs.isEmpty()) b.append("아직 없음");
        else {
            for (int i = 0; i < souvenirs.size(); i++) {
                if (i > 0) b.append(", ");
                b.append(souvenirs.get(i));
            }
        }
        b.append('\n');
        b.append("📈 누적 수입 ").append(won(income)).append(" · 지출 ").append(won(spent));
        return b.toString();
    }

    public String carRecord() {
        return races > 0 ? (wins + "승/" + races + "전") : "—";
    }

    /** 자산표 한 줄. */
    public String assetRow() {
        String badge = roleLabel();
        String who = badge.isEmpty() ? name : badge + " " + name;
        return who + "   " + won(money) + "   " + houseName + " · " + carName
                + " · 부품" + parts + " · 지능" + skillLevel;
    }

    public static List<String> assetTable(List<WorldPet> pets) {
        List<WorldPet> sorted = new ArrayList<>(pets);
        sorted.sort((a, b) -> Long.compare(b.worth, a.worth));
        List<String> out = new ArrayList<>();
        for (WorldPet p : sorted) out.add(p.assetRow());
        return out;
    }
}
