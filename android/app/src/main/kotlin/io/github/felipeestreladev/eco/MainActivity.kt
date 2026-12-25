package io.github.felipeestreladev.eco

import android.annotation.SuppressLint
import android.app.Activity
import android.content.Context
import android.content.pm.ApplicationInfo
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.os.Build
import android.os.Bundle
import android.view.HapticFeedbackConstants
import android.view.KeyEvent
import android.view.View
import android.view.WindowInsets
import android.webkit.JavascriptInterface
import android.webkit.RenderProcessGoneDetail
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import android.window.OnBackInvokedCallback
import android.window.OnBackInvokedDispatcher
import org.json.JSONArray
import org.json.JSONObject
import java.net.Inet4Address
import java.net.Socket
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

/** Shows the bundled page and gives it what a page cannot do: LAN requests, haptics, keys and insets. */
class MainActivity : Activity() {
    private lateinit var root: FrameLayout
    private lateinit var web: WebView
    private val prefs by lazy { getSharedPreferences("eco", Context.MODE_PRIVATE) }
    private val debuggable by lazy { applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE != 0 }
    private val io = Executors.newCachedThreadPool()
    private var scan: ExecutorService? = null
    @Volatile private var insets = "0,0,0"
    @Volatile private var zoom = 100
    private var catchesBack = false
    private var backCallback: Any? = null

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        web = WebView(this).apply {
            setBackgroundColor(getColor(R.color.mist))
            overScrollMode = View.OVER_SCROLL_NEVER
            isVerticalScrollBarEnabled = false
            // Long presses belong to the volume buttons; ticks come from the root view.
            isHapticFeedbackEnabled = false
            setOnLongClickListener { true }
            settings.javaScriptEnabled = true
            settings.allowFileAccess = false
            settings.allowContentAccess = false
            settings.blockNetworkLoads = true
            settings.setSupportZoom(false)
            zoom = settings.textZoom
            webViewClient = object : WebViewClient() {
                override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest) = true
                override fun onRenderProcessGone(view: WebView, detail: RenderProcessGoneDetail): Boolean {
                    recreate()
                    return true
                }
            }
            addJavascriptInterface(Bridge(), "Eco")
        }
        root = FrameLayout(this).apply {
            addView(web)
            setOnApplyWindowInsetsListener { _, i -> readInsets(i) }
        }
        setContentView(root)
        // Deprecated, but the one call that means edge-to-edge with dark icons from API 26 to today.
        @Suppress("DEPRECATION")
        window.decorView.systemUiVisibility = View.SYSTEM_UI_FLAG_LAYOUT_STABLE or
            View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION or View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN or
            View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR or View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR
        web.loadUrl("file:///android_asset/index.html")
    }

    /** Hands top, bottom and keyboard insets to the CSS, and hides them from the WebView so they count once. */
    @Suppress("DEPRECATION")
    private fun readInsets(i: WindowInsets): WindowInsets {
        val top: Int
        val bottom: Int
        val keyboard: Int
        if (Build.VERSION.SDK_INT >= 30) {
            val bars = i.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout())
            top = bars.top
            bottom = bars.bottom
            keyboard = i.getInsets(WindowInsets.Type.ime()).bottom
            root.setPadding(bars.left, 0, bars.right, 0)
        } else {
            top = i.systemWindowInsetTop
            bottom = i.stableInsetBottom
            keyboard = if (i.systemWindowInsetBottom > bottom) i.systemWindowInsetBottom else 0
            root.setPadding(i.systemWindowInsetLeft, 0, i.systemWindowInsetRight, 0)
        }
        val density = resources.displayMetrics.density
        insets = "${top / density},${bottom / density},${keyboard / density}"
        js("inset($insets)")
        return if (Build.VERSION.SDK_INT >= 30) WindowInsets.CONSUMED else i.consumeSystemWindowInsets()
    }

    override fun onStart() {
        super.onStart()
        web.onResume()
        js("resume()")
    }

    override fun onStop() {
        stopScan()
        // The page stops its own timers: after pauseTimers() they were seen to never run again.
        js("sleep()")
        web.onPause()
        super.onStop()
    }

    override fun onDestroy() {
        io.shutdownNow()
        root.removeView(web)
        web.destroy()
        super.onDestroy()
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        // The key-up of a held button never arrives after this.
        if (!hasFocus) js("release()")
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        val direction = when (event.keyCode) {
            KeyEvent.KEYCODE_VOLUME_UP -> 1
            KeyEvent.KEYCODE_VOLUME_DOWN -> -1
            else -> return super.dispatchKeyEvent(event)
        }
        // The repeats only prove that the key is still down; the page keeps the pace, as for its own buttons.
        js(if (event.action == KeyEvent.ACTION_UP) "release()" else if (event.repeatCount == 0) "press($direction,true)" else "alive()")
        return true
    }

    @Deprecated("Only called below API 33")
    override fun onBackPressed() {
        @Suppress("DEPRECATION")
        if (catchesBack) js("back()") else super.onBackPressed()
    }

    private fun catchBack(on: Boolean) {
        if (catchesBack == on) return
        catchesBack = on
        if (Build.VERSION.SDK_INT < 33) return
        // Registered only while there is something to close, so the system keeps its own back animation.
        if (on) {
            backCallback = OnBackInvokedCallback { js("back()") }.also {
                onBackInvokedDispatcher.registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT, it)
            }
        } else {
            onBackInvokedDispatcher.unregisterOnBackInvokedCallback(backCallback as OnBackInvokedCallback)
        }
    }

    private fun js(code: String) {
        root.post { if (!isDestroyed) web.evaluateJavascript("window.ready&&$code", null) }
    }

    private fun stopScan() {
        scan?.shutdownNow()
        scan = null
    }

    private fun allowed(ip: String) = Lan.isPrivate(ip) || (debuggable && ip == "127.0.0.1")

    /** The real Wi-Fi (or cable), even when a VPN or mobile data is the default network. */
    @Suppress("DEPRECATION")
    private fun localNetwork(): Pair<Network, String>? {
        val manager = getSystemService(ConnectivityManager::class.java)
        val networks = manager.allNetworks.mapNotNull { n -> manager.getNetworkCapabilities(n)?.let { n to it } }
        for (transport in intArrayOf(NetworkCapabilities.TRANSPORT_WIFI, NetworkCapabilities.TRANSPORT_ETHERNET)) {
            for ((network, has) in networks) {
                if (!has.hasTransport(transport) || !has.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_VPN)) continue
                val ip = manager.getLinkProperties(network)?.linkAddresses
                    ?.firstOrNull { it.address is Inet4Address }?.address?.hostAddress
                if (ip != null && Lan.isPrivate(ip)) return network to ip
            }
        }
        return null
    }

    /** The status JSON, or null when [ip] is silent or is something else. */
    private fun call(network: Network?, ip: String, path: String, connectMs: Int, readMs: Int): String? = try {
        val socket = Socket()
        // Some VPNs forbid leaving them; the default route may still reach the LAN.
        if (ip != "127.0.0.1") try { network?.bindSocket(socket) } catch (_: Exception) {}
        val status = JSONObject(Lan.exchange(socket, ip, path, connectMs, readMs) ?: "")
        // Rebuilt from the parsed object, so an answer can never carry code into the page.
        if (status.has("playing") && status.has("volume") && status.has("on")) JSONObject()
            .put("playing", status.getBoolean("playing"))
            .put("source", status.optString("source"))
            .put("delay", status.optInt("delay"))
            .put("level", status.optInt("level"))
            .put("volume", status.getInt("volume").coerceIn(0, 100))
            .put("on", status.getBoolean("on"))
            .toString()
        else null
    } catch (_: Exception) {
        null
    }

    @Suppress("unused")
    private inner class Bridge {
        @JavascriptInterface
        fun insets() = insets

        /** The system font scale, in percent. */
        @JavascriptInterface
        fun zoom() = zoom

        /** {"list":[{"name","ip"}],"ip":selected or ""} */
        @JavascriptInterface
        fun load(): String = prefs.getString("servers", null) ?: JSONObject().run {
            // The first builds kept a single address, without a name.
            val old = prefs.getString("ip", "")!!
            val list = JSONArray()
            if (old.isNotEmpty()) list.put(JSONObject().put("name", "Caixa").put("ip", old))
            put("list", list).put("ip", old).toString()
        }

        @JavascriptInterface
        fun store(servers: String) = prefs.edit().putString("servers", servers).remove("ip").apply()

        @JavascriptInterface
        fun valid(ip: String) = allowed(ip)

        @JavascriptInterface
        fun request(id: Int, ip: String, path: String) {
            if (!allowed(ip) || !Lan.isAllowedPath(path)) return js("answer($id,null,true)")
            io.execute {
                val local = localNetwork()
                val status = call(local?.first, ip, path, 1500, 2500)
                js("answer($id,$status,${local != null})")
            }
        }

        @JavascriptInterface
        fun scan(id: Int) = runOnUiThread {
            stopScan()
            val pool = Executors.newFixedThreadPool(32)
            scan = pool
            io.execute {
                val local = localNetwork()
                try {
                    if (local != null) for (ip in Lan.neighbours(local.second)) pool.execute {
                        if (call(local.first, ip, "/api/status", 700, 2000) != null) js("hit($id,'$ip')")
                    }
                    pool.shutdown()
                    pool.awaitTermination(1, TimeUnit.MINUTES)
                } catch (_: Exception) {
                    // Stopped halfway; the page has already moved on.
                }
                js("scanned($id,${local != null})")
            }
        }

        @JavascriptInterface
        fun stopScan() = runOnUiThread { this@MainActivity.stopScan() }

        @JavascriptInterface
        fun catchBack(on: Boolean) = runOnUiThread { this@MainActivity.catchBack(on) }

        /** 0 = press, 1 = one notch, 2 = refused. */
        @JavascriptInterface
        fun tick(kind: Int) = runOnUiThread {
            root.performHapticFeedback(
                when (kind) {
                    0 -> HapticFeedbackConstants.VIRTUAL_KEY
                    1 -> HapticFeedbackConstants.CLOCK_TICK
                    else -> if (Build.VERSION.SDK_INT >= 30) HapticFeedbackConstants.REJECT else HapticFeedbackConstants.LONG_PRESS
                }
            )
        }
    }
}
