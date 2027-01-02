package io.github.naram0n.celadon;

import android.app.NativeActivity;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.graphics.Insets;
import android.media.MediaScannerConnection;
import android.net.Uri;
import android.os.Bundle;
import android.text.InputType;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;
import android.widget.Toast;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.net.URL;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.LinkedBlockingQueue;
import javax.net.ssl.HttpsURLConnection;

/** The window the Rust code draws in, and what it needs from Android. src/android.rs calls the methods here by name. */
public class MainActivity extends NativeActivity {
    static {
        System.loadLibrary("celadon"); // NativeActivity loads it too, but doesn't connect `type`
    }

    /** Take `delete` characters away before the cursor, then type `text`. */
    static native void type(int delete, String text);

    /** How much of each edge the system's bars, a notch or the keyboard cover, in pixels. */
    static native void insets(int left, int top, int right, int bottom);

    private static final int PICK = 1;
    private final LinkedBlockingQueue<String[]> picked = new LinkedBlockingQueue<>();
    private Keys keys;
    private InputMethodManager input;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        input = getSystemService(InputMethodManager.class);
        // (NativeActivity has set its own, which opens the keyboard with the app.)
        getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_STATE_HIDDEN | WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE);
        keys = new Keys(this);
        addContentView(keys, new ViewGroup.LayoutParams(1, 1));
        keys.requestFocus();
        // (NativeActivity has a content rectangle for this, but the navigation bar isn't always left out of it.)
        getWindow().getDecorView().setOnApplyWindowInsetsListener((view, all) -> {
            Insets i = all.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
            insets(i.left, i.top, i.right, i.bottom);
            return view.onApplyWindowInsets(all);
        });
    }

    void keyboard(boolean show, boolean secret) {
        runOnUiThread(() -> {
            if (!show) {
                input.hideSoftInputFromWindow(keys.getWindowToken(), 0);
                return;
            }
            if (keys.secret != secret) {
                keys.secret = secret;
                input.restartInput(keys);
            }
            keys.requestFocus();
            input.showSoftInput(keys, 0);
        });
    }

    /** The cursor may be elsewhere now, so the keyboard must not go on changing the word it was at. */
    void endWord() {
        runOnUiThread(() -> {
            if (!keys.word.isEmpty()) {
                keys.word = "";
                input.restartInput(keys);
            }
        });
    }

    void copy(String text) {
        getSystemService(ClipboardManager.class).setPrimaryClip(ClipData.newPlainText("Celadon", text));
    }

    String paste() {
        ClipData clip = getSystemService(ClipboardManager.class).getPrimaryClip();
        return clip == null || clip.getItemCount() == 0 ? "" : clip.getItemAt(0).coerceToText(this).toString();
    }

    void leave() {
        runOnUiThread(() -> moveTaskToBack(true));
    }

    /** Show a file in the app Android has for it. */
    void open(String path) {
        MediaScannerConnection.scanFile(this, new String[] {path}, null, (p, uri) -> runOnUiThread(() -> {
            try {
                if (uri != null) {
                    startActivity(new Intent(Intent.ACTION_VIEW, uri).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION));
                    return;
                }
            } catch (ActivityNotFoundException e) {
                // said below
            }
            Toast.makeText(this, "No app can open that file", Toast.LENGTH_LONG).show();
        }));
    }

    /** What is at an https address. The limits are those src/pictures.rs gives curl elsewhere. */
    byte[] web(String url, String key) throws IOException {
        HttpsURLConnection c = (HttpsURLConnection) new URL(url).openConnection(); // (follows redirects to https only)
        try {
            c.setConnectTimeout(30000);
            c.setReadTimeout(30000);
            if (!key.isEmpty()) {
                c.setRequestProperty("Authorization", "Bearer " + key);
            }
            if (c.getResponseCode() != 200) {
                throw new IOException("status " + c.getResponseCode());
            }
            try (InputStream in = c.getInputStream()) {
                ByteArrayOutputStream all = new ByteArrayOutputStream();
                byte[] part = new byte[65536];
                for (int n; (n = in.read(part)) >= 0; ) {
                    all.write(part, 0, n);
                    if (all.size() > 20000000) {
                        throw new IOException("too large");
                    }
                }
                return all.toByteArray();
            }
        } finally {
            c.disconnect();
        }
    }

    /** Let the person pick pictures, and wait for that. Returns copies of them. */
    String[] pick() throws InterruptedException {
        picked.clear();
        runOnUiThread(() -> {
            try {
                startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("image/*").putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true), PICK);
            } catch (ActivityNotFoundException e) {
                picked.add(new String[0]);
            }
        });
        return picked.take();
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (request != PICK) {
            return;
        }
        List<Uri> from = new ArrayList<>();
        if (result == RESULT_OK && data != null) {
            ClipData many = data.getClipData();
            for (int i = 0; many != null && i < many.getItemCount(); i++) {
                from.add(many.getItemAt(i).getUri());
            }
            if (many == null && data.getData() != null) {
                from.add(data.getData());
            }
        }
        new Thread(() -> {
            List<String> files = new ArrayList<>();
            for (int i = 0; i < from.size(); i++) {
                // What can't be read is missing there, and the app says so.
                File to = new File(getCacheDir(), "picture " + (i + 1));
                to.delete();
                files.add(to.getPath());
                try (InputStream in = getContentResolver().openInputStream(from.get(i))) {
                    Files.copy(in, to.toPath(), StandardCopyOption.REPLACE_EXISTING);
                } catch (IOException | RuntimeException e) {
                    to.delete();
                }
            }
            picked.add(files.toArray(new String[0]));
        }).start();
    }

    /** An invisible text field: a NativeActivity alone only gets key presses, so no accents, suggestions or swiping. */
    private static class Keys extends View {
        /** The word the keyboard is still changing, as it was typed so far. */
        String word = "";
        boolean secret;

        Keys(Context c) {
            super(c);
            setFocusable(true);
            setFocusableInTouchMode(true);
        }

        @Override
        public boolean onCheckIsTextEditor() {
            return true;
        }

        @Override
        public InputConnection onCreateInputConnection(EditorInfo info) {
            word = "";
            info.inputType = InputType.TYPE_CLASS_TEXT | (secret ? InputType.TYPE_TEXT_VARIATION_PASSWORD : InputType.TYPE_TEXT_FLAG_MULTI_LINE | InputType.TYPE_TEXT_FLAG_AUTO_CORRECT);
            info.imeOptions = EditorInfo.IME_FLAG_NO_FULLSCREEN | EditorInfo.IME_FLAG_NO_EXTRACT_UI | EditorInfo.IME_FLAG_NO_ENTER_ACTION;
            return new BaseInputConnection(this, false) {
                /** Turn the unfinished word into `to`, changing only the end that differs. */
                private void change(String to) {
                    int same = 0;
                    while (same < word.length() && same < to.length() && word.charAt(same) == to.charAt(same)) {
                        same++;
                    }
                    if (same > 0 && Character.isHighSurrogate(word.charAt(same - 1))) {
                        same--;
                    }
                    int delete = word.codePointCount(same, word.length());
                    if (delete > 0 || same < to.length()) {
                        type(delete, to.substring(same));
                    }
                }

                @Override
                public boolean setComposingText(CharSequence text, int cursor) {
                    change(text.toString());
                    word = text.toString();
                    return true;
                }

                @Override
                public boolean commitText(CharSequence text, int cursor) {
                    change(text.toString());
                    word = "";
                    return true;
                }

                @Override
                public boolean finishComposingText() {
                    word = "";
                    return true;
                }

                @Override
                public boolean deleteSurroundingText(int before, int after) {
                    if (before > 0) {
                        type(before, "");
                    }
                    return true;
                }

                @Override
                public boolean deleteSurroundingTextInCodePoints(int before, int after) {
                    return deleteSurroundingText(before, after);
                }

                @Override
                public boolean performEditorAction(int action) {
                    type(0, "\n");
                    return true;
                }

                @Override
                public boolean sendKeyEvent(KeyEvent e) {
                    int code = e.getKeyCode();
                    if (code != KeyEvent.KEYCODE_DEL && code != KeyEvent.KEYCODE_ENTER) {
                        return super.sendKeyEvent(e);
                    }
                    // The same way as the text, so they stay in order.
                    if (e.getAction() == KeyEvent.ACTION_DOWN) {
                        word = "";
                        type(code == KeyEvent.KEYCODE_DEL ? 1 : 0, code == KeyEvent.KEYCODE_DEL ? "" : "\n");
                    }
                    return true;
                }
            };
        }
    }
}
