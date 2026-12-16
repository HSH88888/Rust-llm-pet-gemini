package com.hsh88888.rustpet;

import android.Manifest;
import android.app.AlertDialog;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.speech.RecognitionListener;
import android.speech.RecognizerIntent;
import android.speech.SpeechRecognizer;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.widget.Button;
import android.widget.FrameLayout;
import android.widget.GridLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.util.ArrayList;
import java.util.List;

/**
 * 펫 화면 — 순수 러스트 OpenGL ES 3.0 마을이 화면 전체를 채운다.
 *
 * <p>3D 마을은 Three.js WebView({@link Pet3DView}), 화면 위 UI 는 안드로이드
 * View({@link PetHud})가 맡는다. 이 액티비티는 0.5초 생활 틱·말하기(음성 인식)·
 * 가르치기·24시간 백그라운드·시스템 바 숨김을 이어 붙인다.</p>
 */
public class MainActivity extends android.app.Activity implements RecognitionListener, PetHud.Host, PetHud.Glue {
    private static final int REQ_AUDIO = 401;
    private static final int REQ_NOTIFY = 402;
    private static final long TICK_MS = 500L;

    private long handle;
    private Pet3DView petView;
    private PetHud hud;
    private FrameLayout root;

    private final List<PetState> states = new ArrayList<>();
    private WorldSnapshot world;
    private String lastText = null;
    private String lastSay = "";
    /** 마지막으로 띄운 튜닝 결과 한 줄 — 같은 문장을 두 번 띄우지 않는다. */
    private String lastTuneToast = "";
    private SpeechRecognizer recognizer;
    private boolean listening = false;
    private long lastPartialAt = 0L;
    // v4.1.5 — 앱을 열면 언제나 기본 화면(시스템 바 보임)으로 시작한다.
    //   예전엔 기본값이 true 라 켜자마자 시스템 바가 사라졌고, ⛶ 를 눌러 꺼도 onObserver 가
    //   늘 applyImmersive(true) 를 불러 되돌아왔다(버튼이 먹히지 않았다). 전체 화면은 오직 ⛶ 로만.
    private boolean immersive = false;
    /** 장면 읽기 실패를 이미 알렸는가 — 0.5초마다 같은 안내가 쌓이지 않게. */
    private boolean worldParseWarned = false;

    private static final String PREFS = "rust_pet_world";
    private static final String KEY_LAST_TICK = "last_tick_wall";
    /** 효과음 켜짐/꺼짐 — 앱을 다시 열어도 그대로(v4.2.1). */
    private static final String KEY_SOUND = "sound_on";
    private boolean soundOn = true;

    private final Handler ticker = new Handler(Looper.getMainLooper());
    private int tickCount = 0;
    /**
     * 화면 글자용 타이머 — 세계는 GL 스레드가 매 프레임 제 속도로 굴리므로, 이 타이머는
     * 읽기만 한다(상단 칩·패널·이름표·말풍선 글 갱신). 3D 는 60fps 로 흐른다.
     */
    private final Runnable tickTask = new Runnable() {
        @Override
        public void run() {
            refreshWorld();
            ticker.postDelayed(this, TICK_MS);
        }
    };

    /** 화면 HUD 가 렌더러 핸들을 볼 수 있게. */
    long handleValue() {
        return handle;
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        setContentView(buildUi());
        // v4.1.5 — 시작은 기본 화면(시스템 바 보임). 전체 화면은 ⛶ 버튼으로만 켠다.
        applyImmersive(false);
        applyInsets();

        if (!NativePet.load()) {
            hud.toast("엔진을 불러오지 못했어요: " + NativePet.loadError());
            return;
        }
        handle = NativePet.nativeOpen(getFilesDir().getAbsolutePath());
        if (handle == 0) {
            hud.toast("펫을 열지 못했어요.");
            return;
        }
        petView.setHandle(handle);
        loadStates();
        String firstJson = NativePet.nativeWorld(handle);
        petView.push(firstJson);
        // 장면 읽기가 실패해도 앱을 닫지 않는다 — 예전에는 여기서 예외가 나면 첫 화면에서 죽었다.
        world = parseWorld(firstJson);
        if (world != null) {
            hud.update(world);
            hud.setChrome(world.summary);
        }
        hud.setServiceOn(PetWorldService.isEnabled(this));
        // 효과음 — 지난번에 끔/켬을 그대로 이어 간다.
        soundOn = getSharedPreferences(PREFS, MODE_PRIVATE).getBoolean(KEY_SOUND, true);
        hud.setSoundState(soundOn);
        petView.setSound(soundOn);
    }

