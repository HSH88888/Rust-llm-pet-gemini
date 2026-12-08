package com.hsh88888.rustpet;

import android.content.Context;
import android.opengl.GLSurfaceView;
import android.view.MotionEvent;

import javax.microedition.khronos.egl.EGLConfig;
import javax.microedition.khronos.opengles.GL10;

/**
 * 순수 러스트 OpenGL ES 3.0 화면 — Three.js/WebView 없이 러스트가 직접 3D 마을을 그린다.
 *
 * <p>이 뷰는 GL 서피스와 손짓만 맡는다. 매 프레임 {@link NativePet#nativeGlesFrame} 이
 * 러스트 렌더러를 부르고(세계 틱도 그 안에서 실제 경과 시간으로 돈다), 손짓은 이렇게 넘긴다.</p>
 *
 * <ul>
 *   <li><b>한 손가락 끌기</b> = 마을 돌리기(회전·기울기) — {@code nativeGlesOrbit(dx, dy)}</li>
 *   <li><b>두 손가락 끌기</b> = 지도 위를 1:1 로 평행 이동 — 중점 이동 {@code nativeGlesPan(dx, dy)}</li>
 *   <li><b>두 손가락 벌리기/오므리기</b> = 확대·축소(6~260) — 거리 비율 {@code nativeGlesZoom(scale)}</li>
 *   <li><b>두 손가락 비틀기</b> = 지도 회전 — 손가락이 도는 방향 그대로 {@code nativeGlesOrbit(-twist, 0)}</li>
 *   <li>한 번 탭 = 로봇 고르기(러스트 레이캐스트)</li>
 * </ul>
 *
 * <p>v2.3.2 — 탭 고르기가 **한 번도 불리지 않던** 버그를 고쳤다. 예전에는 `ACTION_UP` 에서만
 * {@code GestureDetector} 에 이벤트를 넘겼는데, GestureDetector 는 `ACTION_DOWN` 을 받아야만
 * `onSingleTapUp` 을 부르므로 {@code nativeGlesPick} 이 영영 호출되지 않았다(제보: "로봇 선택 안됨").
 * 이제는 손을 떼는 순간 이 클래스가 직접 광선을 쏘고, 1인칭(관찰자) 모드에서는 빈 곳 탭으로 나간다.</p>
 *
 * <p>두 손가락은 (p0, p1) 두 포인터를 직접 추적한다 — 중점·거리·각도를 각각 재서
 * 지도 앱처럼 이동·확대·회전을 동시에 한다. 손가락이 떨어질 때는 남은 손가락 위치로
 * 기준을 다시 잡아 화면이 튀거나 잠기지 않게 한다.</p>
 */
public class PetGlView extends GLSurfaceView implements GLSurfaceView.Renderer {

    public interface Listener {
        /** 로봇을 골랐다(-1 이면 빈 곳). */
        void onPick(int petIndex);

        /** 건물을 탭했다 — 실내로 들어간다. */
        void onBuilding(int buildingIndex);

        /** 관찰자 모드에서 화면을 탭했다 — UI 를 조용히 되살린다. */
        void onScreenTap();
    }

    private static final float TWIST_PX_PER_RAD = 143f;
    private static final double HALF_PI = Math.PI * 0.5;

    private long handle;
    private Listener listener;

    private float lastX;
    private float lastY;
    private boolean dragging;
    private boolean multiTouch;
    private float downX;
    private float downY;
    private long downAt;
    private static final float DRAG_SLOP = 8f;

    // ---- 두 손가락 추적
    private int id0 = -1;
    private int id1 = -1;
    private boolean tracking;
    private float lastMx;
    private float lastMy;
    private float lastDist;
    private float lastAngle;

    public PetGlView(Context context) {
        super(context);
        setEGLContextClientVersion(3);
        setEGLConfigChooser(8, 8, 8, 8, 24, 0);
        setPreserveEGLContextOnPause(true);
        setRenderer(this);
        setRenderMode(RENDERMODE_CONTINUOUSLY);
        setFocusable(true);
        setFocusableInTouchMode(true);
    }

