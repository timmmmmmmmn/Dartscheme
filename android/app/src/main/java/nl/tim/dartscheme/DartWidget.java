package nl.tim.dartscheme;

import android.app.PendingIntent;
import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProvider;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.view.View;
import android.widget.RemoteViews;
import java.io.File;
import java.io.FileInputStream;
import java.nio.charset.StandardCharsets;
import org.json.JSONArray;
import org.json.JSONObject;

/** Startscherm-widget: live partijen, je gevolgde darters en de volgende partijen. */
public class DartWidget extends AppWidgetProvider {
    static { System.loadLibrary("dartscheme"); }

    static native void nativeRefresh(String dataDir);

    private static final int[][] ROWS = {
            {R.id.row1, R.id.left1, R.id.names1, R.id.score1},
            {R.id.row2, R.id.left2, R.id.names2, R.id.score2},
            {R.id.row3, R.id.left3, R.id.names3, R.id.score3},
            {R.id.row4, R.id.left4, R.id.names4, R.id.score4},
    };

    @Override
    public void onUpdate(Context context, AppWidgetManager mgr, int[] ids) {
        final Context c = context.getApplicationContext();
        render(c);
        final PendingResult pr = goAsync();
        new Thread(() -> {
            try {
                nativeRefresh(c.getFilesDir().getAbsolutePath());
                render(c);
            } catch (Throwable t) {
                android.util.Log.w("dartscheme", "widget verversen mislukt", t);
            } finally {
                pr.finish();
            }
        }).start();
    }

    static void render(Context c) {
        AppWidgetManager mgr = AppWidgetManager.getInstance(c);
        int[] ids = mgr.getAppWidgetIds(new ComponentName(c, DartWidget.class));
        if (ids.length == 0) return;
        RemoteViews v = new RemoteViews(c.getPackageName(), R.layout.widget);
        Intent open = c.getPackageManager().getLaunchIntentForPackage(c.getPackageName());
        v.setOnClickPendingIntent(R.id.widget_root, PendingIntent.getActivity(c, 4, open,
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT));
        String title = "WK Darts";
        JSONArray rows = new JSONArray();
        try {
            File f = new File(c.getFilesDir(), "widget.json");
            if (f.exists()) {
                byte[] b = new byte[(int) f.length()];
                try (FileInputStream in = new FileInputStream(f)) { int n = 0; while (n < b.length) { int r = in.read(b, n, b.length - n); if (r < 0) break; n += r; } }
                JSONObject o = new JSONObject(new String(b, StandardCharsets.UTF_8));
                title = o.optString("title", title);
                rows = o.optJSONArray("rows");
                if (rows == null) rows = new JSONArray();
            }
        } catch (Exception ignored) { }
        v.setTextViewText(R.id.title, title);
        v.setViewVisibility(R.id.empty, rows.length() == 0 ? View.VISIBLE : View.GONE);
        for (int i = 0; i < ROWS.length; i++) {
            int[] r = ROWS[i];
            JSONObject o = rows.optJSONObject(i);
            if (o == null) { v.setViewVisibility(r[0], View.GONE); continue; }
            v.setViewVisibility(r[0], View.VISIBLE);
            boolean live = o.optBoolean("live");
            v.setTextViewText(r[1], o.optString("left"));
            v.setTextColor(r[1], live ? 0xFFFF453A : 0xFF98989F);
            String star = o.optBoolean("fav") ? "★ " : "";
            v.setTextViewText(r[2], star + o.optString("p1") + " – " + o.optString("p2"));
            v.setTextViewText(r[3], o.optString("score"));
        }
        mgr.updateAppWidget(ids, v);
    }
}
