package nl.tim.dartscheme;

import android.app.PendingIntent;
import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProvider;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.LinearGradient;
import android.graphics.Paint;
import android.graphics.RadialGradient;
import android.graphics.Shader;
import android.os.Bundle;
import android.view.View;
import android.widget.RemoteViews;
import java.io.File;
import java.io.FileInputStream;
import java.nio.charset.StandardCharsets;
import org.json.JSONArray;
import org.json.JSONObject;

/** Widget 4×2: lijst met live, gevolgde en volgende partijen. Bevat ook de gedeelde tekencode. */
public class DartWidget extends AppWidgetProvider {
    static { System.loadLibrary("dartscheme"); }

    static native void nativeRefresh(String dataDir);

    static final int LIST = 0, NEXT = 1, SQUARE = 2, BIG = 3;

    static final int[] ROW = {R.id.row1, R.id.row2, R.id.row3, R.id.row4, R.id.row5, R.id.row6};
    static final int[] LEFT = {R.id.left1, R.id.left2, R.id.left3, R.id.left4, R.id.left5, R.id.left6};
    static final int[] NAMES = {R.id.names1, R.id.names2, R.id.names3, R.id.names4, R.id.names5, R.id.names6};
    static final int[] SCORE = {R.id.score1, R.id.score2, R.id.score3, R.id.score4, R.id.score5, R.id.score6};

    @Override
    public void onUpdate(Context context, AppWidgetManager mgr, int[] ids) {
        refresh(context, goAsync());
    }

    static boolean hasWidgets(Context c) {
        AppWidgetManager m = AppWidgetManager.getInstance(c);
        for (Class<?> k : new Class<?>[]{DartWidget.class, WidgetNext.class, WidgetSquare.class, WidgetBig.class}) {
            if (m.getAppWidgetIds(new ComponentName(c, k)).length > 0) return true;
        }
        return false;
    }

    @Override
    public void onAppWidgetOptionsChanged(Context context, AppWidgetManager mgr, int id, Bundle opts) {
        renderAll(context);
    }

    static void refresh(Context context, PendingResult pr) {
        final Context c = context.getApplicationContext();
        renderAll(c);
        // start de slimme verversing; Rust bepaalt daarna zelf wanneer de volgende nodig is
        Notifier.scheduleCheck(c, 5_000L);
        new Thread(() -> {
            try {
                nativeRefresh(c.getFilesDir().getAbsolutePath());
                renderAll(c);
            } catch (Throwable t) {
                android.util.Log.w("dartscheme", "widget verversen mislukt", t);
            } finally {
                if (pr != null) pr.finish();
            }
        }).start();
    }

    static void renderAll(Context c) {
        JSONObject data = read(c);
        render(c, data, DartWidget.class, LIST, R.layout.widget);
        render(c, data, WidgetNext.class, NEXT, R.layout.widget_next);
        render(c, data, WidgetSquare.class, SQUARE, R.layout.widget_square);
        render(c, data, WidgetBig.class, BIG, R.layout.widget_big);
    }

    static JSONObject read(Context c) {
        try {
            File f = new File(c.getFilesDir(), "widget.json");
            if (!f.exists()) return new JSONObject();
            byte[] b = new byte[(int) f.length()];
            try (FileInputStream in = new FileInputStream(f)) {
                int n = 0;
                while (n < b.length) { int r = in.read(b, n, b.length - n); if (r < 0) break; n += r; }
            }
            return new JSONObject(new String(b, StandardCharsets.UTF_8));
        } catch (Exception e) {
            return new JSONObject();
        }
    }

    static String names(JSONObject m, boolean longNames) {
        String a = longNames ? m.optString("p1") : m.optString("l1");
        String b = longNames ? m.optString("p2") : m.optString("l2");
        String e1 = m.optString("e1"), e2 = m.optString("e2");
        return (e1.isEmpty() ? "" : e1 + " ") + a + "  –  " + b + (e2.isEmpty() ? "" : " " + e2);
    }

