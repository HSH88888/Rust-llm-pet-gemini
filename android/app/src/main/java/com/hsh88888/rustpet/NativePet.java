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

    /** 마을 배치(집·상가·서킷·놀이공원…) — 러스트가 정한다. */
    public static native String nativeScene();

    public static native long nativeOpen(String dir);

    public static native String nativeReact(long handle, String text);

    public static native String nativeLearn(long handle, String text, int target);

    public static native String nativePraise(long handle, String text);

    public static native String nativeReset(long handle);

    public static native boolean nativeSave(long handle);

    public static native String nativeState(int id);

    public static native String nativeStates();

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

    public static native String nativeWorldReset(long handle);

    public static native boolean nativeWorldSave(long handle);

    /** 디스크의 world_state.bin 을 다시 읽는다 — 앱·서비스가 번갈아 굴릴 때. */
    public static native String nativeWorldReload(long handle);

    // ---- OpenGL ES 3.0 렌더러(러스트가 직접 그린다)
    /** GL 스레드에서 매 프레임. */
    public static native void nativeGlesFrame(long handle, int width, int height);

    /** GL 컨텍스트가 새로 잡혔다 — GPU 자원 재사용. */
    public static native void nativeGlesReset();

    public static native void nativeGlesSize(int width, int height);

    /** 한 손가락 끌기 — 마을 돌리기(회전). */
    public static native void nativeGlesOrbit(float dx, float dy);

    /** 두 손가락 끌기 — 지도 위를 평행 이동(팬). */
    public static native void nativeGlesPan(float dx, float dy);

    public static native void nativeGlesZoom(float scale);

    public static native void nativeGlesHome();

    /** 로봇 눈높이(1인칭) — -1 이면 마을 시점. */
    public static native void nativeGlesEye(int petIndex);

    public static native int nativeGlesEyePet();

    /** 화면 좌표 → 로봇 id(없으면 -1). */
    public static native int nativeGlesPick(long handle, float x, float y);

    /** 화면 좌표 → 건물 번호(집·차고·수리소·공장·은행·상가·매표소, 없으면 -1). */
    public static native int nativeGlesPickBuilding(long handle, float x, float y);

    /** 건물 실내로 들어간다 — 실제로 들어간 번호(-1 이면 마을로 나옴). */
    public static native int nativeGlesInterior(long handle, int index);

    /** 지금 실내를 보고 있으면 그 건물 번호, 아니면 -1. */
    public static native int nativeGlesInteriorIndex();

    /** 건물 이름·주인·단계·시설 상태 — "key=value" 줄들. */
    public static native String nativeGlesBuildingInfo(long handle, int index);

    /** 월드 좌표 → 화면 px — "x,y" 또는 "". */
    public static native String nativeGlesProject(long handle, float x, float y, float z);

    /** 로봇 15마리 머리 위 좌표를 한 번에 — "x,y x,y - …"(화면 밖은 "-"). */
    public static native String nativeGlesOverlay(long handle);
}
