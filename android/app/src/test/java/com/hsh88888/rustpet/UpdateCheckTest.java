package com.hsh88888.rustpet;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNotNull;
import static org.junit.Assert.assertNull;
import static org.junit.Assert.assertTrue;

import org.junit.Test;

/**
 * 업데이트 확인 로직 — versions.json 파싱과 버전 비교(v4.2.1).
 *
 * <p>실제 파일(update-list/versions.json)과 같은 모양의 표본으로 검사한다. 네트워크도
 * 안드로이드도 쓰지 않으므로 JVM 단위 테스트에서 그대로 돈다.</p>
 */
public class UpdateCheckTest {

    private static final String SAMPLE =
            "{\n"
                    + " \"schema\": 1,\n"
                    + " \"updated_at\": \"2026-12-16T12:00:00+09:00\",\n"
                    + " \"apps\": [\n"
                    + "  {\n"
                    + "   \"id\": \"mdir\",\n"
                    + "   \"name\": \"MDIR\",\n"
                    + "   \"package\": \"com.hsh.mdir\",\n"
                    + "   \"latest_version\": \"1.0.33\",\n"
                    + "   \"version_code\": 34,\n"
                    + "   \"apk_url\": \"https://example.com/mdir.apk\"\n"
                    + "  },\n"
                    + "  {\n"
                    + "   \"id\": \"rust-llm-pet\",\n"
                    + "   \"name\": \"러스트 펫 (Gemini 판)\",\n"
                    + "   \"package\": \"com.hsh88888.rustpet.gemini\",\n"
                    + "   \"latest_version\": \"4.2.1\",\n"
                    + "   \"version_code\": 421,\n"
                    + "   \"notes\": \"소리·인앱 업데이트·2줄 UI\",\n"
                    + "   \"apk_url\": \"https://github.com/HSH88888/update-list/releases/download/x/rust-pet.apk\",\n"
                    + "   \"release_url\": \"https://github.com/HSH88888/update-list/releases/tag/x\",\n"
                    + "   \"apk_size\": 2400000,\n"
                    + "   \"apk_sha256\": \"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\"\n"
                    + "  }\n"
                    + " ]\n"
                    + "}\n";

    @Test
    public void finds_this_app_by_package() {
        UpdateCheck.Info info = UpdateCheck.parse(SAMPLE, UpdateCheck.PACKAGE);
        assertNotNull(info);
        assertEquals("rust-llm-pet", info.id);
        assertEquals(421, info.versionCode);
        assertEquals("4.2.1", info.latestVersion);
        assertEquals("소리·인앱 업데이트·2줄 UI", info.notes);
        assertTrue(info.hasApk());
        assertEquals(2400000L, info.apkSize);
        assertEquals(64, info.sha256.length());
    }

    @Test
    public void falls_back_to_id_when_package_differs() {
        // 패키지명이 바뀌어도 id 로 찾아낸다(업데이트를 놓치지 않게).
        UpdateCheck.Info info = UpdateCheck.parse(SAMPLE, "com.hsh88888.old.package");
        assertNotNull(info);
        assertEquals("rust-llm-pet", info.id);
    }

    @Test
    public void missing_app_is_null() {
        assertNull(UpdateCheck.parse("{\"apps\":[]}", UpdateCheck.PACKAGE));
        assertNull(UpdateCheck.parse("not json at all", UpdateCheck.PACKAGE));
        assertNull(UpdateCheck.parse(null, UpdateCheck.PACKAGE));
    }

    @Test
    public void newer_by_version_code() {
        assertTrue(UpdateCheck.isNewer(421, "4.2.1", 420, "4.2.0"));
        assertFalse(UpdateCheck.isNewer(420, "4.2.0", 421, "4.2.1"));
        assertFalse(UpdateCheck.isNewer(421, "4.2.1", 421, "4.2.1"));
    }

    @Test
    public void newer_by_name_when_codes_match() {
        assertTrue(UpdateCheck.isNewer(421, "4.2.2", 421, "4.2.1"));
        assertFalse(UpdateCheck.isNewer(421, "4.2.1", 421, "4.2.1"));
    }

    @Test
    public void version_compare_reads_numbers_not_letters() {
        assertTrue(UpdateCheck.compareVersions("4.2.10", "4.2.9") > 0);
        assertEquals(0, UpdateCheck.compareVersions("v4.2.1", "4.2.1"));
        assertTrue(UpdateCheck.compareVersions("4.3", "4.2.9") > 0);
        assertTrue(UpdateCheck.compareVersions("5", "4.99.99") > 0);
    }

    @Test
    public void safe_version_is_a_file_name() {
        UpdateCheck.Info info = new UpdateCheck.Info("id", "n", "4.2.1+beta/2", 1, "", "", "", "", 0);
        assertEquals("4.2.1_beta_2", info.safeVersion());
        assertFalse(info.safeVersion().contains("/"));
    }

    @Test
    public void url_is_the_update_list_raw_file() {
        assertTrue(UpdateCheck.VERSIONS_URL.startsWith("https://"));
        assertTrue(UpdateCheck.VERSIONS_URL.endsWith("versions.json"));
    }
}