    static void render(Context c, JSONObject data, Class<?> cls, int kind, int layout) {
        AppWidgetManager mgr = AppWidgetManager.getInstance(c);
        int[] ids = mgr.getAppWidgetIds(new ComponentName(c, cls));
        if (ids.length == 0) return;
        JSONObject hero = data.optJSONObject(kind == NEXT ? "next" : "hero");
        JSONArray rows = data.optJSONArray("rows");
        if (rows == null) rows = new JSONArray();
        Intent open = c.getPackageManager().getLaunchIntentForPackage(c.getPackageName());
        PendingIntent pi = PendingIntent.getActivity(c, 4, open, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        for (int id : ids) {
            Bundle o = mgr.getAppWidgetOptions(id);
            int w = o.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH, 250);
            int h = o.getInt(AppWidgetManager.OPTION_APPWIDGET_MAX_HEIGHT, 110);
            if (kind == NEXT) h = Math.max(20, h - 14);
            RemoteViews v = new RemoteViews(c.getPackageName(), layout);
            v.setOnClickPendingIntent(kind == NEXT ? R.id.widget_root : android.R.id.background, pi);
            JSONArray g1 = hero != null ? hero.optJSONArray("g1") : null;
            JSONArray g2 = hero != null ? hero.optJSONArray("g2") : null;
            v.setImageViewBitmap(R.id.bg, kind == NEXT ? pill(w, h, g1, g2) : glow(w, h, g1, g2, kind == BIG || kind == LIST ? 0.75f : 1f));
            if (hero == null) {
                v.setViewVisibility(R.id.empty, View.VISIBLE);
                v.setViewVisibility(R.id.content, View.GONE);
                mgr.updateAppWidget(id, v);
                continue;
            }
            v.setViewVisibility(R.id.empty, View.GONE);
            v.setViewVisibility(R.id.content, View.VISIBLE);
            boolean live = hero.optBoolean("live");
            switch (kind) {
                case NEXT: {
                    String s = hero.optString("score");
                    v.setTextViewText(R.id.when, hero.optString("when"));
                    v.setTextColor(R.id.when, live ? 0xFFFF6B61 : 0xCCFFFFFF);
                    String mid = s.isEmpty() ? " – " : "  " + s + "  ";
                    v.setTextViewText(R.id.match, hero.optString("l1") + mid + hero.optString("l2"));
                    String after = hero.optString("after");
                    if (live && !after.isEmpty()) {
                        v.setTextViewText(R.id.when, "● " + after);
                    }
                    break;
                }
                case SQUARE: {
                    v.setTextViewText(R.id.when, hero.optString("when"));
                    v.setTextColor(R.id.when, live ? 0xFFFF6B61 : 0xCCFFFFFF);
                    String e1 = hero.optString("e1"), e2 = hero.optString("e2");
                    v.setTextViewText(R.id.p1, (e1.isEmpty() ? "" : e1 + " ") + hero.optString("l1"));
                    v.setTextViewText(R.id.p2, (e2.isEmpty() ? "" : e2 + " ") + hero.optString("l2"));
                    String s = hero.optString("score");
                    String[] parts = s.split("–");
                    v.setTextViewText(R.id.s1, parts.length == 2 ? parts[0] : "");
                    v.setTextViewText(R.id.s2, parts.length == 2 ? parts[1] : "");
                    v.setTextViewText(R.id.round, hero.optString("round"));
                    break;
                }
                case BIG: {
                    v.setTextViewText(R.id.when, hero.optString("when"));
                    v.setTextColor(R.id.when, live ? 0xFFFF6B61 : 0xCCFFFFFF);
                    String e1 = hero.optString("e1"), e2 = hero.optString("e2");
                    v.setTextViewText(R.id.p1, (e1.isEmpty() ? "" : e1 + " ") + hero.optString("p1"));
                    v.setTextViewText(R.id.p2, (e2.isEmpty() ? "" : e2 + " ") + hero.optString("p2"));
                    String s = hero.optString("score");
                    String[] parts = s.split("–");
                    v.setTextViewText(R.id.s1, parts.length == 2 ? parts[0] : "");
                    v.setTextViewText(R.id.s2, parts.length == 2 ? parts[1] : "");
                    fillRows(v, rows, 1, 6);
                    break;
                }
                default: {
                    v.setTextViewText(R.id.title, data.optString("title", "WK Darts"));
                    fillRows(v, rows, 0, 4);
                }
            }
            mgr.updateAppWidget(id, v);
        }
    }

