package nl.tim.dartscheme;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

/** Wordt gewekt door AlarmManager; Rust haalt de stand op en bepaalt welke meldingen nodig zijn. */
public class AlarmReceiver extends BroadcastReceiver {
    static { System.loadLibrary("dartscheme"); }

    static native String[] nativeCheck(String dataDir);

    @Override
    public void onReceive(Context context, Intent intent) {
        final Context c = context.getApplicationContext();
        final PendingResult pr = goAsync();
        new Thread(() -> {
            long delay = 900;
            try {
                String[] r = nativeCheck(c.getFilesDir().getAbsolutePath());
                if (r != null && r.length > 0) {
                    delay = Long.parseLong(r[0]);
                    for (int i = 1; i + 3 < r.length; i += 4) {
                        Notifier.show(c, Integer.parseInt(r[i]), r[i + 1], r[i + 2], !"0".equals(r[i + 3]), "2".equals(r[i + 3]));
                    }
                }
            } catch (Throwable t) {
                android.util.Log.w("dartscheme", "check mislukt", t);
            } finally {
                Notifier.updateWidget(c);
                if (delay > 0) Notifier.scheduleCheck(c, delay * 1000L);
                pr.finish();
            }
        }).start();
    }
}
