package com.hsh88888.rustpet;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.provider.Settings;

import java.io.BufferedInputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.security.MessageDigest;

/**
 * 업데이트 실행 — 확인(네트워크) · 내려받기 · 설치까지. 판단 자체는 {@link UpdateCheck} 가 한다.
 *
 * <p>설치는 `content://` URI 로 넘긴다(API 24+ 에서 `file://` 는 FileUriExposedException).
 * 이 앱은 androidx 를 쓰지 않으므로 `FileProvider` 대신 같은 일을 하는 아주 작은
 * {@link ApkFileProvider} 를 직접 둔다(APK 용량 그대로).</p>
 */
public final class Updater {

    /** 결과는 언제나 메인 스레드로 온다. */
    public interface Callback {
        void onResult(UpdateCheck.Info info, String error);
    }

    public interface Progress {
        /** percent < 0 이면 크기를 모른다. */
        void onProgress(int percent, long bytes, long total);

        /** apk != null 이면 설치 화면까지 넘겼다. */
        void onDone(File apk, String error);
    }

    private static final int CONNECT_TIMEOUT = 12000;
    private static final int READ_TIMEOUT = 20000;
    private static final Handler MAIN = new Handler(Looper.getMainLooper());

    /** 사용자가 설치 권한을 주고 돌아오면 이어서 설치할 파일. */
    private static File pendingApk;

    private Updater() {
    }

    public static File apkDir(Context c) {
        File d = new File(c.getCacheDir(), "apk");
        if (!d.exists()) d.mkdirs();
        return d;
    }

    /** versions.json 을 받아 이 앱 항목을 돌려준다(백그라운드). */
    public static void checkAsync(final Activity act, final Callback cb) {
        new Thread(() -> {
            UpdateCheck.Info info = null;
            String err = null;
            try {
                String body = get(UpdateCheck.VERSIONS_URL);
                info = UpdateCheck.parse(body, act.getPackageName());
                if (info == null) err = "목록에 이 앱이 없어요";
                else if (!info.hasApk()) err = "내려받을 주소가 비어 있어요";
            } catch (Exception e) {
                err = e.getClass().getSimpleName() + (e.getMessage() == null ? "" : ": " + e.getMessage());
            }
            final UpdateCheck.Info fi = info;
            final String fe = err;
            MAIN.post(() -> cb.onResult(fi, fe));
        }, "update-check").start();
    }

    /** APK 를 캐시에 받아 두고(있으면 다시 받지 않는다) 설치 화면을 띄운다. */
    public static void downloadAndInstall(final Activity act, final UpdateCheck.Info info,
                                          final Progress cb) {
        new Thread(() -> {
            File out = null;
            String err = null;
            try {
                File dir = apkDir(act);
                out = new File(dir, "rust-pet-" + info.safeVersion() + ".apk");
                boolean ok = out.exists() && out.length() > 100_000
                        && (info.apkSize <= 0 || Math.abs(out.length() - info.apkSize) < 4096);
                if (!ok) {
                    out.delete();
                    out = get(info.apkUrl, out, cb);
                }
                if (info.sha256 != null && info.sha256.length() == 64) {
                    String got = sha256(out);
                    if (!info.sha256.equalsIgnoreCase(got)) {
                        out.delete();
                        throw new IllegalStateException("내려받은 파일이 손상됐어요(sha256 불일치)");
                    }
                }
            } catch (Exception e) {
                err = e.getClass().getSimpleName() + (e.getMessage() == null ? "" : ": " + e.getMessage());
                if (out != null) out.delete();
                out = null;
            }
            final File f = out;
            final String fe = err;
            MAIN.post(() -> {
                if (f == null) {
                    cb.onDone(null, fe);
                    return;
                }
                String started = install(act, f);
                if (started == null) cb.onDone(f, null);
                else cb.onDone(f, started);
            });
        }, "update-download").start();
    }

