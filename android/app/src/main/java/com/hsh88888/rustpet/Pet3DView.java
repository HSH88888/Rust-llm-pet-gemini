package com.hsh88888.rustpet;

import android.annotation.SuppressLint;
import android.content.Context;
import android.graphics.Color;
import android.util.Log;
import android.view.View;
import android.webkit.ConsoleMessage;
import android.webkit.JavascriptInterface;
import android.webkit.WebChromeClient;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.FrameLayout;

/**
 * Three.js 마을 화면 — v3.0.0 에서 순수 러스트 GLES 렌더러를 대신한다.
 *
 * <p>`assets/pet3d.html`(+ core/town/works/fun/solar.js · three.min.js)을 오프라인으로 열고,
 * 러스트 엔진이 만든 월드 스냅샷 JSON 을 {@link #push(String)} 로 넘긴다. 화면 쪽(60fps)이
 * 로봇·놀이기구·손짓을 그리고, 탭·건물 실내·1인칭은 JS 가 판단해 {@link Listener} 로 알린다.</p>
 *
 * <p>예전 `PetGlView`(GLES)와 같은 자리에 끼워 넣을 수 있게, HUD 가 쓰던
 * eye/interior/overlay/buildingInfo 상태를 이 클래스가 들고 있다.</p>
 */
public class Pet3DView extends FrameLayout implements PetHud.Glue {

    public interface Listener {
        void onPick(int petIndex);

        void onBuilding(int buildingIndex);

        void onScreenTap();
    }

    private static final String TAG = "Pet3D";

    private WebView web;
    private Listener listener;
    private long handle;
    private String lastJson = "";

    private volatile String overlay = "";
    private volatile String buildingInfo = "";
    private volatile int eyePet = -1;
    private volatile int interior = -1;
    private volatile boolean pageReady = false;
    /** 효과음 상태 — 페이지가 늦게 떠도 ready 에서 한 번 더 전한다(v4.2.1). */
    private volatile boolean soundOn = true;
    /** 가슴 LED 프레임 표를 이미 보냈는가 — ready()·onPageFinished·첫 push 중 먼저 오는 한 곳에서 한 번만. */
    private volatile boolean sceneSent = false;

    @SuppressLint({"SetJavaScriptEnabled", "AddJavascriptInterface"})
    public Pet3DView(Context context) {
        super(context);
        setBackgroundColor(Color.rgb(220, 236, 246));
        web = new WebView(context);
        WebSettings s = web.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setAllowFileAccess(true);
        s.setAllowFileAccessFromFileURLs(true);
        s.setAllowUniversalAccessFromFileURLs(true);
        s.setAllowContentAccess(true);
        s.setMediaPlaybackRequiresUserGesture(false);
        s.setCacheMode(WebSettings.LOAD_NO_CACHE);
        s.setTextZoom(100);
        web.setBackgroundColor(Color.rgb(220, 236, 246));
        web.setOverScrollMode(View.OVER_SCROLL_NEVER);
        web.setFocusable(false);
        web.setFocusableInTouchMode(false);
        web.setWebViewClient(new WebViewClient() {
            @Override
            public void onPageFinished(WebView view, String url) {
                // JS 의 ready() 를 기다리지 않고도 한 번 보낸다 — 어떤 타이밍에도 가슴 LED 표가 비지 않게.
                sendScene();
            }
        });
        web.addJavascriptInterface(new Bridge(), "Android");
        web.setWebChromeClient(new WebChromeClient() {
            @Override
            public boolean onConsoleMessage(ConsoleMessage m) {
                if (m.messageLevel() == ConsoleMessage.MessageLevel.ERROR) {
                    Log.w(TAG, m.message() + " @" + m.lineNumber());
                }
                return true;
            }
        });
        addView(web, new FrameLayout.LayoutParams(
                LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT));
        web.loadUrl("file:///android_asset/pet3d.html");
    }

    public void setListener(Listener l) {
        this.listener = l;
    }

    /** 호환 — JS 화면은 핸들을 직접 쓰지 않는다. */
    public void setHandle(long h) {
        this.handle = h;
    }

    // ------------------------------------------------------------ Java → JS

    private void js(final String code) {
        if (web == null) return;
        post(new Runnable() {
            @Override
            public void run() {
                try {
                    web.evaluateJavascript(code, null);
                } catch (Exception e) {
                    Log.w(TAG, "JS 호출 실패: " + e.getMessage());
                }
            }
        });
    }

