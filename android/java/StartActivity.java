package io.github.naram0n.celadon;

import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.net.Uri;
import android.os.Environment;
import android.provider.Settings;
import android.view.Gravity;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.TextView;

/** Asks for access to the files, without which there is no vault, and then starts the app. */
public class StartActivity extends Activity {
    @Override
    protected void onResume() {
        super.onResume();
        if (Environment.isExternalStorageManager()) {
            startActivity(new Intent(this, MainActivity.class));
            finish();
            return;
        }
        int pad = (int) (24 * getResources().getDisplayMetrics().density);
        TextView text = new TextView(this);
        text.setTextSize(17);
        text.setPadding(0, 0, 0, pad);
        text.setText("Celadon keeps your notes as plain files in Documents/Celadon, or in any folder you choose, so other apps can sync them. For that it needs access to the files on this device.");
        Button button = new Button(this);
        button.setText("Allow access");
        button.setOnClickListener(v -> {
            try {
                startActivity(new Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, Uri.parse("package:" + getPackageName())));
            } catch (ActivityNotFoundException e) {
                startActivity(new Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION));
            }
        });
        LinearLayout all = new LinearLayout(this);
        all.setOrientation(LinearLayout.VERTICAL);
        all.setGravity(Gravity.CENTER);
        all.setPadding(pad, pad, pad, pad);
        all.addView(text);
        all.addView(button);
        setContentView(all);
    }
}