    /**
     * 설치 화면을 띄운다. 권한(알 수 없는 앱 설치)이 없으면 설정 화면을 열고 그 사실을 알린다.
     *
     * @return 문제가 있으면 사람이 읽을 문장, 넘겼으면 null
     */
    public static String install(Activity act, File apk) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && !act.getPackageManager().canRequestPackageInstalls()) {
            pendingApk = apk;
            try {
                Intent s = new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES);
                s.setData(Uri.parse("package:" + act.getPackageName()));
                act.startActivity(s);
                return "설치 권한을 켜 주세요 — 켜고 돌아오면 이어서 설치합니다";
            } catch (RuntimeException e) {
                return "설치 권한이 없어 설치하지 못했어요(" + e.getMessage() + ")";
            }
        }
        pendingApk = null;
        try {
            Uri uri = ApkFileProvider.uriFor(act, apk);
            Intent i = new Intent(Intent.ACTION_VIEW);
            i.setDataAndType(uri, "application/vnd.android.package-archive");
            i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_ACTIVITY_NEW_TASK);
            act.startActivity(i);
            return null;
        } catch (RuntimeException e) {
            return "설치 화면을 열지 못했어요: " + e.getMessage();
        }
    }

    /** 설정 화면에서 돌아왔을 때 — 권한이 생겼으면 받아 둔 APK 로 이어서 설치한다. */
    public static String resumePending(Activity act) {
        File f = pendingApk;
        if (f == null || !f.exists()) {
            pendingApk = null;
            return null;
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && !act.getPackageManager().canRequestPackageInstalls()) {
            return null;
        }
        return install(act, f);
    }

    // ------------------------------------------------------------ 통신

    private static HttpURLConnection open(String url) throws Exception {
        HttpURLConnection c = (HttpURLConnection) new URL(url).openConnection();
        c.setConnectTimeout(CONNECT_TIMEOUT);
        c.setReadTimeout(READ_TIMEOUT);
        c.setInstanceFollowRedirects(true);
        c.setRequestProperty("User-Agent", "rust-pet-updater");
        c.setRequestProperty("Cache-Control", "no-cache");
        int code = c.getResponseCode();
        if (code < 200 || code >= 300) {
            c.disconnect();
            throw new IllegalStateException("HTTP " + code);
        }
        return c;
    }

    private static String get(String url) throws Exception {
        HttpURLConnection c = open(url);
        try {
            InputStream in = new BufferedInputStream(c.getInputStream());
            StringBuilder b = new StringBuilder();
            byte[] buf = new byte[8192];
            int n;
            while ((n = in.read(buf)) > 0) b.append(new String(buf, 0, n, "UTF-8"));
            in.close();
            return b.toString();
        } finally {
            c.disconnect();
        }
    }

    private static File get(String url, File out, Progress cb) throws Exception {
        HttpURLConnection c = open(url);
        File tmp = new File(out.getParentFile(), out.getName() + ".part");
        long total = c.getContentLengthLong();
        try {
            InputStream in = new BufferedInputStream(c.getInputStream());
            FileOutputStream fos = new FileOutputStream(tmp);
            byte[] buf = new byte[16384];
            long got = 0;
            int n;
            int lastPct = -1;
            while ((n = in.read(buf)) > 0) {
                fos.write(buf, 0, n);
                got += n;
                if (cb != null) {
                    int pct = total > 0 ? (int) (got * 100 / total) : -1;
                    if (pct != lastPct) {
                        lastPct = pct;
                        final int fp = pct;
                        final long fg = got;
                        final long ft = total;
                        MAIN.post(() -> cb.onProgress(fp, fg, ft));
                    }
                }
            }
            fos.flush();
            fos.close();
            in.close();
            if (!tmp.renameTo(out)) {
                tmp.delete();
                throw new IllegalStateException("파일을 저장하지 못했어요");
            }
            return out;
        } finally {
            c.disconnect();
            if (tmp.exists()) tmp.delete();
        }
    }

    private static String sha256(File f) throws Exception {
        MessageDigest md = MessageDigest.getInstance("SHA-256");
        InputStream in = new BufferedInputStream(new java.io.FileInputStream(f));
        byte[] buf = new byte[16384];
        int n;
        while ((n = in.read(buf)) > 0) md.update(buf, 0, n);
        in.close();
        StringBuilder b = new StringBuilder();
        for (byte x : md.digest()) b.append(String.format("%02x", x));
        return b.toString();
    }
}
