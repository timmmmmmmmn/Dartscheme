package nl.tim.dartscheme;

import android.Manifest;
import android.app.Activity;
import android.app.AlarmManager;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.content.pm.PackageInstaller;
import android.os.Build;
import android.provider.Settings;
import java.io.File;
import java.io.FileInputStream;
import java.io.InputStream;
import java.io.OutputStream;

/** Dunne Android-brug: meldingen, alarmen en links. Alle logica zit in Rust. */
public final class Notifier {
    static final String CH_REMIND = "wk_herinnering";
    static final String CH_LIVE = "wk_live";
    static final String CH_NOW = "wk_nowbar";
    static final String ACTION_CHECK = "nl.tim.dartscheme.CHECK";

    private Notifier() {}

    static void ensureChannels(Context c) {
        NotificationManager nm = c.getSystemService(NotificationManager.class);
        if (nm.getNotificationChannel(CH_REMIND) == null) {
            NotificationChannel r = new NotificationChannel(CH_REMIND, "Herinneringen", NotificationManager.IMPORTANCE_HIGH);
            r.setDescription("Voordat een gevolgde partij begint");
            nm.createNotificationChannel(r);
        }
        if (nm.getNotificationChannel(CH_LIVE) == null) {
            NotificationChannel l = new NotificationChannel(CH_LIVE, "Live en uitslagen", NotificationManager.IMPORTANCE_DEFAULT);
            l.setDescription("Begin, setstanden en uitslagen");
            nm.createNotificationChannel(l);
        }
        if (nm.getNotificationChannel(CH_NOW) == null) {
            NotificationChannel n = new NotificationChannel(CH_NOW, "Live stand (Now Bar)", NotificationManager.IMPORTANCE_DEFAULT);
            n.setDescription("Doorlopende stand van de partij die nu bezig is");
            n.setSound(null, null);
            n.enableVibration(false);
            n.setShowBadge(false);
            nm.createNotificationChannel(n);
        }
    }

