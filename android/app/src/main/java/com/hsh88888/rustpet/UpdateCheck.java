package com.hsh88888.rustpet;

import java.util.List;
import java.util.Map;

/**
 * 앱 업데이트 확인 — `HSH88888/update-list` 의 `versions.json` 한 장만 읽어 내 버전과 견준다.
 *
 * <p>여기에는 **안드로이드에 기대는 것이 하나도 없다**(순수 Java + {@link MiniJson}). 그래서
 * 단위 테스트로 파싱·비교를 그대로 검사할 수 있고, 실제 통신·다운로드·설치는 {@link Updater}
 * 가 맡는다.</p>
 *
 * <p>규칙(update-list README 와 같다): `apps[]` 에서 `package`(없으면 `id`)로 찾아
 * `version_code` 를 내 `versionCode` 와 견주고, 더 크면 새 버전이다. 코드가 같으면
 * `latest_version` 문자열을 숫자 마디로 견준다.</p>
 */
public final class UpdateCheck {

    /** 앱이 읽는 주소 — 저장소의 main 브랜치 raw 파일. */
    public static final String VERSIONS_URL =
            "https://raw.githubusercontent.com/HSH88888/update-list/main/versions.json";

    /** 이 앱의 패키지·id — update-list 에 등록된 값. */
    public static final String PACKAGE = "com.hsh88888.rustpet.gemini";
    public static final String APP_ID = "rust-llm-pet";

    private UpdateCheck() {
    }

    /** versions.json 의 앱 한 항목. */
    public static final class Info {
        public final String id;
        public final String name;
        public final String latestVersion;
        public final int versionCode;
        public final String notes;
        public final String apkUrl;
        public final String releaseUrl;
        public final String sha256;
        public final long apkSize;

        Info(String id, String name, String latestVersion, int versionCode, String notes,
             String apkUrl, String releaseUrl, String sha256, long apkSize) {
            this.id = id;
            this.name = name;
            this.latestVersion = latestVersion;
            this.versionCode = versionCode;
            this.notes = notes;
            this.apkUrl = apkUrl;
            this.releaseUrl = releaseUrl;
            this.sha256 = sha256;
            this.apkSize = apkSize;
        }

        /** 파일 이름에 쓸 수 있게 다듬은 버전. */
        public String safeVersion() {
            return latestVersion.replaceAll("[^0-9A-Za-z._-]", "_");
        }

        public boolean hasApk() {
            return apkUrl != null && apkUrl.startsWith("http");
        }

        @Override
        public String toString() {
            return name + " " + latestVersion + " (" + versionCode + ")";
        }
    }

    /**
     * versions.json 본문에서 이 앱 항목을 찾는다. 없거나 형식이 깨졌으면 null.
     *
     * @param json        versions.json 전체
     * @param packageName 찾을 패키지명(보통 {@code BuildConfig.APPLICATION_ID})
     */
    public static Info parse(String json, String packageName) {
        if (json == null || json.isEmpty()) return null;
        Object root;
        try {
            root = MiniJson.parse(json);
        } catch (RuntimeException e) {
            return null;
        }
        Map<String, Object> top = MiniJson.asObject(root);
        List<Object> apps = MiniJson.asArray(top.get("apps"));
        Info byId = null;
        for (Object o : apps) {
            Map<String, Object> a = MiniJson.asObject(o);
            String id = MiniJson.str(a.get("id"), "");
            String pkg = MiniJson.str(a.get("package"), "");
            Info info = new Info(
                    id,
                    MiniJson.str(a.get("name"), id),
                    MiniJson.str(a.get("latest_version"), ""),
                    MiniJson.i(a.get("version_code"), 0),
                    MiniJson.str(a.get("notes"), ""),
                    MiniJson.str(a.get("apk_url"), ""),
                    MiniJson.str(a.get("release_url"), ""),
                    MiniJson.str(a.get("apk_sha256"), ""),
                    MiniJson.l(a.get("apk_size"), 0L));
            if (packageName != null && !packageName.isEmpty() && packageName.equals(pkg)) return info;
            if (APP_ID.equals(id)) byId = info;
        }
        return byId;
    }

    /** 새 버전인가 — version_code 를 먼저 보고, 같으면 이름을 숫자 마디로 견준다. */
    public static boolean isNewer(int latestCode, String latestName, int localCode, String localName) {
        if (latestCode > localCode) return true;
        if (latestCode < localCode) return false;
        return compareVersions(latestName, localName) > 0;
    }

    /**
     * "4.2.10" vs "4.2.9" → 1. 마디마다 숫자로 견주고, 한쪽이 모자라면 0 으로 본다.
     * 숫자가 아닌 마디가 나오면 글자 비교로 넘어간다(예: "1.0-beta").
     */
    public static int compareVersions(String a, String b) {
        if (a == null) a = "";
        if (b == null) b = "";
        // 앞의 v 를 떼고 비교한다("v4.2.1" == "4.2.1").
        if (a.startsWith("v") || a.startsWith("V")) a = a.substring(1);
        if (b.startsWith("v") || b.startsWith("V")) b = b.substring(1);
        String[] pa = a.split("[.\\-_+]");
        String[] pb = b.split("[.\\-_+]");
        int n = Math.max(pa.length, pb.length);
        for (int i = 0; i < n; i++) {
            String sa = i < pa.length ? pa[i] : "0";
            String sb = i < pb.length ? pb[i] : "0";
            long na;
            long nb;
            try {
                na = Long.parseLong(sa);
                nb = Long.parseLong(sb);
            } catch (NumberFormatException e) {
                int c = sa.compareTo(sb);
                if (c != 0) return c > 0 ? 1 : -1;
                continue;
            }
            if (na != nb) return na > nb ? 1 : -1;
        }
        return 0;
    }
}
