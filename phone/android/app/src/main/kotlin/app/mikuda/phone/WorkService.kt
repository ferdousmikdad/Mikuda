package app.mikuda.phone

import android.annotation.SuppressLint
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import android.os.BatteryManager
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import com.it_nomads.fluttersecurestorage.FlutterSecureStoragePlugin
import io.flutter.FlutterInjector
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.embedding.engine.dart.DartExecutor
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel
import java.io.File

/**
 * This phone works while the user's computers are off (safety.md 12zl). The
 * work is in lib/worker.dart, in an engine of its own. Here is only what
 * Android must know: the notice that is always shown, the battery, and
 * keeping awake.
 */
class WorkService : Service() {
    private var engine: FlutterEngine? = null
    private var channel: MethodChannel? = null
    private var awake: PowerManager.WakeLock? = null
    private var shown = "Mikuda"
    private var offWord = "Turn off"
    private val main = Handler(Looper.getMainLooper())
    private var ending = false

    /** It waited for the charger. */
    private val power = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) { look() }
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        running = this
        notices().createNotificationChannel(NotificationChannel(WORK, "Works while computers are off", NotificationManager.IMPORTANCE_LOW).apply { setShowBadge(false) })
        notices().createNotificationChannel(NotificationChannel(DONE, "Finished jobs", NotificationManager.IMPORTANCE_DEFAULT))
        registerReceiver(power, IntentFilter(Intent.ACTION_POWER_CONNECTED))
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        // No work without the notice: it is the user's way to see and stop it.
        if (!show()) { stopSelf(); return START_NOT_STICKY }
        if (intent?.action == OFF || !isOn(this) || !notices().areNotificationsEnabled()) {
            turnOff {}
            return START_NOT_STICKY
        }
        if (engine == null && !ending) { begin() }
        return START_STICKY
    }

    private fun begin() {
        keepAwake(true)
        val loader = FlutterInjector.instance().flutterLoader()
        loader.startInitialization(applicationContext)
        loader.ensureInitializationComplete(applicationContext, null)
        // Only the safe store: nothing that hears, speaks or sees.
        val fresh = FlutterEngine(applicationContext, null, false)
        fresh.plugins.add(FlutterSecureStoragePlugin())
        channel = MethodChannel(fresh.dartExecutor.binaryMessenger, "mikuda/service").apply { setMethodCallHandler(::answer) }
        engine = fresh
        fresh.dartExecutor.executeDartEntrypoint(DartExecutor.DartEntrypoint(loader.findAppBundlePath(), "worker"))
    }

    private fun answer(call: MethodCall, result: MethodChannel.Result) {
        when (call.method) {
            "folder" -> result.success(filesDir.path)
            "battery" -> {
                // The notices were switched off in Android: then no work.
                if (!notices().areNotificationsEnabled()) { main.post { turnOff {} } }
                val now = registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
                val level = now?.getIntExtra(BatteryManager.EXTRA_LEVEL, 100) ?: 100
                val most = now?.getIntExtra(BatteryManager.EXTRA_SCALE, 100) ?: 100
                val charging = (now?.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) ?: 0) != 0
                result.success(mapOf("level" to level * 100 / maxOf(most, 1), "charging" to charging))
            }
            "say" -> {
                status = call.argument<String>("status") ?: ""
                asks = call.argument<Int>("asks") ?: 0
                shown = call.argument<String>("shown") ?: shown
                offWord = call.argument<String>("off") ?: offWord
                keepAwake(call.argument<Boolean>("rests") != true)
                show()
                result.success(null)
            }
            "tell" -> {
                tell(call.argument<String>("title") ?: "", call.argument<String>("text") ?: "")
                result.success(null)
            }
            // It was unlinked: there is nothing to work for.
            "over" -> { result.success(null); main.post { turnOff {} } }
            else -> result.notImplemented()
        }
    }

    fun look() { channel?.invokeMethod("look", null) }

    /** The work is given back first, but never waited for long. */
    fun turnOff(then: () -> Unit) {
        prefs(this).edit().putBoolean("on", false).apply()
        if (ending) { return then() }
        ending = true
        var over = false
        val end = {
            if (!over) {
                over = true
                stopForeground(STOP_FOREGROUND_REMOVE)
                stopSelf()
                close()
                then()
            }
        }
        val work = channel ?: return end()
        work.invokeMethod("end", null, object : MethodChannel.Result {
            override fun success(result: Any?) = end()
            override fun error(code: String, message: String?, details: Any?) = end()
            override fun notImplemented() = end()
        })
        main.postDelayed({ end() }, 4000)
    }

    private fun close() {
        channel?.setMethodCallHandler(null)
        channel = null
        engine?.destroy()
        engine = null
        keepAwake(false)
        status = ""
        if (running === this) { running = null }
    }

    override fun onDestroy() {
        unregisterReceiver(power)
        close()
        super.onDestroy()
    }

    // While it works or listens for work. Not while it rests. Held as long as
    // the user has this on, so it has no time of its own.
    @SuppressLint("WakelockTimeout")
    private fun keepAwake(on: Boolean) {
        val lock = awake ?: (getSystemService(POWER_SERVICE) as PowerManager).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "mikuda:work").apply { setReferenceCounted(false) }.also { awake = it }
        if (on) { lock.acquire() } else if (lock.isHeld) { lock.release() }
    }

    private fun notices() = getSystemService(NotificationManager::class.java)

    private fun to(action: String): PendingIntent = PendingIntent.getForegroundService(this, action.hashCode(), Intent(this, WorkService::class.java).setAction(action), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)

    private fun app(): PendingIntent = PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP), PendingIntent.FLAG_IMMUTABLE)

    private fun show(): Boolean {
        val notice = Notification.Builder(this, WORK)
            .setSmallIcon(R.mipmap.ic_launcher)
            .setContentTitle("Mikuda")
            .setContentText(shown)
            .setContentIntent(app())
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            // Newer Androids let it be swiped away: then it comes back.
            .setDeleteIntent(to(SHOW))
            .addAction(Notification.Action.Builder(null, offWord, to(OFF)).build())
            .build()
        return runCatching {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                startForeground(NOTICE, notice, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE)
            } else {
                startForeground(NOTICE, notice)
            }
        }.isSuccess
    }

    private fun tell(title: String, text: String) {
        if (MainActivity.front) { return }
        val notice = Notification.Builder(this, DONE)
            .setSmallIcon(R.mipmap.ic_launcher)
            .setContentTitle(title)
            .setContentText(text)
            .setContentIntent(app())
            .setAutoCancel(true)
            // What it was about is not read on a locked phone.
            .setVisibility(Notification.VISIBILITY_PRIVATE)
            .build()
        notices().notify(text, DONE_ID, notice)
    }

    companion object {
        private const val WORK = "work"
        private const val DONE = "done"
        private const val NOTICE = 7201
        private const val DONE_ID = 7202
        private const val OFF = "off"
        private const val SHOW = "show"
        var running: WorkService? = null
        var status = ""
        var asks = 0

        private fun prefs(context: Context) = context.getSharedPreferences("mikuda-work", MODE_PRIVATE)
        fun isOn(context: Context) = prefs(context).getBoolean("on", false)

        /** False when Android or the user does not allow the notice. */
        fun start(context: Context): Boolean {
            if (!context.getSystemService(NotificationManager::class.java).areNotificationsEnabled()) { return false }
            prefs(context).edit().putBoolean("on", true).apply()
            return again(context)
        }

        /** Begun anew after the phone or the app was. Only if it was on. */
        fun again(context: Context): Boolean = isOn(context) && runCatching { context.startForegroundService(Intent(context, WorkService::class.java)) }.isSuccess

        fun stop(context: Context, then: () -> Unit) {
            prefs(context).edit().putBoolean("on", false).apply()
            running?.turnOff(then) ?: then()
        }

        fun forget(context: Context) {
            for (end in listOf("", ".new", ".broken")) { File(context.filesDir, "work.json$end").delete() }
            asks = 0
        }
    }
}

class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action == Intent.ACTION_BOOT_COMPLETED || intent.action == Intent.ACTION_MY_PACKAGE_REPLACED) { WorkService.again(context) }
    }
}
