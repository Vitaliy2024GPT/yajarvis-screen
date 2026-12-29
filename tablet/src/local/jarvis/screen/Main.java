package local.jarvis.screen;

import android.app.Activity;
import android.content.SharedPreferences;
import android.graphics.Color;
import android.graphics.drawable.GradientDrawable;
import android.net.Uri;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.Message;
import android.text.InputType;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import android.view.inputmethod.InputMethodManager;
import android.webkit.RenderProcessGoneDetail;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Button;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;
import java.util.ArrayDeque;

/**
 * Страница «Экрана Джарвиса» во весь экран, без браузера. Новая вкладка (дашборд, ссылка) ложится поверх тоже во весь экран,
 * а закрывает её сама страница, кнопка «Назад» внизу или жест «назад». Адрес колонки вписывают при первом запуске.
 */
public class Main extends Activity {
    private static final int DARK = Color.rgb(11, 13, 18);
    private final Handler clock = new Handler(Looper.getMainLooper());
    private final ArrayDeque<WebView> over = new ArrayDeque<>();
    private SharedPreferences memory;
    private FrameLayout root;
    private WebView page;
    private View back, form;
    private TextView note;
    private boolean broken;

    @Override protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        memory = getSharedPreferences("screen", MODE_PRIVATE);
        WebView.setWebContentsDebuggingEnabled(true); // как у Chrome: видно только через отладку по adb
        getWindow().setDecorFitsSystemWindows(false);
        root = new FrameLayout(this);
        root.setBackgroundColor(DARK);
        // Клавиатура не должна закрывать поле, в которое печатают.
        root.setOnApplyWindowInsetsListener((v, in) -> { v.setPadding(0, 0, 0, in.getInsets(WindowInsets.Type.ime()).bottom); return WindowInsets.CONSUMED; });
        setContentView(root);
        page = web();
        root.addView(page, full());
        back = backButton();
        FrameLayout.LayoutParams at = new FrameLayout.LayoutParams(-2, -2, Gravity.BOTTOM | Gravity.CENTER_HORIZONTAL);
        at.bottomMargin = dp(18);
        root.addView(back, at);
        String url = memory.getString("url", "");
        if (url.isEmpty()) ask("Впишите адрес для планшета. Его показывает плагин «Экран Джарвиса» в дашборде."); else load(url);
        clock.post(this::lamp);
    }

    private static FrameLayout.LayoutParams full() { return new FrameLayout.LayoutParams(-1, -1); }
    private int dp(int n) { return Math.round(n * getResources().getDisplayMetrics().density); }

    private WebView web() {
        WebView w = new WebView(this);
        w.setBackgroundColor(DARK);
        w.setOverScrollMode(View.OVER_SCROLL_NEVER);
        WebSettings s = w.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setMediaPlaybackRequiresUserGesture(false);
        s.setSupportMultipleWindows(true);
        s.setJavaScriptCanOpenWindowsAutomatically(true);
        s.setUseWideViewPort(true);
        s.setLoadWithOverviewMode(true);
        s.setTextZoom(100);
        s.setAllowFileAccess(false);
        s.setAllowContentAccess(false);
        w.setWebViewClient(new Client());
        w.setWebChromeClient(new Windows());
        return w;
    }

    private class Client extends WebViewClient {
        @Override public boolean shouldOverrideUrlLoading(WebView w, WebResourceRequest r) { return !web(r.getUrl()); } // другие программы не открываем
        @Override public void onReceivedError(WebView w, WebResourceRequest r, WebResourceError e) {
            if (w != page || !r.isForMainFrame()) return;
            broken = true;
            w.setVisibility(View.INVISIBLE);
            ask("Колонка не отвечает. Пробую снова сама.");
            clock.postDelayed(() -> { if (broken) load(memory.getString("url", "about:blank")); }, 5000);
        }
        // Колонка отвечает, но такой страницы нет: в адресе ошибка или плагин выдал новый.
        @Override public void onReceivedHttpError(WebView w, WebResourceRequest r, WebResourceResponse e) {
            if (w != page || !r.isForMainFrame()) return;
            broken = true;
            w.setVisibility(View.INVISIBLE);
            ask("По этому адресу страницы нет. Проверьте адрес.");
        }
        @Override public void onPageFinished(WebView w, String url) {
            if (w != page || broken || url.equals("about:blank")) return;
            if (form != null) { root.removeView(form); form = null; }
            // Кнопка «на весь экран» здесь лишняя: экран и так весь.
            w.evaluateJavascript("document.head.append(Object.assign(document.createElement('style'),{textContent:'#full{display:none!important}'}))", null);
            cover();
        }
        @Override public boolean onRenderProcessGone(WebView w, RenderProcessGoneDetail d) { recreate(); return true; }
    }
    /** Сбой снимает только новая попытка: страница с ошибкой тоже «начинается» и «заканчивается», как обычная. */
    private void load(String url) { broken = false; page.loadUrl(url); }
    private static boolean web(Uri u) { return u != null && ("http".equals(u.getScheme()) || "https".equals(u.getScheme())); }

    private class Windows extends WebChromeClient {
        private View video;
        private CustomViewCallback done;
        @Override public boolean onCreateWindow(WebView from, boolean dialog, boolean touched, Message result) {
            WebView w = web();
            over.push(w);
            root.addView(w, root.indexOfChild(back), full());
            ((WebView.WebViewTransport) result.obj).setWebView(w);
            result.sendToTarget();
            cover();
            return true;
        }
        @Override public void onCloseWindow(WebView w) { close(w); }
        // Видео из YouTube и подобное просит весь экран само.
        @Override public void onShowCustomView(View v, CustomViewCallback c) {
            if (video != null) { c.onCustomViewHidden(); return; }
            video = v; done = c;
            root.addView(v, full());
        }
        @Override public void onHideCustomView() {
            if (video == null) return;
            root.removeView(video);
            video = null;
            done.onCustomViewHidden();
        }
    }

    /** Видна только верхняя страница. Нижняя при этом знает, что её закрыли, как вкладка в браузере. */
    private void cover() {
        for (WebView w : over) w.setVisibility(w == over.peek() ? View.VISIBLE : View.INVISIBLE);
        page.setVisibility(over.isEmpty() && !broken ? View.VISIBLE : View.INVISIBLE);
        back.setVisibility(over.isEmpty() ? View.GONE : View.VISIBLE);
        back.animate().cancel();
        back.setAlpha(.95f);
        back.animate().alpha(.45f).setStartDelay(4000).setDuration(600);
        (over.isEmpty() ? page : over.peek()).requestFocus();
    }
    private void close(WebView w) {
        if (!over.remove(w)) return;
        root.removeView(w);
        w.destroy();
        cover();
        // Для WebView закрытая страница остаётся «видимой», поэтому о возврате говорим ей сами: так же, как это сделал бы браузер.
        if (over.isEmpty()) clock.postDelayed(() -> page.evaluateJavascript("document.dispatchEvent(new Event('visibilitychange'))", null), 300);
    }

    private View backButton() {
        TextView b = new TextView(this);
        b.setText("‹  Назад");
        b.setTextSize(17);
        b.setTextColor(Color.WHITE);
        b.setPadding(dp(26), dp(13), dp(30), dp(14));
        GradientDrawable g = new GradientDrawable();
        g.setColor(Color.argb(225, 44, 48, 58));
        g.setCornerRadius(dp(30));
        b.setBackground(g);
        b.setVisibility(View.GONE);
        b.setOnClickListener(v -> { while (!over.isEmpty()) close(over.peek()); });
        return b;
    }
    @SuppressWarnings("deprecation")
    @Override public void onBackPressed() {
        WebView top = over.peek();
        if (top == null) return; // с главной страницы уходить некуда
        if (top.canGoBack()) top.goBack(); else close(top);
    }

    private void ask(String why) {
        if (form != null) { note.setText(why); return; }
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setGravity(Gravity.CENTER);
        box.setPadding(dp(32), dp(32), dp(32), dp(32));
        note = new TextView(this);
        note.setText(why);
        note.setTextSize(20);
        note.setTextColor(Color.WHITE);
        note.setGravity(Gravity.CENTER);
        EditText field = new EditText(this);
        field.setHint("http://…:8099/…/");
        field.setText(memory.getString("url", ""));
        field.setSingleLine();
        field.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        field.setTextColor(Color.WHITE);
        field.setHintTextColor(Color.GRAY);
        Button go = new Button(this);
        go.setText("Открыть");
        go.setOnClickListener(v -> {
            String url = field.getText().toString().trim();
            if (!url.contains("://")) url = "http://" + url;
            Uri u = Uri.parse(url);
            if (!web(u) || u.getHost() == null || u.getHost().isEmpty()) { note.setText("Адрес не похож на настоящий. Проверьте его."); return; }
            memory.edit().putString("url", url).apply();
            note.setText("Открываю…");
            getSystemService(InputMethodManager.class).hideSoftInputFromWindow(v.getWindowToken(), 0);
            load(url);
        });
        LinearLayout.LayoutParams wide = new LinearLayout.LayoutParams(-1, -2);
        wide.topMargin = dp(24);
        box.addView(note, new LinearLayout.LayoutParams(-1, -2));
        box.addView(field, wide);
        box.addView(go, wide);
        form = box;
        root.addView(box, full());
    }

    /**
     * Свет: при музыке и разговоре страница крутит видео «lamp», в покое останавливает. Пока оно идёт, планшет не темнеет.
     */
    private void lamp() {
        page.evaluateJavascript("(v=>!!v&&!v.paused)(document.querySelector('#lamp'))", on -> {
            if ("true".equals(on)) getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
            else getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        });
        clock.postDelayed(this::lamp, 3000);
    }

    @Override public void onWindowFocusChanged(boolean has) {
        super.onWindowFocusChanged(has);
        if (!has) return;
        WindowInsetsController c = getWindow().getInsetsController();
        c.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
        c.hide(WindowInsets.Type.systemBars());
    }
    @Override protected void onDestroy() {
        clock.removeCallbacksAndMessages(null);
        for (WebView w : over) w.destroy();
        over.clear();
        root.removeAllViews();
        page.destroy();
        super.onDestroy();
    }
}
