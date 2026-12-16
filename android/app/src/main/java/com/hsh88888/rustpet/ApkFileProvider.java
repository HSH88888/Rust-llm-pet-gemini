package com.hsh88888.rustpet;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.Context;
import android.database.Cursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;

import java.io.File;
import java.io.FileNotFoundException;

/**
 * 내려받은 APK 한 장을 설치 화면에 넘기는 최소 ContentProvider(v4.2.1).
 *
 * <p>API 24 부터 `file://` URI 를 다른 앱에 넘기면 FileUriExposedException 이 난다. 보통은
 * androidx 의 FileProvider 를 쓰지만 이 앱은 외부 라이브러리를 넣지 않는다(초경량) — 같은 일을
 * 하는 30줄짜리 제공자를 직접 둔다. 캐시 폴더(`cache/apk/`) 안의 파일 이름만 읽을 수 있고,
 * 그 밖의 경로(`..`, 하위 폴더)는 거부한다.</p>
 */
public class ApkFileProvider extends ContentProvider {

    public static final String AUTHORITY = "com.hsh88888.rustpet.gemini.apk";

    /** 파일 하나를 가리키는 content:// 주소. */
    public static Uri uriFor(Context c, File f) {
        return new Uri.Builder()
                .scheme("content")
                .authority(AUTHORITY)
                .appendPath(f.getName())
                .build();
    }

    @Override
    public boolean onCreate() {
        return true;
    }

    @Override
    public String getType(Uri uri) {
        return "application/vnd.android.package-archive";
    }

    @Override
    public ParcelFileDescriptor openFile(Uri uri, String mode) throws FileNotFoundException {
        File f = resolve(uri);
        return ParcelFileDescriptor.open(f, ParcelFileDescriptor.MODE_READ_ONLY);
    }

    private File resolve(Uri uri) throws FileNotFoundException {
        String name = uri.getLastPathSegment();
        if (name == null || name.isEmpty() || name.contains("/") || name.contains("..")
                || !name.endsWith(".apk")) {
            throw new FileNotFoundException("허용되지 않는 이름: " + name);
        }
        Context c = getContext();
        if (c == null) throw new FileNotFoundException("컨텍스트 없음");
        File base = new File(c.getCacheDir(), "apk");
        File f = new File(base, name);
        if (!f.exists()) throw new FileNotFoundException(name);
        try {
            String root = base.getCanonicalPath();
            if (!f.getCanonicalPath().startsWith(root)) throw new FileNotFoundException(name);
        } catch (java.io.IOException e) {
            throw new FileNotFoundException(name);
        }
        return f;
    }

    @Override
    public Cursor query(Uri uri, String[] projection, String selection, String[] selectionArgs, String sortOrder) {
        return null;
    }

    @Override
    public Uri insert(Uri uri, ContentValues values) {
        return null;
    }

    @Override
    public int delete(Uri uri, String selection, String[] selectionArgs) {
        return 0;
    }

    @Override
    public int update(Uri uri, ContentValues values, String selection, String[] selectionArgs) {
        return 0;
    }
}
