package org.lilyco.shell;

import android.app.Activity;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.view.KeyEvent;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;

/**
 * Universal zero-dependency Android WebView host for Rust cdylib + Lilyco local serve.
 * Compiled once into shell.dex (~4 KB) and embedded in lapk-packer so app developers
 * never need JDK, Gradle, or Android Studio.
 */
public final class WebViewActivity extends Activity {
    private static final int FILE_CHOOSER_REQ = 4201;
    private static volatile String serverUrl;

    private WebView webView;
    private ValueCallback<Uri[]> fileCallback;

    static {
        System.loadLibrary("app");
    }

    private static native String nativeStart(String filesDir, String cacheDir);

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);

        if (serverUrl == null) {
            synchronized (WebViewActivity.class) {
                if (serverUrl == null) {
                    serverUrl = nativeStart(
                        getFilesDir().getAbsolutePath(),
                        getCacheDir().getAbsolutePath()
                    );
                }
            }
        }

        webView = new WebView(this);
        WebSettings settings = webView.getSettings();
        settings.setJavaScriptEnabled(true);
        settings.setDomStorageEnabled(true);
        settings.setDatabaseEnabled(true);
        settings.setAllowFileAccess(false);
        settings.setSupportZoom(false);
        settings.setBuiltInZoomControls(false);
        settings.setDisplayZoomControls(false);
        settings.setUseWideViewPort(true);
        settings.setLoadWithOverviewMode(true);

        webView.setWebViewClient(new WebViewClient() {
            @Override
            public void onReceivedError(WebView view, WebResourceRequest request, WebResourceError error) {
                if (request != null && request.isForMainFrame()) {
                    String retry = serverUrl != null ? serverUrl : "about:blank";
                    String html = "<!doctype html><html lang='zh-CN'><meta charset='utf-8'>"
                        + "<meta name='viewport' content='width=device-width,initial-scale=1'>"
                        + "<body style='font-family:sans-serif;background:#121011;color:#f4ede2;padding:32px;text-align:center'>"
                        + "<h2>本机 Rust 服务连接失败</h2>"
                        + "<p style='color:#a99b8e'>请点击下方按钮重试加载本地界面。</p>"
                        + "<button onclick=\"location.href='" + retry + "'\" "
                        + "style='min-height:44px;padding:10px 24px;border-radius:10px;border:0;background:#e3b384;color:#231810;font-size:16px;font-weight:700'>重新加载</button>"
                        + "</body></html>";
                    view.loadDataWithBaseURL(retry, html, "text/html", "utf-8", null);
                }
            }
        });

        webView.setWebChromeClient(new WebChromeClient() {
            @Override
            public boolean onShowFileChooser(
                WebView view,
                ValueCallback<Uri[]> callback,
                FileChooserParams params
            ) {
                if (fileCallback != null) {
                    fileCallback.onReceiveValue(null);
                }
                fileCallback = callback;
                try {
                    startActivityForResult(params.createIntent(), FILE_CHOOSER_REQ);
                    return true;
                } catch (Exception e) {
                    fileCallback = null;
                    return false;
                }
            }
        });

        setContentView(webView);
        if (serverUrl != null && !serverUrl.isEmpty()) {
            webView.loadUrl(serverUrl);
        }
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        if (requestCode == FILE_CHOOSER_REQ && fileCallback != null) {
            Uri[] result = WebChromeClient.FileChooserParams.parseResult(resultCode, data);
            fileCallback.onReceiveValue(result);
            fileCallback = null;
            return;
        }
        super.onActivityResult(requestCode, resultCode, data);
    }

    @Override
    public boolean onKeyDown(int keyCode, KeyEvent event) {
        if (keyCode == KeyEvent.KEYCODE_BACK && webView != null && webView.canGoBack()) {
            webView.goBack();
            return true;
        }
        return super.onKeyDown(keyCode, event);
    }
}