    static void fillRows(RemoteViews v, JSONArray rows, int from, int max) {
        for (int i = 0; i < ROW.length; i++) {
            JSONObject m = (i < max) ? rows.optJSONObject(from + i) : null;
            if (m == null) {
                try { v.setViewVisibility(ROW[i], View.GONE); } catch (Exception ignored) { }
                continue;
            }
            v.setViewVisibility(ROW[i], View.VISIBLE);
            boolean live = m.optBoolean("live");
            v.setTextViewText(LEFT[i], m.optString("left"));
            v.setTextColor(LEFT[i], live ? 0xFFFF6B61 : 0xB3FFFFFF);
            v.setTextViewText(NAMES[i], (m.optBoolean("fav") ? "★ " : "") + names(m, false));
            v.setTextViewText(SCORE[i], m.optString("score"));
        }
    }

    /** Pil: donkere basis met zachte gloed van beide landen links en rechts. */
    static Bitmap pill(int wdp, int hdp, JSONArray g1, JSONArray g2) {
        float scale = 300f / Math.max(1, Math.max(wdp, hdp));
        int w = Math.max(8, (int) (wdp * scale)), h = Math.max(8, (int) (hdp * scale));
        Bitmap b = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888);
        Canvas cv = new Canvas(b);
        Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
        p.setShader(new LinearGradient(0, 0, 0, h, 0xFF141A24, 0xFF0B0C0E, Shader.TileMode.CLAMP));
        cv.drawRect(0, 0, w, h, p);
        blob(cv, p, w * 0.02f, h * 0.15f, h * 1.5f, col(g1, 0, 0xFF3A3A3C), 0.85f);
        blob(cv, p, w * 0.18f, h * 1.05f, h * 1.2f, col(g1, 1, 0xFF3A3A3C), 0.55f);
        blob(cv, p, w * 0.98f, h * 0.15f, h * 1.5f, col(g2, 0, 0xFF3A3A3C), 0.85f);
        blob(cv, p, w * 0.82f, h * 1.05f, h * 1.2f, col(g2, 1, 0xFF3A3A3C), 0.55f);
        p.setShader(new LinearGradient(0, 0, 0, h, 0x00000000, 0x66000000, Shader.TileMode.CLAMP));
        cv.drawRect(0, 0, w, h, p);
        return b;
    }

    static int col(JSONArray a, int i, int fallback) {
        if (a == null || a.length() == 0) return fallback;
        try { return Color.parseColor(a.getString(i % a.length())); } catch (Exception e) { return fallback; }
    }

    /** Zwarte achtergrond met gloed in de landkleuren van beide spelers. */
    static Bitmap glow(int wdp, int hdp, JSONArray g1, JSONArray g2, float strength) {
        float scale = 300f / Math.max(1, Math.max(wdp, hdp));
        int w = Math.max(8, (int) (wdp * scale)), h = Math.max(8, (int) (hdp * scale));
        Bitmap b = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888);
        Canvas cv = new Canvas(b);
        cv.drawColor(0xFF000000);
        Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
        float m = Math.max(w, h);
        blob(cv, p, -0.12f * w, -0.2f * h, 0.85f * m, col(g1, 0, 0xFF3A3A3C), strength);
        blob(cv, p, 0.12f * w, 1.15f * h, 0.6f * m, col(g1, 1, 0xFF3A3A3C), strength * 0.8f);
        blob(cv, p, 1.12f * w, -0.2f * h, 0.85f * m, col(g2, 0, 0xFF3A3A3C), strength);
        blob(cv, p, 0.88f * w, 1.15f * h, 0.6f * m, col(g2, 1, 0xFF3A3A3C), strength * 0.8f);
        p.setShader(new LinearGradient(0, 0, 0, h, 0x14000000, 0x8C000000, Shader.TileMode.CLAMP));
        cv.drawRect(0, 0, w, h, p);
        return b;
    }

    static void blob(Canvas cv, Paint p, float x, float y, float r, int color, float strength) {
        int a = (int) (0xC8 * Math.min(1f, strength));
        int c0 = (color & 0x00FFFFFF) | (a << 24);
        int c1 = (color & 0x00FFFFFF) | ((a / 3) << 24);
        p.setShader(new RadialGradient(x, y, r, new int[]{c0, c1, color & 0x00FFFFFF}, new float[]{0f, 0.45f, 1f}, Shader.TileMode.CLAMP));
        cv.drawCircle(x, y, r, p);
    }
}
