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
 * 러스트 렌더러를 부르고, 드래그(회전)·핀치(줌)·탭(로봇 고르기)은 러스트 카메라·레이캐스트로
 * 넘긴다. 화면 위 UI 는 {@link PetHud} 가 안드로이드 View 로 얹는다.</p>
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
    private boolean dragging;
    private boolean multiTouch;
    private float downX;
    private float downY;
    private long downAt;

    public PetGlView(Context context) {
        super(context);
        setEGLContextClientVersion(3);
        setEGLConfigChooser(8, 8, 8, 8, 16, 0);
        setPreserveEGLContextOnPause(true);
        setRenderer(this);
        setRenderMode(RENDERMODE_CONTINUOUSLY);
        setFocusable(true);
        setFocusableInTouchMode(true);

        tapDetector = new GestureDetector(context, new GestureDetector.SimpleOnGestureListener() {
            @Override
            public boolean onSingleTapUp(MotionEvent e) {
                if (listener != null) {
                    if (NativePet.isLoaded()) {
                        int id = NativePet.nativeGlesPick(handle, e.getX(), e.getY());
                        listener.onPick(id);
                    }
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
                break;
            case MotionEvent.ACTION_POINTER_DOWN:
                multiTouch = true;
                break;
            case MotionEvent.ACTION_MOVE:
                if (e.getPointerCount() > 1) {
                    multiTouch = true;
                    break;
                }
                float dx = e.getX() - lastX;
                float dy = e.getY() - lastY;
                lastX = e.getX();
                lastY = e.getY();
                if (Math.abs(e.getX() - downX) > 8f || Math.abs(e.getY() - downY) > 8f) dragging = true;
                if (dragging && NativePet.isLoaded()) NativePet.nativeGlesOrbit(dx, dy);
                break;
            case MotionEvent.ACTION_UP:
                long held = System.currentTimeMillis() - downAt;
                if (!dragging && !multiTouch && held < 320L) {
                    if (listener != null) listener.onScreenTap();
                    tapDetector.onTouchEvent(e);
                }
                dragging = false;
                break;
            case MotionEvent.ACTION_CANCEL:
                dragging = false;
                break;
            default:
                break;
        }
        return true;
    }
}
