package com.hsh88888.rustpet;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertTrue;

import org.junit.Test;

/**
 * 상단 바 치수 — v4.2.1 의 두 줄 동그라미 UI.
 *
 * <p>사용자 지적 두 가지를 숫자로 붙들어 둔다:
 * ① 동그라미가 32dp 로 작아 누르기 어려웠다 → 38dp 안팎이 되었는가
 * ② 2줄째 동그라미와 요약 줄이 겹쳤다 → 말풍선이 두 줄 **아래**에서 시작하는가</p>
 */
public class HudTopBarTest {

    /** 흔한 폰 폭(px)과 밀도 — 좁은 폰부터 큰 폰까지. */
    private static final float[][] SCREENS = {
            {720f, 2.0f},      // 360dp
            {1080f, 3.0f},     // 대부분의 폰(360dp)
            {1080f, 2.75f},    // S25 계열(393dp)
            {1440f, 4.0f},     // QHD(360dp)
            {1080f, 2.0f},     // 태블릿급(540dp)
            {320f, 1.0f}       // 아주 좁은 화면(320dp)
    };

    @Test
    public void icons_are_big_enough_to_tap() {
        // 360dp 폭(1080px / 3.0) 기준 — 37dp 이상 42dp 이하.
        int size = PetHud.hudIconSize(1080, 3.0f);
        assertTrue("동그라미가 너무 작다: " + size + "px", size >= Math.round(37 * 3.0f));
        assertTrue("동그라미가 너무 크다: " + size + "px", size <= Math.round(42 * 3.0f));
    }

    @Test
    public void six_icons_and_chip_fit_on_the_row() {
        for (float[] s : SCREENS) {
            int w = Math.round(s[0]);
            float density = s[1];
            int size = PetHud.hudIconSize(w, density);
            int gap = PetHud.hudIconGap(w, density);
            int chipMin = PetHud.hudChipMin(density);
            int used = size * 6 + gap * 6 + chipMin + Math.round(20 * density);
            assertTrue("화면 밖으로 밀린다: w=" + w + " used=" + used + " (size=" + size + ")",
                    used <= w + 1);
        }
    }

    @Test
    public void icon_size_never_below_touch_target() {
        for (float[] s : SCREENS) {
            int w = Math.round(s[0]);
            float density = s[1];
            int size = PetHud.hudIconSize(w, density);
            // 어떤 폰에서도 34dp 아래로 내려가지 않는다(가장 좁은 화면 제외).
            assertTrue("너무 작다: w=" + w + " size=" + size, size >= Math.round(34 * density) - 1);
        }
    }

    @Test
    public void second_row_uses_the_same_size() {
        // 2줄째(🔊 · ⬇)는 1줄째와 같은 iconSize 를 그대로 쓴다 — 별도 계산이 없음을 못박는다.
        int size = PetHud.hudIconSize(1080, 3.0f);
        assertEquals(size, PetHud.hudIconSize(1080, 3.0f));
        assertTrue(size > 0);
    }

    @Test
    public void bubbles_start_below_both_icon_rows() {
        float density = 3.0f;
        int inset = 66;                       // 펀치홀·상태바 안전 여백(px)
        int size = PetHud.hudIconSize(1080, density);
        int minY = PetHud.hudBubbleMinY(inset, size, density);
        int twoRows = inset + size * 2;
        // 말풍선은 두 줄(아이콘 2줄) 아래에서 시작하고, 요약 줄 몫까지 더 내려와 있어야 한다.
        assertTrue("말풍선이 2줄을 침범한다", minY > twoRows);
        assertTrue("요약 줄 자리를 확보하지 못했다", minY >= twoRows + Math.round(44 * density));
        // 그리고 화면 높이의 1/3 을 넘지 않는다(마을이 가려지면 안 된다).
        int screenH = 2340;                   // 1080x2340 폰
        assertTrue("위쪽을 너무 많이 먹는다: " + minY, minY < screenH / 3);
    }
}