    // ------------------------------------------------------------ 화면 구성

    private int dp(int v) {
        return Math.round(v * getResources().getDisplayMetrics().density);
    }

    private View buildUi() {
        root = new FrameLayout(this);
        root.setBackgroundColor(0xFF8FC3EA);

        petView = new Pet3DView(this);
        petView.setListener(new Pet3DView.Listener() {
            @Override
            public void onPick(int petIndex) {
                if (hud != null) hud.onPick(petIndex);
            }

            @Override
            public void onBuilding(int buildingIndex) {
                if (hud != null) hud.enterBuilding(buildingIndex);
            }

            @Override
            public void onScreenTap() {
                // 관찰자 모드에서만 의미가 있다 — HUD 가 알아서 UI 를 되살린다.
            }
        });
        root.addView(petView, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));

        hud = new PetHud(this, root, this);
        hud.setGlue(this);
        return root;
    }

    private void applyInsets() {
        root.setOnApplyWindowInsetsListener((v, insets) -> {
            int top = 0;
            int bottom = 0;
            // S25 전면 카메라 펀치홀 — displayCutout 안전 여백을 **항상** 확보한다(v4.1.0).
            //   예전에는 systemBars() 만 읽어서, 전체 화면(immersive)에서도 컷아웃이 있는 폰은
            //   상단 💰 버튼·말풍선이 카메라 구멍에 걸렸다.
            int cut = 0;
            if (Build.VERSION.SDK_INT >= 28) {
                android.view.DisplayCutout dc = insets.getDisplayCutout();
                if (dc != null) {
                    cut = Math.max(0, dc.getSafeInsetTop());
                }
            }
            if (Build.VERSION.SDK_INT >= 30) {
                android.graphics.Insets bars = insets.getInsets(
                        WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
                top = immersive ? 0 : bars.top;
                bottom = immersive ? 0 : bars.bottom;
                // 가로 화면에서 키보드가 올라오면 하단 바가 키보드에 가리지 않도록 올려 준다.
                android.graphics.Insets ime = insets.getInsets(WindowInsets.Type.ime());
                bottom = Math.max(bottom, ime.bottom);
            } else if (!immersive) {
                top = insets.getSystemWindowInsetTop();
                bottom = insets.getSystemWindowInsetBottom();
            }
            // 컷아웃(펀치홀)은 전체 화면에서도 피한다 — 상태 바를 숨겨도 카메라 구멍은 그대로다.
            top = Math.max(top, cut);
            // 3D 화면은 화면 끝까지 그대로 두고, HUD(상단 칩·아이콘, 하단 입력 바)만 안전 여백 안으로.
            v.setPadding(0, 0, 0, 0);
            if (hud != null) hud.setSafeInsets(top, bottom);
            return insets;
        });
        root.requestApplyInsets();
    }

    /** 시스템 바까지 숨기는 진짜 전체 화면. */
    private void applyImmersive(boolean on) {
        immersive = on;
        if (Build.VERSION.SDK_INT >= 30) {
            WindowInsetsController c = getWindow().getInsetsController();
            if (c != null) {
                if (on) {
                    c.hide(WindowInsets.Type.systemBars());
                    c.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
                } else {
                    c.show(WindowInsets.Type.systemBars());
                }
            }
        } else {
            getWindow().getDecorView().setSystemUiVisibility(on
                    ? (View.SYSTEM_UI_FLAG_FULLSCREEN | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                    | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY | View.SYSTEM_UI_FLAG_LAYOUT_STABLE)
                    : View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR);
        }
        applyInsets();
    }

    @Override
    public void onBackPressed() {
        // 화면이 아직 만들어지지 않았거나 HUD 가 없어도 안전하게.
        boolean handled = false;
        try {
            handled = hud != null && hud.back();
        } catch (RuntimeException ignored) {
        }
        if (handled) return;
        try {
            super.onBackPressed();
        } catch (RuntimeException e) {
            finish();
        }
    }

    private void loadStates() {
        states.clear();
        try {
            for (Object o : PetState.parseList(NativePet.nativeStates())) {
                states.add(PetState.parse(o));
            }
        } catch (RuntimeException e) {
            hud.toast("상태 목록을 읽지 못했어요");
        }
    }

    // ------------------------------------------------------------ 월드

    /** 0.5초마다 세계를 굴리고 화면에 넘긴다 — v3.0.0 부터 틱은 이곳에서 돈다. */
    private void refreshWorld() {
        if (handle == 0) return;
        try {
            String json = NativePet.nativeWorldTick(handle, TICK_MS / 1000f);
            WorldSnapshot fresh = parseWorld(json);
            if (fresh == null) return;
            world = fresh;
            petView.push(json);
            hud.update(world);
            if (world != null) hud.setChrome(world.summary);
            // 사고로 꺼져도 생활이 남게 — 10초에 한 번 마지막 틱 시각을 적어 둔다.
            if (++tickCount % 20 == 0) rememberTick(System.currentTimeMillis());
        } catch (RuntimeException e) {
            hud.toast("생활 갱신 오류: " + e.getMessage());
        }
    }

    /**
     * 네이티브가 준 장면을 읽는다 — 형식이 어긋난 장면 하나 때문에 앱이 죽지 않도록,
     * 실패하면 지난 장면을 그대로 두고 한 번만 알린다(null 을 돌려준다).
     *
     * v2.3.0 은 로봇 객체 JSON 의 쉼표가 빠진 채 배포되어 첫 화면에서 죽었다 — 그런
     * 실수가 다시 나와도 화면은 살아 있게 하는 마지막 그물이다.
     */
    private WorldSnapshot parseWorld(String json) {
        try {
            return WorldSnapshot.parse(json);
        } catch (RuntimeException e) {
            if (hud != null && !worldParseWarned) {
                worldParseWarned = true;
                hud.toast("생활 장면을 읽지 못했어요: " + e.getMessage());
            }
            return null;
        }
    }

    private void rememberTick(long wallMillis) {
        getSharedPreferences(PREFS, MODE_PRIVATE).edit().putLong(KEY_LAST_TICK, wallMillis).apply();
    }

    /** 로봇들에게 말을 건다 — 12마리가 각자 성격대로 반응한다. */
    @Override
    public void onSay(String text) {
        if (handle == 0 || text == null) return;
        String trimmed = text.trim();
        if (trimmed.isEmpty()) return;
        lastText = trimmed;
        try {
            String json = NativePet.nativeWorldSay(handle, trimmed);
            WorldSnapshot fresh = parseWorld(json);
            if (fresh == null) return;
            world = fresh;
            petView.push(json);
            if (world != null && !world.ok) {
                hud.toast("반응을 읽지 못했어요: " + world.error);
                return;
            }
            hud.update(world);
            WorldPet p = hud != null && world != null ? world.pet(hud.selected()) : null;
            if (p != null) {
                lastSay = "“" + trimmed + "” → " + p.name + "는 " + p.state.name;
                hud.setChrome(lastSay);
            }
        } catch (RuntimeException e) {
            hud.toast("반응 중 오류: " + e.getMessage());
        }
    }

    @Override
    public void onSelect(int petId) {
        if (handle == 0) return;
        String json = NativePet.nativeWorldSelect(handle, petId);
        WorldSnapshot fresh = parseWorld(json);
        if (fresh == null) return;
        world = fresh;
        petView.push(json);
        hud.update(world);
    }

    /** 선택한 로봇의 차를 튜닝한다 — 엔진이 값을 치르고 성능을 올린다(v4.1.4). */
    @Override
    public void onTune(int petId, int part) {
        if (handle == 0) return;
        try {
            String json = NativePet.nativeWorldTune(handle, petId, part);
            WorldSnapshot fresh = parseWorld(json);
            if (fresh == null) return;
            world = fresh;
            petView.push(json);
            hud.update(world);
            if (world.toast != null && !world.toast.isEmpty() && !world.toast.equals(lastTuneToast)) {
                lastTuneToast = world.toast;
                hud.toast(world.toast);
            }
        } catch (RuntimeException e) {
            hud.toast("튜닝 오류: " + e.getMessage());
        }
    }

    @Override
    public void onTeach() {
        showTeachDialog();
    }

    @Override
    public void onMic() {
        startListening();
    }

    @Override
    public void onToggleService() {
        toggleBackground();
    }

    @Override
    public void onObserver(boolean on) {
        // ⛶(전체 화면) 버튼의 상태를 그대로 따른다 — 켜면 숨기고, 끄면 시스템 바를 돌려놓는다.
        applyImmersive(on);
    }

    @Override
    public void onExit() {
        finish();
    }

    // ------------------------------------------------------------ 효과음 · 업데이트 (v4.2.1)

    /** 🔊 / 🔇 — WebAudio 쪽 음소거를 켜고 끈다. */
    @Override
    public void onSoundToggle() {
        soundOn = !soundOn;
        getSharedPreferences(PREFS, MODE_PRIVATE).edit().putBoolean(KEY_SOUND, soundOn).apply();
        hud.setSoundState(soundOn);
        petView.setSound(soundOn);
        hud.toast(soundOn ? "효과음을 켰어요 🔊" : "효과음을 껐어요 🔇");
    }

    /** ⬇ — update-list 의 versions.json 을 읽어 새 버전이면 안내 → 내려받아 설치. */
    @Override
    public void onUpdateCheck() {
        hud.setUpdateBusy(true);
        hud.toast("업데이트를 확인하는 중…");
        Updater.checkAsync(this, (info, error) -> {
            hud.setUpdateBusy(false);
            if (info == null) {
                hud.toast("업데이트 확인 실패: " + (error == null ? "알 수 없는 오류" : error));
                return;
            }
            if (!UpdateCheck.isNewer(info.versionCode, info.latestVersion,
                    BuildConfig.VERSION_CODE, BuildConfig.VERSION_NAME)) {
                hud.toast("이미 최신 버전이에요 (" + BuildConfig.VERSION_NAME + ")");
                return;
            }
            askUpdate(info);
        });
    }

    private void askUpdate(UpdateCheck.Info info) {
        StringBuilder msg = new StringBuilder();
        msg.append("지금 ").append(BuildConfig.VERSION_NAME)
                .append("  →  새 버전 ").append(info.latestVersion);
        if (info.notes != null && !info.notes.isEmpty()) msg.append("\n\n").append(info.notes);
        if (info.apkSize > 0) msg.append("\n\n크기 ").append(human(info.apkSize));
        new AlertDialog.Builder(this)
                .setTitle("새 버전이 나왔어요")
                .setMessage(msg.toString())
                .setPositiveButton("내려받아 설치", (d, w) -> startUpdate(info))
                .setNegativeButton("나중에", null)
                .show();
    }

    private void startUpdate(UpdateCheck.Info info) {
        final AlertDialog progress = new AlertDialog.Builder(this)
                .setTitle("내려받는 중")
                .setMessage("0%")
                .setCancelable(false)
                .create();
        progress.show();
        Updater.downloadAndInstall(this, info, new Updater.Progress() {
            @Override
            public void onProgress(int percent, long bytes, long total) {
                String text = percent >= 0
                        ? percent + "%   " + human(bytes) + " / " + human(total)
                        : human(bytes) + " 받는 중";
                try {
                    progress.setMessage(text);
                } catch (RuntimeException ignored) {
                }
            }

            @Override
            public void onDone(java.io.File apk, String error) {
                try {
                    if (progress.isShowing()) progress.dismiss();
                } catch (RuntimeException ignored) {
                }
                if (apk == null) {
                    hud.toast("업데이트 실패: " + (error == null ? "알 수 없는 오류" : error));
                } else if (error != null) {
                    hud.toast(error);
                } else {
                    hud.toast("설치 화면을 열었어요 — [설치]를 눌러 주세요");
                }
            }
        });
    }

    /** 바이트를 사람이 읽는 크기로. */
    private static String human(long bytes) {
        if (bytes <= 0) return "0KB";
        if (bytes < 1024 * 1024) return Math.round(bytes / 1024.0) + "KB";
        return String.format(java.util.Locale.KOREA, "%.1fMB", bytes / (1024.0 * 1024.0));
    }

    // ------------------------------------------------------------ 가르치기

    private void showTeachDialog() {
        if (states.isEmpty()) {
            hud.toast("상태 목록이 아직 없어요.");
            return;
        }
        if (lastText == null) {
            hud.toast("먼저 로봇에게 말을 걸어 주세요.");
            return;
        }
        final int[] picked = {11 * 4 + 1};
        final boolean[] all = {false};

        ScrollView scroll = new ScrollView(this);
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setPadding(dp(16), dp(8), dp(16), dp(6));

        TextView guide = new TextView(this);
        guide.setText("이 말에 어울리는 감정과 강도를 골라 주세요.\n\"" + lastText + "\"");
        guide.setTextSize(12.5f);
        guide.setTextColor(0xFF5A5266);
        box.addView(guide);

        LinearLayout targetRow = new LinearLayout(this);
        targetRow.setOrientation(LinearLayout.HORIZONTAL);
        LinearLayout.LayoutParams trp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        trp.topMargin = dp(8);
        box.addView(targetRow, trp);

        WorldPet sel = world == null ? null : world.pet(hud.selected());
        String selName = sel == null ? "선택한 로봇" : sel.name;
        Button toOne = new Button(this);
        toOne.setText(selName + "에게");
        toOne.setAllCaps(false);
        toOne.setTextSize(11.5f);
        Button toAll = new Button(this);
        toAll.setText("모두에게");
        toAll.setAllCaps(false);
        toAll.setTextSize(11.5f);
        targetRow.addView(toOne, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
        targetRow.addView(toAll, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        TextView preview = new TextView(this);
        preview.setTextSize(13f);
        preview.setTextColor(0xFF2E2634);
        preview.setGravity(Gravity.CENTER);
        preview.setPadding(0, dp(6), 0, dp(2));
        box.addView(preview);

        PetView mini = new PetView(this);
        box.addView(mini, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(132)));

        TextView emotionLabel = new TextView(this);
        emotionLabel.setText("감정 (30)");
        emotionLabel.setTextSize(11.5f);
        emotionLabel.setTextColor(0xFF8C8496);
        LinearLayout.LayoutParams llp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        llp.topMargin = dp(6);
        box.addView(emotionLabel, llp);

        GridLayout grid = new GridLayout(this);
        grid.setColumnCount(3);
        box.addView(grid);

        List<Button> chips = new ArrayList<>();
        List<Button> intensities = new ArrayList<>();

        Runnable refresh = () -> {
            int id = Math.max(0, Math.min(states.size() - 1, picked[0]));
            PetState s = states.get(id);
            preview.setText(s.name + "  (id " + s.id + ")");
            mini.setSingleState(s);
            for (int i = 0; i < chips.size(); i++) {
                Button b = chips.get(i);
                boolean on = i == picked[0] / 4;
                b.setBackgroundColor(on ? 0xFFFFE3A6 : 0x00000000);
                b.setTextColor(on ? 0xFF6B4B00 : 0xFF3A3040);
            }
            for (int i = 0; i < intensities.size(); i++) {
                Button b = intensities.get(i);
                boolean on = i == picked[0] % 4;
                b.setBackgroundColor(on ? 0xFFFFD9E2 : 0x00000000);
                b.setTextColor(on ? 0xFF7A2E44 : 0xFF3A3040);
            }
        };

        for (int e = 0; e < 30 && e * 4 < states.size(); e++) {
            final int emotion = e;
            Button b = new Button(this);
            b.setText(states.get(e * 4).emotion);
            b.setAllCaps(false);
            b.setTextSize(11f);
            b.setPadding(0, 0, 0, 0);
            b.setMinHeight(dp(40));
            b.setMinWidth(0);
            GridLayout.LayoutParams gp = new GridLayout.LayoutParams();
            gp.width = 0;
            gp.columnSpec = GridLayout.spec(e % 3, 1, 1f);
            gp.setMargins(dp(2), dp(1), dp(2), dp(1));
            grid.addView(b, gp);
            b.setOnClickListener(v -> {
                picked[0] = emotion * 4 + (picked[0] % 4);
                refresh.run();
            });
            chips.add(b);
        }

        TextView intensityLabel = new TextView(this);
        intensityLabel.setText("강도");
        intensityLabel.setTextSize(11.5f);
        intensityLabel.setTextColor(0xFF8C8496);
        LinearLayout.LayoutParams ilp2 = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        ilp2.topMargin = dp(6);
        box.addView(intensityLabel, ilp2);

        LinearLayout intensityRow = new LinearLayout(this);
        intensityRow.setOrientation(LinearLayout.HORIZONTAL);
        box.addView(intensityRow);
        for (int v = 0; v < 4 && v < states.size(); v++) {
            final int level = v;
            Button b = new Button(this);
            b.setText(states.get(v).variant);
            b.setAllCaps(false);
            b.setTextSize(12f);
            intensityRow.addView(b, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
            b.setOnClickListener(vw -> {
                picked[0] = (picked[0] / 4) * 4 + level;
                refresh.run();
            });
            intensities.add(b);
        }

        scroll.addView(box);

        AlertDialog dialog = new AlertDialog.Builder(this)
                .setTitle("다른 반응 가르치기")
                .setView(scroll)
                .setPositiveButton("가르치기", null)
                .setNegativeButton("취소", null)
                .create();
        final String taught = lastText;
        dialog.setOnShowListener(d -> {
            toOne.setBackgroundColor(0xFFFFE3A6);
            toOne.setOnClickListener(v -> {
                all[0] = false;
                toOne.setBackgroundColor(0xFFFFE3A6);
                toAll.setBackgroundColor(0x00000000);
            });
            toAll.setOnClickListener(v -> {
                all[0] = true;
                toAll.setBackgroundColor(0xFFFFE3A6);
                toOne.setBackgroundColor(0x00000000);
            });
            dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener(v -> {
                int id = Math.max(0, Math.min(states.size() - 1, picked[0]));
                int target = all[0] ? -1 : hud.selected();
                String json = NativePet.nativeWorldTeach(handle, taught, target, id);
                WorldSnapshot fresh = parseWorld(json);
                if (fresh == null) {
                    dialog.dismiss();
                    return;
                }
                world = fresh;
                hud.update(world);
                WorldPet p = world.pet(all[0] ? 0 : target);
                lastSay = "가르쳤어요: \"" + taught + "\" → " + states.get(id).name
                        + (all[0] ? " (모두에게)" : " (" + (p == null ? "" : p.name) + "에게)");
                hud.setChrome(lastSay);
                hud.toast(lastSay);
                dialog.dismiss();
            });
        });
        dialog.show();
        refresh.run();
        mini.setSingleState(states.get(picked[0]));
    }

    // ------------------------------------------------------------ 24시간 백그라운드

    private void toggleBackground() {
        boolean on = !PetWorldService.isEnabled(this);
        setBackground(on);
        hud.setServiceOn(on);
    }

    private void setBackground(boolean on) {
        if (on) {
            if (Build.VERSION.SDK_INT >= 33
                    && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
                requestPermissions(new String[]{Manifest.permission.POST_NOTIFICATIONS}, REQ_NOTIFY);
            }
            PetWorldService.setEnabled(this, true);
            startWorldService(PetWorldService.ACTION_START);
            hud.toast("24시간 생활을 켰어요. 알림에서도 볼 수 있어요.");
        } else {
            PetWorldService.setEnabled(this, false);
            stopService(new Intent(this, PetWorldService.class));
            hud.toast("24시간 생활을 껐어요.");
        }
    }

    private void startWorldService(String action) {
        Intent i = new Intent(this, PetWorldService.class);
        i.setAction(action);
        try {
            if (PetWorldService.ACTION_START.equals(action) || PetWorldService.ACTION_RESUME.equals(action)) {
                // 서비스가 startForeground 를 부르므로 언제나 포그라운드로 띄운다.
                startForegroundService(i);
            } else {
                startService(i);
            }
        } catch (RuntimeException e) {
            hud.toast("백그라운드 시작 실패: " + e.getMessage());
        }
    }

    // ------------------------------------------------------------ 음성 귀

    private void startListening() {
        if (listening) {
            stopListening();
            return;
        }
        if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[]{Manifest.permission.RECORD_AUDIO}, REQ_AUDIO);
            return;
        }
        if (!SpeechRecognizer.isRecognitionAvailable(this)) {
            hud.toast("이 기기에서는 음성 인식을 쓸 수 없어요. 텍스트로 말해 주세요.");
            return;
        }
        if (recognizer == null) {
            recognizer = SpeechRecognizer.createSpeechRecognizer(this);
            recognizer.setRecognitionListener(this);
        }
        Intent intent = new Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH);
        intent.putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM);
        intent.putExtra(RecognizerIntent.EXTRA_LANGUAGE, "ko-KR");
        intent.putExtra(RecognizerIntent.EXTRA_LANGUAGE_PREFERENCE, "ko-KR");
        intent.putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true);
        intent.putExtra(RecognizerIntent.EXTRA_MAX_RESULTS, 3);
        intent.putExtra(RecognizerIntent.EXTRA_CALLING_PACKAGE, getPackageName());
        try {
            recognizer.startListening(intent);
            listening = true;
            hud.setListening(true);
            hud.toast("듣고 있어요. 편하게 말해 주세요.");
        } catch (RuntimeException e) {
            listening = false;
            hud.setListening(false);
            hud.toast("음성 인식을 시작하지 못했어요: " + e.getMessage());
        }
    }

    private void stopListening() {
        if (recognizer != null) {
            try {
                recognizer.stopListening();
            } catch (RuntimeException ignored) {
            }
        }
        finishListening();
    }

    private void finishListening() {
        listening = false;
        hud.setListening(false);
    }

    @Override
    public void onRequestPermissionsResult(int requestCode, String[] permissions, int[] grantResults) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults);
        if (requestCode == REQ_AUDIO) {
            if (grantResults.length > 0 && grantResults[0] == PackageManager.PERMISSION_GRANTED) {
                startListening();
            } else {
                hud.toast("마이크 권한이 없어 음성으로는 들을 수 없어요.");
            }
        } else if (requestCode == REQ_NOTIFY) {
            if (grantResults.length > 0 && grantResults[0] == PackageManager.PERMISSION_GRANTED) {
                hud.toast("알림 권한을 받았어요.");
            }
        }
    }

    @Override
    public void onReadyForSpeech(Bundle params) {
        hud.toast("듣고 있어요…");
    }

    @Override
    public void onBeginningOfSpeech() {
    }

    @Override
    public void onRmsChanged(float rmsdB) {
    }

    @Override
    public void onBufferReceived(byte[] buffer) {
    }

    @Override
    public void onEndOfSpeech() {
        finishListening();
    }

    @Override
    public void onError(int error) {
        finishListening();
        hud.toast(speechError(error));
    }

    @Override
    public void onResults(Bundle results) {
        finishListening();
        String text = best(results);
        if (text == null || text.trim().isEmpty()) {
            hud.toast("잘 못 들었어요. 다시 말해 주세요.");
            return;
        }
        hud.heardText(text);
        onSay(text);
    }

    @Override
    public void onPartialResults(Bundle partialResults) {
        String text = best(partialResults);
        if (text == null || text.trim().isEmpty()) return;
        long now = System.currentTimeMillis();
        if (now - lastPartialAt < 380) return;
        lastPartialAt = now;
        hud.partialText(text);
    }

    @Override
    public void onEvent(int eventType, Bundle params) {
    }

    private String best(Bundle bundle) {
        if (bundle == null) return null;
        ArrayList<String> list = bundle.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION);
        if (list == null || list.isEmpty()) return null;
        return list.get(0);
    }

    private String speechError(int error) {
        switch (error) {
            case SpeechRecognizer.ERROR_NO_MATCH:
                return "잘 못 들었어요. 한 번 더 말해 주세요.";
            case SpeechRecognizer.ERROR_SPEECH_TIMEOUT:
                return "아무 말도 들리지 않았어요.";
            case SpeechRecognizer.ERROR_INSUFFICIENT_PERMISSIONS:
                return "마이크 권한이 없어요.";
            case SpeechRecognizer.ERROR_RECOGNIZER_BUSY:
                return "음성 인식이 바빠요. 잠시 뒤 다시 눌러 주세요.";
            case SpeechRecognizer.ERROR_NETWORK:
            case SpeechRecognizer.ERROR_NETWORK_TIMEOUT:
                return "음성 인식 서버에 연결하지 못했어요. 텍스트로 말해 주세요.";
            default:
                return "음성 인식 오류(" + error + "). 텍스트로 말해 주세요.";
        }
    }

    // ------------------------------------------------------------ 생명주기

    @Override
    protected void onResume() {
        super.onResume();
        petView.onResume();
        hud.setServiceOn(PetWorldService.isEnabled(this));
        // 설치 권한을 켜고 돌아왔으면 받아 둔 APK 로 이어서 설치한다(v4.2.1).
        String pendingInstall = Updater.resumePending(this);
        if (pendingInstall != null) hud.toast(pendingInstall);
        if (PetWorldService.isEnabled(this)) startWorldService(PetWorldService.ACTION_PAUSE);
        if (handle != 0) {
            long last = getSharedPreferences(PREFS, MODE_PRIVATE).getLong(KEY_LAST_TICK, 0L);
            long gap = last == 0L ? 0L : (System.currentTimeMillis() - last) / 1000L;
            String json;
            if (gap >= 10L) {
                // 백그라운드 서비스가 저장해 둔 최신 상태를 먼저 읽어 온다 —
                // 메모리 상태로 그 사이 진행을 덮어쓰지 않는다.
                NativePet.nativeWorldReload(handle);
                json = NativePet.nativeWorldTick(handle, Math.min((float) gap, 86_400f));
            } else {
                json = NativePet.nativeWorld(handle);
            }
            WorldSnapshot fresh = parseWorld(json);
            if (fresh != null) {
                world = fresh;
                petView.push(json);
                hud.update(world);
                hud.setChrome(world.summary);
            }
            rememberTick(System.currentTimeMillis());
        }
        ticker.removeCallbacks(tickTask);
        ticker.postDelayed(tickTask, TICK_MS);
    }

    @Override
    protected void onPause() {
        ticker.removeCallbacks(tickTask);
        if (listening) stopListening();
        if (handle != 0) NativePet.nativeWorldSave(handle);
        if (PetWorldService.isEnabled(this)) startWorldService(PetWorldService.ACTION_RESUME);
        petView.onPause();
        super.onPause();
    }

    @Override
    protected void onDestroy() {
        ticker.removeCallbacks(tickTask);
        if (recognizer != null) {
            try {
                recognizer.destroy();
            } catch (RuntimeException ignored) {
            }
            recognizer = null;
        }
        if (hud != null) hud.destroy();
        if (handle != 0) {
            NativePet.nativeClose(handle);
            handle = 0;
        }
        super.onDestroy();
    }

    // ------------------------------------------------------------ PetHud.Glue (3D 화면 다리)

    @Override
    public boolean eyeOn() {
        return petView != null && petView.eyeOn();
    }

    @Override
    public int eyePet() {
        return petView == null ? -1 : petView.eyePet();
    }

    @Override
    public void setEye(int petIndex) {
        if (petView != null) petView.setEye(petIndex);
    }

    @Override
    public boolean inBuilding() {
        return petView != null && petView.inBuilding();
    }

    @Override
    public int enterBuilding(int index) {
        return petView == null ? -1 : petView.enterBuilding(index);
    }

    @Override
    public void exitBuilding() {
        if (petView != null) petView.exitBuilding();
    }

    @Override
    public String buildingInfo(int index) {
        return petView == null ? "" : petView.buildingInfo(index);
    }

    @Override
    public String overlay() {
        return petView == null ? "" : petView.overlay();
    }

    @Override
    public void home() {
        if (petView != null) petView.home();
    }
}
