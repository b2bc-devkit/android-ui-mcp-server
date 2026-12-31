package com.example.mcptestapp;

import android.app.Activity;
import android.app.AlertDialog;
import android.os.Bundle;
import android.view.View;
import android.view.ViewGroup;
import android.webkit.WebChromeClient;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Button;
import android.widget.CheckBox;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

public class MainActivity extends Activity {
    private FrameLayout root;
    private ScrollView nativeScroll;
    private LinearLayout nativeLayout;
    private WebView webView;
    private TextView statusText;
    private boolean webViewLoaded = false;

    private TextView text(String value, float size) {
        TextView view = new TextView(this);
        view.setText(value);
        view.setTextSize(size);
        view.setPadding(24, 18, 24, 18);
        return view;
    }

    private Button button(int id, String label, View.OnClickListener listener) {
        Button view = new Button(this);
        view.setId(id);
        view.setText(label);
        view.setContentDescription(label);
        view.setOnClickListener(listener);
        return view;
    }

    private void setStatus(String value) {
        statusText.setText("Status: " + value);
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        WebView.setWebContentsDebuggingEnabled(true);

        root = new FrameLayout(this);
        nativeScroll = new ScrollView(this);
        nativeLayout = new LinearLayout(this);
        nativeLayout.setOrientation(LinearLayout.VERTICAL);
        nativeLayout.setPadding(32, 32, 32, 32);

        TextView title = text("MCP Native Test Screen", 24);
        title.setContentDescription("MCP Native Test Screen");
        nativeLayout.addView(title);

        statusText = text("Status: Ready", 20);
        statusText.setId(R.id.status_text);
        statusText.setContentDescription("statusText");
        nativeLayout.addView(statusText);

        EditText input = new EditText(this);
        input.setId(R.id.input_field);
        input.setHint("Type here");
        input.setContentDescription("inputField");
        input.setSingleLine(true);
        nativeLayout.addView(input);

        nativeLayout.addView(button(R.id.primary_button, "Primary Button", v -> setStatus("Primary clicked")));
        nativeLayout.addView(button(R.id.secondary_button, "Secondary Button", v -> setStatus("Secondary clicked")));

        CheckBox checkBox = new CheckBox(this);
        checkBox.setId(R.id.test_checkbox);
        checkBox.setText("Test Checkbox");
        checkBox.setContentDescription("Test Checkbox");
        checkBox.setOnClickListener(v -> setStatus(checkBox.isChecked() ? "Checkbox on" : "Checkbox off"));
        nativeLayout.addView(checkBox);

        nativeLayout.addView(button(R.id.dialog_button, "Show Dialog", v -> showTestDialog()));
        nativeLayout.addView(button(R.id.webview_button, "Open WebView", v -> showWebView()));

        for (int index = 1; index <= 40; index++) {
            TextView item = text("List item " + index, 18);
            item.setContentDescription("List item " + index);
            nativeLayout.addView(item);
        }
        TextView target = text("Scroll Target Item", 22);
        target.setContentDescription("Scroll Target Item");
        nativeLayout.addView(target);

        nativeScroll.addView(nativeLayout);
        root.addView(nativeScroll, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT));

        webView = new WebView(this);
        WebSettings settings = webView.getSettings();
        settings.setJavaScriptEnabled(true);
        settings.setDomStorageEnabled(true);
        settings.setAllowFileAccess(true);
        settings.setAllowContentAccess(true);
        webView.setWebViewClient(new WebViewClient());
        webView.setWebChromeClient(new WebChromeClient());

        setContentView(root);
    }

    private void showTestDialog() {
        new AlertDialog.Builder(this)
                .setTitle("Test Dialog")
                .setMessage("Dialog message")
                .setPositiveButton("OK", (dialog, which) -> setStatus("Dialog OK"))
                .setNegativeButton("Cancel", (dialog, which) -> setStatus("Dialog Cancel"))
                .show();
    }

    private void showWebView() {
        if (!webViewLoaded) {
            webView.loadUrl("file:///android_asset/index.html");
            webViewLoaded = true;
        }
        root.removeAllViews();
        root.addView(webView, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT));
    }

    private void showNative() {
        root.removeAllViews();
        root.addView(nativeScroll, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT));
    }

    @Override
    public void onBackPressed() {
        if (webView.getParent() != null) {
            showNative();
        } else {
            super.onBackPressed();
        }
    }
}