    public void setHandle(long handle) {
        this.handle = handle;
    }

    public void setListener(Listener listener) {
        this.listener = listener;
    }

    // ------------------------------------------------------------ GL

    @Override
    public void onSurfaceCreated(GL10 gl, EGLConfig config) {
        if (NativePet.isLoaded()) NativePet.nativeGlesReset();
    }

    @Override
    public void onSurfaceChanged(GL10 gl, int width, int height) {
        if (NativePet.isLoaded()) NativePet.nativeGlesSize(width, height);
    }

    @Override
    public void onDrawFrame(GL10 gl) {
        if (!NativePet.isLoaded() || handle == 0) return;
        NativePet.nativeGlesFrame(handle, getWidth(), getHeight());
    }

    // ------------------------------------------------------------ 두 손가락

    private static int indexOf(MotionEvent e, int pointerId) {
        for (int i = 0; i < e.getPointerCount(); i++) {
            if (e.getPointerId(i) == pointerId) return i;
        }
        return -1;
    }

    /** 지금 화면에 있는 첫 두 손가락으로 기준(중점·거리·각도)을 다시 잡는다. */
    private void beginTwo(MotionEvent e) {
        int n = e.getPointerCount();
        if (n < 2) {
            tracking = false;
            return;
        }
        id0 = e.getPointerId(0);
        id1 = e.getPointerId(1);
        float x0 = e.getX(0);
        float y0 = e.getY(0);
        float x1 = e.getX(1);
        float y1 = e.getY(1);
        lastMx = (x0 + x1) * 0.5f;
        lastMy = (y0 + y1) * 0.5f;
        lastDist = (float) Math.hypot(x1 - x0, y1 - y0);
        lastAngle = (float) Math.atan2(y1 - y0, x1 - x0);
        tracking = true;
    }

    /**
     * 두 손가락의 중점 이동(지도 이동)·거리 비율(확대)·각도 변화(지도 회전)를 한 번에 넘긴다.
     * 추적하던 손가락이 떨어졌으면 남은 손가락으로 다시 잡는다.
     */
    private void moveTwo(MotionEvent e) {
        int i0 = indexOf(e, id0);
        int i1 = indexOf(e, id1);
        if (i0 < 0 || i1 < 0) {
            beginTwo(e);
            return;
        }
        float x0 = e.getX(i0);
        float y0 = e.getY(i0);
        float x1 = e.getX(i1);
        float y1 = e.getY(i1);
        float mx = (x0 + x1) * 0.5f;
        float my = (y0 + y1) * 0.5f;
        float dist = (float) Math.hypot(x1 - x0, y1 - y0);
        float angle = (float) Math.atan2(y1 - y0, x1 - x0);
        float dx = mx - lastMx;
        float dy = my - lastMy;
        if (!NativePet.isLoaded()) {
            lastMx = mx;
            lastMy = my;
            lastDist = dist;
            lastAngle = angle;
            return;
        }
        // 1) 중점 이동 → 지도가 손가락을 따라 1:1 로 흐른다.
        if (Math.abs(dx) > 0.01f || Math.abs(dy) > 0.01f) {
            NativePet.nativeGlesPan(dx, dy);
        }
        // 2) 거리 비율 → 확대/축소
        if (lastDist > 1f && dist > 1f) {
            float scale = dist / lastDist;
            if (Math.abs(scale - 1f) > 0.0015f) NativePet.nativeGlesZoom(scale);
        }
        // 3) 각도 변화 → 지도 회전(비틀기). 라디안을 화면 px 로 환산해 넘긴다.
        //
        // 화면 좌표는 y 가 아래로 커지므로 atan2 는 **시계 방향**이 +다. 카메라 yaw 는
        // 늘리면 지도가 시계 반대 방향으로 도는 값이라, 손가락을 돌린 방향 그대로 지도가
        // 돌도록 **부호를 뒤집어** 넘긴다(지도 앱과 같은 감각).
        float da = angle - lastAngle;
        while (da > HALF_PI * 2) da -= (float) (Math.PI * 2);
        while (da < -HALF_PI * 2) da += (float) (Math.PI * 2);
        if (Math.abs(da) > 0.0015f && Math.abs(da) < 0.7f) {
            NativePet.nativeGlesOrbit(-da * TWIST_PX_PER_RAD, 0);
        }
        lastMx = mx;
        lastMy = my;
        lastDist = dist;
        lastAngle = angle;
    }