    /**
     * Doorlopende live stand als Android 16 Live Update. One UI 8 toont die in de Now Bar en als chip
     * in de statusbalk. De extras werken ook met compileSdk 35; oudere Android negeert ze.
     */
    public static void showLive(Context c, int id, String title, String body, String shortText) {
        ensureChannels(c);
        Intent open = c.getPackageManager().getLaunchIntentForPackage(c.getPackageName());
        PendingIntent pi = PendingIntent.getActivity(c, 0, open,
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        PendingIntent vp = PendingIntent.getActivity(c, 2, viaplayIntent(c),
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        android.os.Bundle ex = new android.os.Bundle();
        ex.putBoolean("android.requestPromotedOngoing", true);
        if (!shortText.isEmpty()) ex.putString("android.shortCriticalText", shortText);
        Notification n = new Notification.Builder(c, CH_NOW)
                .setSmallIcon(R.drawable.ic_stat_empty)
                .setColor(0xFF2C2C2E)
                .setContentTitle(title)
                .setContentText(body)
                .setStyle(new Notification.BigTextStyle().bigText(body))
                .setContentIntent(pi)
                .addAction(new Notification.Action.Builder(null, "Kijk op Viaplay", vp).build())
                .setOngoing(true)
                .setOnlyAlertOnce(true)
                .setShowWhen(false)
                .setCategory(Notification.CATEGORY_EVENT)
                .setVisibility(Notification.VISIBILITY_PUBLIC)
                .addExtras(ex)
                .build();
        try {
            c.getSystemService(NotificationManager.class).notify(id, n);
        } catch (SecurityException ignored) { }
    }

    public static void cancel(Context c, int id) {
        c.getSystemService(NotificationManager.class).cancel(id);
    }

    static final String VIAPLAY = "com.viaplay.android";
    static final String VIAPLAY_WEB = "https://viaplay.nl/";

    static Intent viaplayIntent(Context c) {
        Intent i = c.getPackageManager().getLaunchIntentForPackage(VIAPLAY);
        if (i == null) i = new Intent(Intent.ACTION_VIEW, Uri.parse(VIAPLAY_WEB));
        return i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
    }

    public static void openViaplay(Activity a) {
        a.runOnUiThread(() -> {
            try { a.startActivity(viaplayIntent(a)); } catch (Exception ignored) { }
        });
    }

    public static void show(Context c, int id, String title, String body, boolean live, boolean watch) {
        ensureChannels(c);
        Intent open = c.getPackageManager().getLaunchIntentForPackage(c.getPackageName());
        PendingIntent pi = PendingIntent.getActivity(c, 0, open,
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        Notification.Builder b = new Notification.Builder(c, live ? CH_LIVE : CH_REMIND);
        if (watch) {
            PendingIntent vp = PendingIntent.getActivity(c, 2, viaplayIntent(c),
                    PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
            b.addAction(new Notification.Action.Builder(null, "Kijk op Viaplay", vp).build());
        }
        Notification n = b
                .setSmallIcon(R.drawable.ic_stat_dart)
                .setColor(0xFF34E39A)
                .setContentTitle(title)
                .setContentText(body)
                .setStyle(new Notification.BigTextStyle().bigText(body))
                .setContentIntent(pi)
                .setAutoCancel(true)
                .setCategory(live ? Notification.CATEGORY_EVENT : Notification.CATEGORY_REMINDER)
                .build();
        c.getSystemService(NotificationManager.class).notify(id, n);
    }

    private static PendingIntent checkIntent(Context c) {
        Intent i = new Intent(c, AlarmReceiver.class).setAction(ACTION_CHECK);
        return PendingIntent.getBroadcast(c, 1, i, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    public static void scheduleCheck(Context c, long delayMs) {
        Context app = c.getApplicationContext();
        AlarmManager am = app.getSystemService(AlarmManager.class);
        long at = System.currentTimeMillis() + Math.max(1000L, delayMs);
        PendingIntent pi = checkIntent(app);
        try {
            if (Build.VERSION.SDK_INT < 31 || am.canScheduleExactAlarms()) {
                am.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pi);
                return;
            }
        } catch (SecurityException ignored) { }
        am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pi);
    }

    public static void cancelCheck(Context c) {
        Context app = c.getApplicationContext();
        app.getSystemService(AlarmManager.class).cancel(checkIntent(app));
    }

    public static void updateWidget(Context c) {
        try { DartWidget.renderAll(c.getApplicationContext()); } catch (Throwable ignored) { }
    }

    public static long versionCode(Context c) {
        try {
            return c.getPackageManager().getPackageInfo(c.getPackageName(), 0).getLongVersionCode();
        } catch (Exception e) {
            return 0;
        }
    }

    /** Installeert een gedownloade APK via PackageInstaller (zelfde sleutel vereist). */
    public static void installApk(Activity a, String path) {
        if (!a.getPackageManager().canRequestPackageInstalls()) {
            a.runOnUiThread(() -> {
                try {
                    a.startActivity(new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                            Uri.parse("package:" + a.getPackageName())));
                } catch (Exception ignored) { }
            });
            return;
        }
        try {
            PackageInstaller pi = a.getPackageManager().getPackageInstaller();
            PackageInstaller.SessionParams params =
                    new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL);
            int id = pi.createSession(params);
            PackageInstaller.Session s = pi.openSession(id);
            File f = new File(path);
            try (InputStream in = new FileInputStream(f); OutputStream out = s.openWrite("dartscheme.apk", 0, f.length())) {
                byte[] buf = new byte[65536];
                int n;
                while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
                s.fsync(out);
            }
            int flags = PendingIntent.FLAG_UPDATE_CURRENT | (Build.VERSION.SDK_INT >= 31 ? PendingIntent.FLAG_MUTABLE : 0);
            PendingIntent sender = PendingIntent.getBroadcast(a, 3, new Intent(a, InstallReceiver.class), flags);
            s.commit(sender.getIntentSender());
            s.close();
        } catch (Exception e) {
            android.util.Log.w("dartscheme", "installeren mislukt", e);
        }
    }

    public static void requestPermission(Activity a) {
        if (Build.VERSION.SDK_INT >= 33
                && a.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
            a.runOnUiThread(() -> a.requestPermissions(new String[]{Manifest.permission.POST_NOTIFICATIONS}, 7));
        }
    }

    public static void openUrl(Activity a, String url) {
        a.runOnUiThread(() -> {
            try {
                a.startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
            } catch (Exception ignored) { }
        });
    }
}
