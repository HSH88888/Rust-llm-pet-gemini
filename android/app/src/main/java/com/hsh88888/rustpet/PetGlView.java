package com.hsh88888.rustpet;

import android.content.Context;
import android.opengl.GLSurfaceView;
import android.view.GestureDetector;
import android.view.MotionEvent;
import android.view.ScaleGestureDetector;

import javax.microedition.khronos.egl.EGLConfig;
import javax.microedition.khronos.opengles.GL10;

/**
 * 순수 러스트 OpenGL ES 3.0 화면 — Three.js/WebView 없이 러스트가 직접 3D 마을을 그린다.
 *
 * <p>이 뷰는 GL 서피스와 손짓만 맡는다. 매 프레임 {@link NativePet#nativeGlesFrame} 이
 * 러스트 렌더러를 부르고(세계 틱도 그 안에서 실제 경과 시간으로 돈다), 손짓은 이렇게 넘긴다.</p>
 *
 * <ul>
 *   <li>한 손가락 끌기 = 마을 돌리기(회전·기울기)</li>
 *   <li>두 손가락 끌기 = 지도 위를 평행 이동(팬) — 두 손가락 중점의 움직임</li>
 *   <li>두 손가락 벌리기/오므리기 = 확대·축소(핀치, 6~260)</li>
 *   <li>한 번 탭 = 로봇 고르기(레이캐스트)</li>
 * </ul>
 *
 * <p>화면 위 UI 는 {@link PetHud} 가 안드로이드 View 로 얹고, 이름표·말풍선은 매 프레임
 * 러스트가 돌려주는 좌표로 따라간다.</p>
 */
public class PetGlView extends GLSurfaceView implements GLSurfaceView.Renderer {

    public interface Listener {
        /** 로봇을 골랐다(-1 이면 빈 곳). */
        void onPick(int petIndex);

        /** 관찰자 모드에서 화면을 탭했다 — UI 를 조용히 되살린다. */
        void onScreenTap();
    }

    private long handle;
    private Listener listener;
    private final GestureDetector tapDetector;
    private final ScaleGestureDetector scaleDetector;
    private float lastX;
    private float lastY;
    private float focusX;
    private float focusY;
    private boolean focusReady;
    private boolean dragging;
    private boolean multiTouch;
    private float downX;
    private float downY;
    private long downAt;
    private static final float DRAG_SLOP = 8f;

    public PetGlView(Context context) {
        super(context);
        setEGLContextClientVersion(3);
        setEGLConfigChooser(8, 8, 8, 8, 24, 0);
        setPreserveEGLContextOnPause(true);
        setRenderer(this);
        setRenderMode(RENDERMODE_CONTINUOUSLY);
        setFocusable(true);
        setFocusableInTouchMode(true);

        tapDetector = new GestureDetector(context, new GestureDetector.SimpleOnGestureListener() {
            @Override
            public boolean onSingleTapUp(MotionEvent e) {
                if (listener != null && NativePet.isLoaded()) {
                    int id = NativePet.nativeGlesPick(handle, e.getX(), e.getY());
                    listener.onPick(id);
                }
                return true;
            }
        });
        scaleDetector = new ScaleGestureDetector(context, new ScaleGestureDetector.SimpleOnScaleGestureListener() {
            @Override
            public boolean onScale(ScaleGestureDetector d) {
                if (NativePet.isLoaded()) NativePet.nativeGlesZoom(d.getScaleFactor());
                return true;
            }

            @Override
            public boolean onScaleBegin(ScaleGestureDetector d) {
                multiTouch = true;
                return true;
            }
        });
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

    // ------------------------------------------------------------ 손짓

    /** 두 손가락(또는 그 이상)의 중점 — 팬은 이 점의 움직임을 따른다. */
    private void readFocus(MotionEvent e) {
        int n = e.getPointerCount();
        if (n <= 0) {
            focusReady = false;
            return;
        }
        float sx = 0f;
        float sy = 0f;
        for (int i = 0; i < n; i++) {
            sx += e.getX(i);
            sy += e.getY(i);
        }
        focusX = sx / n;
        focusY = sy / n;
        focusReady = true;
    }

    @Override
    public boolean onTouchEvent(MotionEvent e) {
        scaleDetector.onTouchEvent(e);
        switch (e.getActionMasked()) {
            case MotionEvent.ACTION_DOWN:
                downX = lastX = e.getX();
                downY = lastY = e.getY();
                downAt = System.currentTimeMillis();
                dragging = false;
                multiTouch = false;
                focusReady = false;
                break;
            case MotionEvent.ACTION_POINTER_DOWN:
                multiTouch = true;
                dragging = false;
                readFocus(e);
                break;
            case MotionEvent.ACTION_POINTER_UP:
                // 손가락 하나가 떨어지면 중점이 튀지 않게 다시 잡는다.
                multiTouch = e.getPointerCount() > 2;
                readFocus(e);
                break;
            case MotionEvent.ACTION_MOVE:
                if (e.getPointerCount() > 1) {
                    multiTouch = true;
                    if (focusReady && NativePet.isLoaded()) {
                        float px = focusX;
                        float py = focusY;
                        readFocus(e);
                        // 두 손가락 중점이 움직인 만큼 지도가 따라온다.
                        NativePet.nativeGlesPan(focusX - px, focusY - py);
                    } else {
                        readFocus(e);
                    }
                    break;
                }
                if (multiTouch) break;
                float dx = e.getX() - lastX;
                float dy = e.getY() - lastY;
                lastX = e.getX();
                lastY = e.getY();
                if (Math.abs(e.getX() - downX) > DRAG_SLOP || Math.abs(e.getY() - downY) > DRAG_SLOP) {
                    dragging = true;
                }
                if (dragging && NativePet.isLoaded()) NativePet.nativeGlesOrbit(dx, dy);
                break;
            case MotionEvent.ACTION_UP:
                long held = System.currentTimeMillis() - downAt;
                if (!dragging && !multiTouch && held < 320L) {
                    if (listener != null) listener.onScreenTap();
                    tapDetector.onTouchEvent(e);
                }
                dragging = false;
                multiTouch = false;
                focusReady = false;
                break;
            case MotionEvent.ACTION_CANCEL:
                dragging = false;
                multiTouch = false;
                focusReady = false;
                break;
            default:
                break;
        }
        return true;
    }
}