    private static String quote(String s) {
        StringBuilder b = new StringBuilder(s.length() + 16);
        b.append('"');
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            switch (c) {
                case '"': b.append("\\\""); break;
                case '\\': b.append("\\\\"); break;
                case '\n': b.append("\\n"); break;
                case '\r': b.append("\\r"); break;
                case '\t': b.append("\\t"); break;
                default:
                    if (c < 0x20) b.append(String.format("\\u%04x", (int) c));
                    else b.append(c);
            }
        }
        b.append('"');
        return b.toString();
    }

    /**
     * 가슴 LED 프레임 표(러스트 chest.rs)를 화면에 한 번 넘긴다.
     *
     * <p>v4.1.3 — 예전에는 JS 의 {@code Android.ready()} 만 이 일을 했는데, WebView 가 인자 개수가
     * 다른 호출을 거부해 ready() 가 아예 불리지 않아 표가 영영 오지 않았다(가슴 창이 꺼져 있었음).
     * 이제 onPageFinished·ready()·첫 push 세 곳에서 부르고 {@code sceneSent} 로 한 번만 보낸다.</p>
     */
    private void sendScene() {
        if (sceneSent) return;
        try {
            String sc = NativePet.nativeScene();
            if (sc != null && !sc.isEmpty()) {
                sceneSent = true;
                js("window.PetApp && PetApp.chest(" + quote(sc) + ")");
            }
        } catch (Throwable ignored) {
        }
    }

    /** 월드 스냅샷(JSON) 을 화면에 넘긴다. */
    public void push(String json) {
        if (json == null || json.isEmpty()) return;
        lastJson = json;
        sendScene();
        js("window.PetApp && PetApp.push(" + quote(json) + ")");
    }

    @Override
    public void setEye(int petIndex) {
        eyePet = petIndex;
        js("window.PetApp && PetApp.setEye(" + petIndex + ")");
    }

    @Override
    public int eyePet() {
        return eyePet;
    }

    @Override
    public boolean eyeOn() {
        return eyePet >= 0;
    }

    @Override
    public int enterBuilding(int index) {
        interior = index;
        buildingInfo = "";
        js("window.PetApp && PetApp.enterBuilding(" + index + ")");
        return index;
    }

    @Override
    public void exitBuilding() {
        interior = -1;
        buildingInfo = "";
        js("window.PetApp && PetApp.exitInterior()");
    }

    @Override
    public boolean inBuilding() {
        return interior >= 0;
    }

    public int interiorIndex() {
        return interior;
    }

    @Override
    public String buildingInfo(int index) {
        return buildingInfo;
    }

    @Override
    public String overlay() {
        return overlay;
    }

    @Override
    public void home() {
        js("window.PetApp && PetApp.home()");
    }

    /** 효과음 켜기/끄기 — WebAudio 쪽(PetApp.setSound)에 그대로 전한다(v4.2.1). */
    public void setSound(boolean on) {
        soundOn = on;
        js("window.PetApp && PetApp.setSound(" + on + ")");
    }

    public void onResume() {
        if (web != null) {
            web.onResume();
            js("window.PetApp && PetApp.resume()");
        }
    }

    public void onPause() {
        if (web != null) {
            js("window.PetApp && PetApp.pause()");
            web.onPause();
        }
    }

    // ------------------------------------------------------------ JS → Java

    private class Bridge {
        @JavascriptInterface
        public void ready() {
            pageReady = true;
            // 가슴 LED 프레임 표(러스트 chest.rs) — 로봇 가슴 도트매트릭스가 이걸로 움직인다.
            sendScene();
            if (!lastJson.isEmpty()) push(lastJson);
            // 효과음 상태도 함께 — 페이지가 준비되기 전에 누른 🔊/🔇 이 사라지지 않게.
            js("window.PetApp && PetApp.setSound(" + soundOn + ")");
        }

        @JavascriptInterface
        public void pick(int index) {
            if (listener != null) listener.onPick(index);
        }

        @JavascriptInterface
        public void building(int index) {
            if (listener != null) listener.onBuilding(index);
        }

        @JavascriptInterface
        public void screenTap() {
            if (listener != null) listener.onScreenTap();
        }

        @JavascriptInterface
        public void overlay(String line) {
            if (line != null) overlay = line;
        }

        @JavascriptInterface
        public void buildingInfo(String text) {
            if (text != null) buildingInfo = text;
        }

        @JavascriptInterface
        public void error(String message) {
            Log.w(TAG, "화면 오류: " + message);
        }

        @JavascriptInterface
        public void eyeChanged(int index) {
            eyePet = index;
        }
    }
}
