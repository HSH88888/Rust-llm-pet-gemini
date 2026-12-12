package com.hsh88888.rustpet;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.graphics.drawable.Icon;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;

/**
 * 24시간 백그라운드 생활 서비스.
 *
 * 화면을 끄거나 앱을 나가도 8초마다 가볍게 틱(배터리 절약)해서 로봇들이 계속 돌아다니고,
 * 서로 만나 감정이 변하고 친밀도를 쌓는다. 앱으로 돌아오면 그 사이 흐른 시간을
 * 러스트 쪽 `catch_up` 이 보정한다. 상단 알림에 지금 월드 요약을 띄운다.
 */
public class PetWorldService extends Service {
    public static final String ACTION_START = "com.hsh88888.rustpet.world.START";
    public static final String ACTION_PAUSE = "com.hsh88888.rustpet.world.PAUSE";
    public static final String ACTION_RESUME = "com.hsh88888.rustpet.world.RESUME";
    public static final String ACTION_STOP = "com.hsh88888.rustpet.world.STOP";

    private static final String PREFS = "rust_pet_world";
    private static final String KEY_ENABLED = "background24";
    private static final String CHANNEL = "pet_world";
    private static final int NOTIFICATION_ID = 77;
    private static final long TICK_MS = 8000L;

    private final Handler handler = new Handler(Looper.getMainLooper());
    private long handle;
    private long lastAt;
    private String summary = "30마리 생활 중";
    private boolean ticking;

    private final Runnable tick = new Runnable() {
        @Override
        public void run() {
            if (!ticking) return;
            step();
            handler.postDelayed(this, TICK_MS);
        }
    };

    public static boolean isEnabled(Context context) {
        return context.getSharedPreferences(PREFS, MODE_PRIVATE).getBoolean(KEY_ENABLED, false);
    }

    public static void setEnabled(Context context, boolean enabled) {
        SharedPreferences p = context.getSharedPreferences(PREFS, MODE_PRIVATE);
        p.edit().putBoolean(KEY_ENABLED, enabled).apply();
    }

    @Override
    public void onCreate() {
        super.onCreate();
        createChannel();
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        String action = intent == null || intent.getAction() == null ? ACTION_RESUME : intent.getAction();
        if (ACTION_STOP.equals(action)) {
            setEnabled(this, false);
            stopSelf();
            return START_NOT_STICKY;
        }
        // startForegroundService 로 띄운 경우 5초 안에 포그라운드를 알려야 한다 — PAUSE 도 포함.
        startForeground(NOTIFICATION_ID, buildNotification());
        if (ACTION_PAUSE.equals(action)) {
            // 앱이 화면에 보이는 동안은 앱이 직접 굴린다. 알림은 유지.
            ticking = false;
            handler.removeCallbacks(tick);
            return START_STICKY;
        }
        if (handle == 0) {
            if (!NativePet.load()) {
                return START_NOT_STICKY;
            }
            handle = NativePet.nativeWorldOpen(getFilesDir().getAbsolutePath());
        } else {
            // 앱이 마지막으로 저장한 상태를 먼저 읽어 온다 — 서비스의 옛 메모리로 덮어쓰지 않게.
            NativePet.nativeWorldReload(handle);
        }
        if (!ticking) {
            ticking = true;
            lastAt = System.currentTimeMillis();
            handler.removeCallbacks(tick);
            handler.postDelayed(tick, TICK_MS);
        }
        return START_STICKY;
    }

    private void step() {
        if (handle == 0) return;
        long now = System.currentTimeMillis();
        float dt = Math.max(1f, Math.min(120f, (now - lastAt) / 1000f));
        lastAt = now;
        try {
            String json = NativePet.nativeWorldTick(handle, dt);
            WorldSnapshot w = WorldSnapshot.parse(json);
            if (w.ok && !w.summary.isEmpty()) {
                summary = w.summary;
            }
            NativePet.nativeWorldSave(handle);
            getSharedPreferences("rust_pet_world", MODE_PRIVATE).edit()
                    .putLong("last_tick_wall", now).apply();
            // 두뇌 자기개선 — 4시간에 한 번, 화면 틱을 막지 않도록 따로 스레드에서.
            long lastImprove = getSharedPreferences("rust_pet_world", MODE_PRIVATE)
                    .getLong("last_self_improve_wall", 0L);
            if (now - lastImprove > 4L * 3600L * 1000L) {
                getSharedPreferences("rust_pet_world", MODE_PRIVATE).edit()
                        .putLong("last_self_improve_wall", now).apply();
                final long h = handle;
                new Thread(() -> {
                    try {
                        NativePet.nativeWorldSelfImprove(h);
                    } catch (RuntimeException ignored) {
                    }
                }, "pet-self-improve").start();
            }
        } catch (RuntimeException ignored) {
        }
        NotificationManager nm = (NotificationManager) getSystemService(NOTIFICATION_SERVICE);
        if (nm != null) nm.notify(NOTIFICATION_ID, buildNotification());
    }

    private void createChannel() {
        if (Build.VERSION.SDK_INT < 26) return;
        NotificationManager nm = (NotificationManager) getSystemService(NOTIFICATION_SERVICE);
        if (nm == null) return;
        NotificationChannel ch = new NotificationChannel(CHANNEL, "펫 24시간 생활",
                NotificationManager.IMPORTANCE_LOW);
        ch.setDescription("로봇 30마리가 3D 마을에서 계속 생활해요");
        ch.setShowBadge(false);
        nm.createNotificationChannel(ch);
    }

    private Notification buildNotification() {
        Intent open = new Intent(this, MainActivity.class);
        open.setFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP | Intent.FLAG_ACTIVITY_CLEAR_TOP);
        int piFlags = PendingIntent.FLAG_UPDATE_CURRENT;
        if (Build.VERSION.SDK_INT >= 23) piFlags |= PendingIntent.FLAG_IMMUTABLE;
        PendingIntent pi = PendingIntent.getActivity(this, 0, open, piFlags);

        Notification.Builder b = Build.VERSION.SDK_INT >= 26
                ? new Notification.Builder(this, CHANNEL)
                : new Notification.Builder(this);
        Intent stop = new Intent(this, PetWorldService.class);
        stop.setAction(ACTION_STOP);
        PendingIntent stopPi = PendingIntent.getService(this, 1, stop, piFlags);

        b.setContentTitle("🐾 " + summary)
                .setContentText("탭하면 15마리를 만나러 가요")
                .setSmallIcon(R.drawable.ic_stat_paw)
                .setContentIntent(pi)
                .addAction(new Notification.Action.Builder(Icon.createWithResource(this, R.drawable.ic_stat_paw), "24시간 끄기", stopPi).build())
                .setOngoing(true)
                .setOnlyAlertOnce(true)
                .setShowWhen(false);
        if (Build.VERSION.SDK_INT >= 21) {
            b.setColor(0xFFFFC440);
        }
        return b.build();
    }

    @Override
    public void onDestroy() {
        ticking = false;
        handler.removeCallbacks(tick);
        if (handle != 0) {
            NativePet.nativeWorldSave(handle);
            NativePet.nativeClose(handle);
            handle = 0;
        }
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }
}
