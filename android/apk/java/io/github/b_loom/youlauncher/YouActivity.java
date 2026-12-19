package io.github.b_loom.youlauncher;

import android.app.NativeActivity;
import android.content.Context;
import android.net.wifi.WifiManager;
import android.os.Build;
import android.os.Bundle;
import android.view.View;
import android.view.Window;
import android.view.WindowManager;

/**
 * Android's NativeActivity, full screen: the launcher and the game draw under the camera's cutout
 * and without the navigation bar, which a swipe from the edge brings back for a moment
 * (immersive sticky). Everything else stays in libyoulauncher.so (android_main).
 * It also holds Wi-Fi's multicast lock while the app is open: without it the phone drops the
 * multicast packets LAN worlds announce themselves with, and no PC or Switch world shows up.
 */
public class YouActivity extends NativeActivity {
    private WifiManager.MulticastLock multicast;

    @Override
    protected void onCreate(Bundle state) {
        Window window = getWindow();
        if (Build.VERSION.SDK_INT >= 28) {
            WindowManager.LayoutParams params = window.getAttributes();
            params.layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
            window.setAttributes(params);
        }
        super.onCreate(state);
        fullScreen();
        try {
            WifiManager wifi = (WifiManager) getApplicationContext().getSystemService(Context.WIFI_SERVICE);
            if (wifi != null) {
                multicast = wifi.createMulticastLock("youlauncher-lan");
                multicast.setReferenceCounted(false);
                multicast.acquire();
            }
        } catch (RuntimeException e) {
            multicast = null;
        }
    }

    @Override
    protected void onDestroy() {
        if (multicast != null && multicast.isHeld()) {
            multicast.release();
        }
        super.onDestroy();
    }

    @Override
    public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        if (focused) {
            fullScreen();
        }
    }

    @SuppressWarnings("deprecation")
    private void fullScreen() {
        getWindow().getDecorView().setSystemUiVisibility(
            View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                | View.SYSTEM_UI_FLAG_FULLSCREEN
                | View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN);
    }
}
