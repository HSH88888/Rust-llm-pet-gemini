package com.hsh88888.rustpet;

/** 순수 러스트 엔진(librust_pet.so)과의 JNI 경계 — 두뇌·마을·OpenGL ES 3.0 렌더러. */
public final class NativePet {
    private static boolean loaded;
    private static String loadError = "";

    private NativePet() {
    }

    public static synchronized boolean load() {
        if (loaded) return true;
        try {
            System.loadLibrary("rust_pet");
            loaded = true;
            return true;
        } catch (UnsatisfiedLinkError e) {
            loadError = e.getMessage() == null ? e.toString() : e.getMessage();
            return false;
        }
    }

    public static boolean isLoaded() {
        return loaded;
    }

    public static String loadError() {
        return loadError;
    }

    public static native String nativeVersion();


    public static native long nativeOpen(String dir);

    public static native String nativeReact(long handle, String text);

    public static native String nativeLearn(long handle, String text, int target);

    public static native String nativePraise(long handle, String text);

    public static native String nativeReset(long handle);

    public static native boolean nativeSave(long handle);

    public static native String nativeState(int id);

    public static native String nativeStates();

    /** 마을 배치 + 가슴 LED 120상태 프레임 표(화면이 처음 한 번 받는다). */
    public static native String nativeScene();

    public static native String nativeNames();

    public static native String nativeStats(long handle);

    public static native String nativeInitial(long handle);

    public static native String nativeStateName(int id);

    public static native void nativeClose(long handle);

    // ---- 3D 월드
    public static native long nativeWorldOpen(String dir);

    public static native String nativeWorld(long handle);

    public static native String nativeWorldTick(long handle, float seconds);

    public static native String nativeWorldSay(long handle, String text);

    public static native String nativeWorldTeach(long handle, String text, int petIndex, int stateId);

    public static native String nativeWorldSelect(long handle, int petIndex);

    /** 집 안 보기 — 그 로봇을 골라 집으로 부른다. */
    public static native String nativeWorldVisit(long handle, int petIndex);

    /**
     * 차량 튜닝 — 고른 로봇의 차를 한 단계 올린다(v4.1.4).
     * part: 0 = 차 사기/교체 · 1 = 모터 · 2 = 타이어 · 3 = 로봇 부품(수리소).
     */
    public static native String nativeWorldTune(long handle, int petIndex, int part);

    public static native String nativeWorldReset(long handle);

    public static native boolean nativeWorldSave(long handle);

    /**
     * 두뇌 자기개선 한 번 — 자기대결 경계 탐색 + Holdout 게이트 + EWC 망각 방지(v4.1.0).
     * 24시간 서비스가 몇 시간에 한 번 백그라운드 스레드에서 부른다.
     */
    public static native String nativeWorldSelfImprove(long handle);

    /** 디스크의 world_state.bin 을 다시 읽는다 — 앱·서비스가 번갈아 굴릴 때. */
    public static native String nativeWorldReload(long handle);

    // ---- OpenGL ES 3.0 렌더러(러스트가 직접 그린다)















}