    @Override
    public boolean onTouchEvent(MotionEvent e) {
        switch (e.getActionMasked()) {
            case MotionEvent.ACTION_DOWN:
                downX = lastX = e.getX();
                downY = lastY = e.getY();
                downAt = System.currentTimeMillis();
                dragging = false;
                multiTouch = false;
                tracking = false;
                break;
            case MotionEvent.ACTION_POINTER_DOWN:
                multiTouch = true;
                dragging = false;
                beginTwo(e);
                break;
            case MotionEvent.ACTION_POINTER_UP: {
                // 떨어진 손가락을 뺀 나머지로 기준을 다시 잡는다 — 좌표가 튀지 않게.
                int gone = e.getActionIndex();
                int remain = -1;
                for (int i = 0; i < e.getPointerCount(); i++) {
                    if (i != gone) {
                        remain = i;
                        break;
                    }
                }
                if (remain >= 0) {
                    lastX = e.getX(remain);
                    lastY = e.getY(remain);
                    downX = lastX;
                    downY = lastY;
                }
                dragging = false;
                if (e.getPointerCount() - 1 >= 2) {
                    beginTwo(e);
                    multiTouch = true;
                } else {
                    tracking = false;
                    multiTouch = false;
                }
                break;
            }
            case MotionEvent.ACTION_MOVE:
                if (e.getPointerCount() > 1) {
                    multiTouch = true;
                    if (!tracking) {
                        beginTwo(e);
                    } else {
                        moveTwo(e);
                    }
                    break;
                }
                if (multiTouch) break;
                if (e.getPointerCount() == 1) {
                    float cxp = e.getX();
                    float cyp = e.getY();
                    float dx = cxp - lastX;
                    float dy = cyp - lastY;
                    lastX = cxp;
                    lastY = cyp;
                    if (!dragging
                            && (Math.abs(cxp - downX) > DRAG_SLOP || Math.abs(cyp - downY) > DRAG_SLOP)) {
                        dragging = true;
                    }
                    if (dragging && NativePet.isLoaded()) NativePet.nativeGlesOrbit(dx, dy);
                }
                break;
            case MotionEvent.ACTION_UP:
                long held = System.currentTimeMillis() - downAt;
                if (!dragging && !multiTouch && held < 320L) {
                    // 한 번 탭 — 여기서 직접 레이캐스트한다(GestureDetector 는 DOWN 없이는 탭을 못 알아본다).
                    if (listener != null) listener.onScreenTap();
                    if (listener != null && NativePet.isLoaded() && handle != 0) {
                        int id = NativePet.nativeGlesPick(handle, e.getX(), e.getY());
                        listener.onPick(id);
                        // 로봇이 찍히지 않았고 실내도 아니면 건물을 골라 본다(v2.4.0).
                        if (id < 0 && NativePet.nativeGlesInteriorIndex() < 0) {
                            int b = NativePet.nativeGlesPickBuilding(handle, e.getX(), e.getY());
                            if (b >= 0) listener.onBuilding(b);
                        }
                    }
                }
                dragging = false;
                multiTouch = false;
                tracking = false;
                break;
            case MotionEvent.ACTION_CANCEL:
                dragging = false;
                multiTouch = false;
                tracking = false;
                break;
            default:
                break;
        }
        return true;
    }
}
