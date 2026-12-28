package com.oxide.debloater

import android.app.AppOpsManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.app.usage.UsageStatsManager
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.os.BatteryManager
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import android.os.Process
import android.os.SystemClock
import android.util.Log
import androidx.core.app.NotificationCompat
import androidx.core.content.ContextCompat
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.util.ArrayDeque
import java.util.Locale
import kotlin.math.abs
import kotlin.math.exp
import kotlin.math.max
import kotlin.math.roundToInt

/**
 * Franco Kernel Manager–style background battery monitor service.
 * - Isolated in `android:process=":monitor"` (pure Kotlin, zero Rust/GLES overhead)
 *   so swiping Oxide from Recent Apps closes only the UI process while monitoring continues.
 * - Updates live metrics, smoothed 5-second % /hour active drain, and notification every 5s.
 * - Strictly offline — zero network access.
 */
class BatteryMonitorService : Service() {

    companion object {
        private const val TAG = "OxideMonitorService"

        const val ACTION_START = "com.oxide.debloater.ACTION_MONITOR_START"
        const val ACTION_STOP = "com.oxide.debloater.ACTION_MONITOR_STOP"
        const val ACTION_RESET = "com.oxide.debloater.ACTION_MONITOR_RESET"

        private const val CHANNEL_ID = "oxide_battery_monitor"
        private const val NOTIFICATION_ID = 4042
        private const val STATE_FILE = "oxide_monitor_state.json"
        private const val MAX_SAMPLES = 120
        private const val TICK_MS = 5_000L
        private const val MIN_BROADCAST_INTERVAL_MS = 1_500L
        private const val APP_USAGE_CACHE_MS = 15_000L
        private const val RATE_EMA_TAU_SECS = 30.0
        private const val ROLLING_WINDOW_MS = 300_000L
        private const val MIN_FALLBACK_SPAN_MS = 30_000L
        private const val MAX_ROLLING_POINTS = 60
        private const val UNAVAILABLE_RATE = -1f

        @Volatile
        var isRunningFlag: Boolean = false
            private set

        @Volatile
        private var cachedAppUsageJson: JSONArray = JSONArray()

        @Volatile
        private var lastAppUsageQueryMs: Long = 0L

        private val fileLock = Any()

        private fun safeDouble(v: Float): Double = if (v.isFinite()) v.toDouble() else 0.0

        private fun safeRateDouble(v: Float): Double =
            if (v.isFinite() && v >= 0f) v.coerceIn(0f, 120f).toDouble() else -1.0

        private fun sanitizeNonNegative(v: Float): Float =
            if (v.isFinite() && v >= 0.05f) v else 0f

        fun stateFile(context: Context): File = File(context.filesDir, STATE_FILE)

        fun isPersistedRunning(context: Context): Boolean {
            return try {
                val file = stateFile(context)
                if (!file.exists()) return false
                JSONObject(file.readText()).optBoolean("is_running", false)
            } catch (e: Throwable) {
                Log.e(TAG, "Failed to read persisted monitor running state", e)
                false
            }
        }

        fun hasNotificationPermission(context: Context): Boolean {
            return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                ContextCompat.checkSelfPermission(
                    context,
                    android.Manifest.permission.POST_NOTIFICATIONS
                ) == PackageManager.PERMISSION_GRANTED
            } else {
                true
            }
        }

        fun hasUsageAccess(context: Context): Boolean {
            return try {
                val appOps = context.getSystemService(Context.APP_OPS_SERVICE) as AppOpsManager
                val mode = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    appOps.unsafeCheckOpNoThrow(
                        AppOpsManager.OPSTR_GET_USAGE_STATS,
                        Process.myUid(),
                        context.packageName
                    )
                } else {
                    @Suppress("DEPRECATION")
                    appOps.checkOpNoThrow(
                        AppOpsManager.OPSTR_GET_USAGE_STATS,
                        Process.myUid(),
                        context.packageName
                    )
                }
                mode == AppOpsManager.MODE_ALLOWED
            } catch (_: Throwable) {
                false
            }
        }

        fun buildSnapshotJson(context: Context): String {
            val file = stateFile(context)
            val obj = synchronized(fileLock) {
                if (file.exists()) {
                    try {
                        JSONObject(file.readText())
                    } catch (e: Throwable) {
                        Log.e(TAG, "Failed to parse monitor state JSON in buildSnapshotJson", e)
                        JSONObject()
                    }
                } else {
                    JSONObject()
                }
            }

            val bm = context.getSystemService(Context.BATTERY_SERVICE) as? BatteryManager
            val intent = try {
                context.registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
            } catch (e: Throwable) {
                Log.e(TAG, "Failed to read sticky battery intent in buildSnapshotJson", e)
                null
            }
            val pm = context.getSystemService(Context.POWER_SERVICE) as? PowerManager
            val level = intent?.getIntExtra(BatteryManager.EXTRA_LEVEL, -1) ?: -1
            val scale = intent?.getIntExtra(BatteryManager.EXTRA_SCALE, -1) ?: -1
            val pct = if (level >= 0 && scale > 0) {
                ((level.toFloat() / scale.toFloat()) * 100f).roundToInt().coerceIn(0, 100)
            } else {
                bm?.getIntProperty(BatteryManager.BATTERY_PROPERTY_CAPACITY)?.coerceIn(0, 100) ?: 0
            }
            val status = intent?.getIntExtra(BatteryManager.EXTRA_STATUS, BatteryManager.BATTERY_STATUS_DISCHARGING)
                ?: BatteryManager.BATTERY_STATUS_DISCHARGING
            val isCharging = status == BatteryManager.BATTERY_STATUS_CHARGING ||
                status == BatteryManager.BATTERY_STATUS_FULL
            val currentMa = parseCurrentMa(bm?.getIntProperty(BatteryManager.BATTERY_PROPERTY_CURRENT_NOW) ?: 0)
            val voltageMv = intent?.getIntExtra(BatteryManager.EXTRA_VOLTAGE, 0) ?: 0
            val tempTenths = intent?.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, 0) ?: 0
            val isScreenOn = pm?.isInteractive ?: true
            val isDoze = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) {
                pm?.isDeviceIdleMode ?: false
            } else {
                false
            }

            val usageGranted = hasUsageAccess(context)
            val notifGranted = hasNotificationPermission(context)

            val startedAtMs = obj.optLong("started_at_ms", 0L)
            val totalDrainMah = obj.optDouble("total_drain_mah", 0.0).toFloat()
            val totalDrainPct = obj.optDouble("total_drain_pct", 0.0).toFloat()
            val activeDrainMah = obj.optDouble("active_drain_mah", 0.0).toFloat()
            val activeDrainPct = obj.optDouble("active_drain_pct", 0.0).toFloat()

            // Refresh expensive UsageStatsManager query at most once every 15s
            val nowMs = System.currentTimeMillis()
            val appsArray = if (usageGranted) {
                if (nowMs - lastAppUsageQueryMs >= APP_USAGE_CACHE_MS || cachedAppUsageJson.length() == 0) {
                    lastAppUsageQueryMs = nowMs
                    cachedAppUsageJson = queryAppBatteryUsage(
                        context = context,
                        sinceMs = if (startedAtMs > 0L) startedAtMs else nowMs - 3_600_000L * 6L,
                        screenOnDrainMah = max(activeDrainMah, totalDrainMah),
                        screenOnDrainPct = max(activeDrainPct, totalDrainPct)
                    )
                }
                cachedAppUsageJson
            } else {
                JSONArray()
            }

            val persistedRunning = obj.optBoolean("is_running", false)
            val effectiveRunning = isRunningFlag || persistedRunning

            return JSONObject().apply {
                put("is_running", effectiveRunning)
                put("notification_granted", notifGranted)
                put("usage_access_granted", usageGranted)
                put("is_screen_on", isScreenOn)
                put("is_idle_doze", isDoze)
                put("is_charging", isCharging)
                put("current_level_pct", pct)
                put("current_ma", currentMa)
                put("voltage_mv", voltageMv)
                put("temp_tenths_c", tempTenths)
                put("started_at_ms", startedAtMs)
                put("total_elapsed_secs", obj.optLong("total_elapsed_ms", obj.optLong("total_elapsed_secs", 0L) * 1000L) / 1000L)
                put("active_secs", obj.optLong("active_ms", obj.optLong("active_secs", 0L) * 1000L) / 1000L)
                put("active_drain_pct", activeDrainPct.toDouble())
                put("active_drain_mah", activeDrainMah.toDouble())
                put("screen_off_secs", obj.optLong("screen_off_ms", obj.optLong("screen_off_secs", 0L) * 1000L) / 1000L)
                put("screen_off_drain_pct", obj.optDouble("screen_off_drain_pct", 0.0))
                put("screen_off_drain_mah", obj.optDouble("screen_off_drain_mah", 0.0))
                put("idle_secs", obj.optLong("idle_ms", obj.optLong("idle_secs", 0L) * 1000L) / 1000L)
                put("idle_drain_pct", obj.optDouble("idle_drain_pct", 0.0))
                put("idle_drain_mah", obj.optDouble("idle_drain_mah", 0.0))
                put("total_drain_pct", totalDrainPct.toDouble())
                put("total_drain_mah", totalDrainMah.toDouble())
                put("live_drain_rate_pct_hr", obj.optDouble("live_drain_rate_pct_hr", -1.0))
                put("samples", obj.optJSONArray("samples") ?: JSONArray())
                put("app_usage", appsArray)
            }.toString()
        }

        fun resetStoredSession(context: Context) {
            try {
                lastAppUsageQueryMs = 0L
                cachedAppUsageJson = JSONArray()
                val file = stateFile(context)
                if (file.exists()) {
                    file.delete()
                }
            } catch (e: Throwable) {
                Log.e(TAG, "Failed to reset stored monitor session", e)
            }
        }

        private fun parseCurrentMa(rawValue: Int): Int {
            val absVal = abs(rawValue)
            return when {
                absVal == 0 || rawValue == Int.MIN_VALUE -> 0
                absVal > 20_000 -> (absVal / 1000f).roundToInt()
                else -> absVal
            }
        }

        private fun queryAppBatteryUsage(
            context: Context,
            sinceMs: Long,
            screenOnDrainMah: Float,
            screenOnDrainPct: Float
        ): JSONArray {
            val arr = JSONArray()
            try {
                val usm = context.getSystemService(Context.USAGE_STATS_SERVICE) as? UsageStatsManager
                    ?: return arr
                val nowMs = System.currentTimeMillis()
                val startMs = sinceMs.coerceAtLeast(nowMs - 24L * 3600L * 1000L)
                val stats = usm.queryUsageStats(UsageStatsManager.INTERVAL_DAILY, startMs, nowMs)
                    ?: return arr
                val pm = context.packageManager

                val aggregated = mutableMapOf<String, Long>()
                for (st in stats) {
                    val pkg = st.packageName ?: continue
                    val fg = st.totalTimeInForeground
                    if (fg <= 5_000L) continue
                    aggregated[pkg] = (aggregated[pkg] ?: 0L) + fg
                }

                val sorted = aggregated.entries.sortedByDescending { it.value }.take(20)
                val totalFgMs = sorted.sumOf { it.value }.coerceAtLeast(1L)

                val effectiveMah = if (screenOnDrainMah > 1f) {
                    screenOnDrainMah
                } else {
                    (totalFgMs.toFloat() / 3_600_000f) * 350f
                }
                val effectivePct = if (screenOnDrainPct > 0.05f) {
                    screenOnDrainPct
                } else {
                    (effectiveMah / 5000f) * 100f
                }

                for ((pkg, fgMs) in sorted) {
                    val share = (fgMs.toFloat() / totalFgMs.toFloat()).coerceIn(0f, 1f)
                    val label = try {
                        val ai = pm.getApplicationInfo(pkg, 0)
                        pm.getApplicationLabel(ai).toString().takeIf { it.isNotBlank() } ?: pkg
                    } catch (_: Throwable) {
                        pkg.substringAfterLast('.').replaceFirstChar { it.uppercase() }
                    }
                    arr.put(
                        JSONObject().apply {
                            put("package_name", pkg)
                            put("app_name", label)
                            put("foreground_ms", fgMs)
                            put("share_pct", (share * 100f).toDouble())
                            put("estimated_mah", (effectiveMah * share).toDouble())
                            put("estimated_pct", (effectivePct * share).toDouble())
                        }
                    )
                }
            } catch (_: Throwable) {
            }
            return arr
        }
    }

    private val handler = Handler(Looper.getMainLooper())
    private var receiverRegistered = false
    private var persistedRunningOnLoad = false

    private var startedAtMs: Long = 0L
    private var lastTickElapsedMs: Long = 0L
    private var lastChargeUah: Int = 0
    private var lastLevelPct: Float = 0f
    private var lastLevelInt: Int = -1
    private var lastSampleElapsedMs: Long = 0L

    private var cachedDesignMah: Int = 5000
    private var cachedStateFileModifiedMs: Long = -1L

    private var totalElapsedMs: Long = 0L
    private var activeMs: Long = 0L
    private var activeDrainPct: Float = 0f
    private var activeDrainMah: Float = 0f
    private var screenOffMs: Long = 0L
    private var screenOffDrainPct: Float = 0f
    private var screenOffDrainMah: Float = 0f
    private var idleMs: Long = 0L
    private var idleDrainPct: Float = 0f
    private var idleDrainMah: Float = 0f
    private var totalDrainPct: Float = 0f
    private var totalDrainMah: Float = 0f
    private var liveDrainRatePctHr: Float = UNAVAILABLE_RATE
    private val rollingDrainPoints = ArrayDeque<Pair<Long, Float>>()
    private val samples = JSONArray()

    private val tickRunnable = object : Runnable {
        override fun run() {
            if (!isRunningFlag) return
            try {
                recordTick(forceSample = false)
            } catch (e: Throwable) {
                Log.e(TAG, "Error during 5s monitor tick", e)
            }
            if (isRunningFlag) {
                handler.removeCallbacks(this)
                handler.postDelayed(this, TICK_MS)
            }
        }
    }

    private val stateReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context?, intent: Intent?) {
            if (!isRunningFlag) return
            try {
                val batteryIntent = if (intent?.action == Intent.ACTION_BATTERY_CHANGED) intent else null
                if (batteryIntent != null) {
                    val lvl = batteryIntent.getIntExtra(BatteryManager.EXTRA_LEVEL, -1)
                    val scl = batteryIntent.getIntExtra(BatteryManager.EXTRA_SCALE, -1)
                    val pctInt = if (lvl >= 0 && scl > 0) {
                        ((lvl.toFloat() / scl.toFloat()) * 100f).roundToInt().coerceIn(0, 100)
                    } else {
                        -1
                    }
                    val sinceLastMs = SystemClock.elapsedRealtime() - lastTickElapsedMs
                    // Always process integer % drops immediately; throttle rapid sub-second noise broadcasts
                    if (pctInt == lastLevelInt && sinceLastMs in 0L until MIN_BROADCAST_INTERVAL_MS) {
                        return
                    }
                }
                recordTick(forceSample = batteryIntent != null, batteryIntent = batteryIntent)
            } catch (e: Throwable) {
                Log.e(TAG, "Error handling state broadcast ${intent?.action}", e)
            }
        }
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        Log.i("StartupTrace", "BatteryMonitorService.onCreate pid=${Process.myPid()}")
        createNotificationChannel()
        loadSessionState()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        return try {
            when (intent?.action) {
                ACTION_STOP -> {
                    stopMonitoring()
                    START_NOT_STICKY
                }
                ACTION_RESET -> {
                    resetSessionInMemory()
                    saveSessionState(running = isRunningFlag)
                    if (isRunningFlag) {
                        updateNotification()
                        START_STICKY
                    } else {
                        START_NOT_STICKY
                    }
                }
                null -> {
                    // System START_STICKY restart: only resume if user had not explicitly stopped monitoring
                    if (!persistedRunningOnLoad && !isRunningFlag) {
                        Log.i(TAG, "Skipping START_STICKY restart because monitor was stopped")
                        stopSelf()
                        START_NOT_STICKY
                    } else {
                        startMonitoring()
                        if (isRunningFlag) START_STICKY else START_NOT_STICKY
                    }
                }
                else -> {
                    startMonitoring()
                    if (isRunningFlag) START_STICKY else START_NOT_STICKY
                }
            }
        } catch (e: Throwable) {
            Log.e(TAG, "Fatal error in onStartCommand", e)
            isRunningFlag = false
            saveSessionState(running = false)
            stopSelf()
            START_NOT_STICKY
        }
    }

    override fun onTaskRemoved(rootIntent: Intent?) {
        Log.i("StartupTrace", "BatteryMonitorService.onTaskRemoved isRunning=$isRunningFlag")
        // Only the :monitor process stays alive when user swipes Oxide UI from Recent Apps
        if (isRunningFlag) {
            try {
                recordTick(forceSample = false)
                saveSessionState(running = true)
            } catch (e: Throwable) {
                Log.e(TAG, "Error saving state in onTaskRemoved", e)
            }
        }
        super.onTaskRemoved(rootIntent)
    }

    override fun onDestroy() {
        handler.removeCallbacks(tickRunnable)
        unregisterStateReceiver()
        // Only stopMonitoring() writes running=false. Preserve running=true on OS-initiated teardown.
        if (isRunningFlag) {
            try {
                saveSessionState(running = true)
            } catch (e: Throwable) {
                Log.e(TAG, "Error persisting state in onDestroy", e)
            }
        }
        super.onDestroy()
    }

    private fun startMonitoring() {
        val notif = buildNotification()
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                startForeground(
                    NOTIFICATION_ID,
                    notif,
                    ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE
                )
            } else {
                startForeground(NOTIFICATION_ID, notif)
            }
        } catch (e: Throwable) {
            // Android 12+ ForegroundServiceStartNotAllowedException guard — log and stop cleanly
            Log.e(TAG, "startForeground failed", e)
            isRunningFlag = false
            persistedRunningOnLoad = false
            saveSessionState(running = false)
            stopSelf()
            return
        }

        val alreadyRunning = isRunningFlag
        isRunningFlag = true
        persistedRunningOnLoad = true
        if (startedAtMs <= 0L) {
            startedAtMs = System.currentTimeMillis()
        }
        val nowElapsed = SystemClock.elapsedRealtime()
        lastTickElapsedMs = nowElapsed
        val (pct, chargeUah, _) = readBatteryRaw()
        if (lastLevelPct <= 0f) lastLevelPct = pct
        lastLevelInt = pct.roundToInt().coerceIn(0, 100)
        if (lastChargeUah <= 0 && chargeUah > 0) lastChargeUah = chargeUah

        registerStateReceiver()
        handler.removeCallbacks(tickRunnable)
        if (!alreadyRunning) {
            recordTick(forceSample = true)
        }
        handler.removeCallbacks(tickRunnable)
        handler.postDelayed(tickRunnable, TICK_MS)
        saveSessionState(running = true)
    }

    private fun stopMonitoring() {
        if (isRunningFlag) {
            try {
                recordTick(forceSample = true)
            } catch (e: Throwable) {
                Log.e(TAG, "Error during final tick on stop", e)
            }
        }
        isRunningFlag = false
        persistedRunningOnLoad = false
        handler.removeCallbacks(tickRunnable)
        unregisterStateReceiver()
        saveSessionState(running = false)
        try {
            stopForeground(STOP_FOREGROUND_REMOVE)
        } catch (e: Throwable) {
            Log.e(TAG, "stopForeground failed", e)
        }
        stopSelf()
    }

    private fun registerStateReceiver() {
        if (receiverRegistered) return
        val filter = IntentFilter().apply {
            addAction(Intent.ACTION_SCREEN_ON)
            addAction(Intent.ACTION_SCREEN_OFF)
            addAction(Intent.ACTION_BATTERY_CHANGED)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) {
                addAction(PowerManager.ACTION_DEVICE_IDLE_MODE_CHANGED)
            }
        }
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                registerReceiver(stateReceiver, filter, Context.RECEIVER_NOT_EXPORTED)
            } else {
                registerReceiver(stateReceiver, filter)
            }
            receiverRegistered = true
        } catch (e: Throwable) {
            Log.e(TAG, "Failed to register stateReceiver", e)
        }
    }

    private fun unregisterStateReceiver() {
        if (!receiverRegistered) return
        try {
            unregisterReceiver(stateReceiver)
        } catch (e: Throwable) {
            Log.e(TAG, "Failed to unregister stateReceiver", e)
        }
        receiverRegistered = false
    }

    private fun readBatteryRaw(existingIntent: Intent? = null): Triple<Float, Int, Boolean> {
        val bm = getSystemService(Context.BATTERY_SERVICE) as? BatteryManager
        val intent = existingIntent ?: try {
            registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
        } catch (_: Throwable) {
            null
        }
        val level = intent?.getIntExtra(BatteryManager.EXTRA_LEVEL, -1) ?: -1
        val scale = intent?.getIntExtra(BatteryManager.EXTRA_SCALE, -1) ?: -1
        val pct = if (level >= 0 && scale > 0) {
            (level.toFloat() / scale.toFloat()) * 100f
        } else {
            (bm?.getIntProperty(BatteryManager.BATTERY_PROPERTY_CAPACITY) ?: 0).toFloat()
        }
        val uah = bm?.getIntProperty(BatteryManager.BATTERY_PROPERTY_CHARGE_COUNTER) ?: 0
        val status = intent?.getIntExtra(BatteryManager.EXTRA_STATUS, BatteryManager.BATTERY_STATUS_DISCHARGING)
            ?: BatteryManager.BATTERY_STATUS_DISCHARGING
        val isCharging = status == BatteryManager.BATTERY_STATUS_CHARGING ||
            status == BatteryManager.BATTERY_STATUS_FULL
        val safePct = if (pct.isFinite()) pct.coerceIn(0f, 100f) else 0f
        return Triple(safePct, max(0, uah), isCharging)
    }

    private fun updateLiveDrainRate(
        deltaMs: Long,
        currentMa: Int,
        designMah: Int,
        isCharging: Boolean
    ) {
        if (isCharging) {
            liveDrainRatePctHr = UNAVAILABLE_RATE
            rollingDrainPoints.clear()
            return
        }

        val dischargingMs = activeMs + screenOffMs
        rollingDrainPoints.addLast(Pair(dischargingMs, totalDrainPct))
        while (rollingDrainPoints.size > MAX_ROLLING_POINTS) {
            rollingDrainPoints.removeFirst()
        }
        while (rollingDrainPoints.size > 2 &&
            dischargingMs - rollingDrainPoints.first().first > ROLLING_WINDOW_MS
        ) {
            rollingDrainPoints.removeFirst()
        }

        if (currentMa > 0 && designMah > 0) {
            val instRate = ((currentMa.toFloat() / designMah.toFloat()) * 100f).coerceIn(0f, 120f)
            liveDrainRatePctHr = if (!liveDrainRatePctHr.isFinite() || liveDrainRatePctHr < 0f) {
                instRate
            } else {
                val dtSecs = (deltaMs / 1000.0).coerceIn(0.5, 60.0)
                val alpha = (1.0 - exp(-dtSecs / RATE_EMA_TAU_SECS)).toFloat().coerceIn(0.05f, 1f)
                (alpha * instRate + (1f - alpha) * liveDrainRatePctHr).coerceIn(0f, 120f)
            }
            return
        }

        // Fallback when current_now is unsupported/0: rolling percentage-drop window
        val oldest = rollingDrainPoints.firstOrNull()
        if (oldest != null) {
            val spanMs = dischargingMs - oldest.first
            val dPct = totalDrainPct - oldest.second
            if (spanMs >= MIN_FALLBACK_SPAN_MS && dPct > 0f) {
                val rate = dPct / (spanMs.toFloat() / 3_600_000f)
                liveDrainRatePctHr = if (rate.isFinite()) rate.coerceIn(0f, 120f) else UNAVAILABLE_RATE
                return
            }
        }

        val sessionRate = ratePerHour(totalDrainPct, dischargingMs)
        liveDrainRatePctHr = if (dischargingMs >= 15_000L && totalDrainPct > 0f && sessionRate.isFinite()) {
            sessionRate
        } else {
            UNAVAILABLE_RATE
        }
    }

    private fun recordTick(forceSample: Boolean, batteryIntent: Intent? = null) {
        val nowElapsed = SystemClock.elapsedRealtime()
        val deltaMs = if (lastTickElapsedMs > 0L) {
            (nowElapsed - lastTickElapsedMs).coerceIn(0L, 600_000L)
        } else {
            0L
        }
        lastTickElapsedMs = nowElapsed

        val pm = getSystemService(Context.POWER_SERVICE) as? PowerManager
        val isScreenOn = pm?.isInteractive ?: true
        val isDoze = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) {
            pm?.isDeviceIdleMode ?: false
        } else {
            false
        }

        val effectiveIntent = batteryIntent ?: try {
            registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
        } catch (e: Throwable) {
            Log.e(TAG, "Failed to query sticky battery intent", e)
            null
        }
        val (pct, chargeUah, isCharging) = readBatteryRaw(effectiveIntent)
        val bm = getSystemService(Context.BATTERY_SERVICE) as? BatteryManager
        val currentMa = parseCurrentMa(bm?.getIntProperty(BatteryManager.BATTERY_PROPERTY_CURRENT_NOW) ?: 0)
        val designMah = readDesignCapacityMah()

        totalElapsedMs += deltaMs

        if (!isCharging && deltaMs > 0L) {
            val designMahF = designMah.toFloat()
            val deltaMah = if (lastChargeUah > 100_000 && chargeUah > 100_000 && chargeUah < lastChargeUah) {
                ((lastChargeUah - chargeUah) / 1000f).coerceIn(0f, 500f)
            } else if (lastLevelPct > pct) {
                ((lastLevelPct - pct) / 100f) * designMahF
            } else {
                0f
            }
            val deltaPct = if (deltaMah > 0f && lastChargeUah > 100_000 && chargeUah > 100_000) {
                ((deltaMah / designMahF) * 100f).coerceIn(0f, 20f)
            } else if (lastLevelPct > pct) {
                (lastLevelPct - pct).coerceIn(0f, 20f)
            } else {
                0f
            }

            if (isScreenOn) {
                activeMs += deltaMs
                activeDrainMah += deltaMah
                activeDrainPct += deltaPct
            } else {
                screenOffMs += deltaMs
                screenOffDrainMah += deltaMah
                screenOffDrainPct += deltaPct
                if (isDoze || currentMa in 1..120) {
                    idleMs += deltaMs
                    idleDrainMah += deltaMah
                    idleDrainPct += deltaPct
                }
            }
            totalDrainMah += deltaMah
            totalDrainPct += deltaPct
        }

        updateLiveDrainRate(deltaMs, currentMa, designMah, isCharging)

        lastLevelPct = pct
        lastLevelInt = pct.roundToInt().coerceIn(0, 100)
        if (chargeUah > 0) lastChargeUah = chargeUah

        synchronized(fileLock) {
            if (forceSample || (nowElapsed - lastSampleElapsedMs) >= 15_000L || samples.length() == 0) {
                lastSampleElapsedMs = nowElapsed
                samples.put(
                    JSONObject().apply {
                        put("timestamp_ms", System.currentTimeMillis())
                        put("level_pct", safeDouble(pct))
                        put("current_ma", currentMa)
                        put("is_screen_on", isScreenOn)
                        put("is_charging", isCharging)
                    }
                )
                while (samples.length() > MAX_SAMPLES) {
                    samples.remove(0)
                }
            }
        }

        saveSessionState(running = isRunningFlag)
        updateNotification(effectiveIntent, isScreenOn, isDoze, currentMa)
    }

    private fun readDesignCapacityMah(): Int {
        return try {
            val file = File(filesDir, "oxide_state.json")
            if (!file.exists()) return cachedDesignMah
            val mod = file.lastModified()
            if (mod == cachedStateFileModifiedMs) return cachedDesignMah
            cachedStateFileModifiedMs = mod
            val cap = JSONObject(file.readText())
                .optJSONObject("settings")
                ?.optInt("custom_design_capacity_mah", 5000) ?: 5000
            cachedDesignMah = if (cap in 1500..15000) cap else 5000
            cachedDesignMah
        } catch (e: Throwable) {
            Log.e(TAG, "Failed to read design capacity from oxide_state.json", e)
            cachedDesignMah
        }
    }

    private fun ratePerHour(drainPct: Float, ms: Long): Float {
        return if (ms < 15_000L || drainPct <= 0f) 0f
        else (drainPct / (ms.toFloat() / 3_600_000f)).coerceIn(0f, 120f)
    }

    private fun formatDuration(ms: Long): String {
        val secs = ms / 1000L
        val h = secs / 3600L
        val m = (secs % 3600L) / 60L
        val s = secs % 60L
        return when {
            h > 0L -> "${h}h ${m}m"
            m > 0L -> "${m}m ${s}s"
            else -> "${s}s"
        }
    }

    private fun createNotificationChannel() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            try {
                val mgr = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
                val ch = NotificationChannel(
                    CHANNEL_ID,
                    "Oxide Live Battery Monitor",
                    NotificationManager.IMPORTANCE_LOW
                ).apply {
                    description = "Persistent live active, screen-off, and idle drain monitor (5s updates)."
                    setShowBadge(false)
                }
                mgr.createNotificationChannel(ch)
            } catch (e: Throwable) {
                Log.e(TAG, "Failed to create notification channel", e)
            }
        }
    }

    private fun formatOneDecimal(value: Float): String {
        val clean = sanitizeNonNegative(value)
        return String.format(Locale.US, "%.1f", clean)
    }

    private fun buildNotification(
        existingIntent: Intent? = null,
        isScreenOn: Boolean = true,
        isDoze: Boolean = false,
        knownCurrentMa: Int = -1
    ): Notification {
        val intent = existingIntent ?: try {
            registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
        } catch (e: Throwable) {
            Log.e(TAG, "Failed to read battery intent for notification", e)
            null
        }
        val bm = getSystemService(Context.BATTERY_SERVICE) as? BatteryManager
        val level = intent?.getIntExtra(BatteryManager.EXTRA_LEVEL, -1) ?: -1
        val scale = intent?.getIntExtra(BatteryManager.EXTRA_SCALE, -1) ?: -1
        val batteryPct = if (level >= 0 && scale > 0) {
            ((level.toFloat() / scale.toFloat()) * 100f).roundToInt().coerceIn(0, 100)
        } else {
            bm?.getIntProperty(BatteryManager.BATTERY_PROPERTY_CAPACITY)?.coerceIn(0, 100) ?: 0
        }
        val tempC = ((intent?.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, 300) ?: 300) / 10f)
            .let { if (it.isFinite()) it.roundToInt() else 0 }
        val status = intent?.getIntExtra(BatteryManager.EXTRA_STATUS, BatteryManager.BATTERY_STATUS_DISCHARGING)
            ?: BatteryManager.BATTERY_STATUS_DISCHARGING
        val statusText = when (status) {
            BatteryManager.BATTERY_STATUS_FULL -> "Full"
            BatteryManager.BATTERY_STATUS_CHARGING -> "Charging"
            BatteryManager.BATTERY_STATUS_NOT_CHARGING -> "Not charging"
            else -> "Discharging"
        }
        val currentMa = if (knownCurrentMa >= 0) {
            knownCurrentMa
        } else {
            parseCurrentMa(bm?.getIntProperty(BatteryManager.BATTERY_PROPERTY_CURRENT_NOW) ?: 0)
        }

        val title = if (currentMa > 0) {
            String.format(Locale.US, "%d%% · %d°C · %s %d mA", batteryPct, tempC, statusText, currentMa)
        } else {
            String.format(Locale.US, "%d%% · %d°C · %s", batteryPct, tempC, statusText)
        }

        val activeRate = sanitizeNonNegative(ratePerHour(activeDrainPct, activeMs))
        val idleRate = sanitizeNonNegative(ratePerHour(idleDrainPct, idleMs))

        val cleanScreenOnPct = sanitizeNonNegative(activeDrainPct)
        val cleanScreenOffPct = sanitizeNonNegative(screenOffDrainPct)
        val deepSleepMs = idleMs.coerceIn(0L, screenOffMs)
        val deepSleepPct = sanitizeNonNegative(idleDrainPct).coerceIn(0f, cleanScreenOffPct)
        val awakeMs = (screenOffMs - deepSleepMs).coerceAtLeast(0L)
        val awakePct = (cleanScreenOffPct - deepSleepPct).coerceAtLeast(0f)

        val ratesLine = String.format(
            Locale.US,
            "Active drain: %s%% /hr · Idle drain: %s%% /hr",
            formatOneDecimal(activeRate),
            formatOneDecimal(idleRate)
        )
        val bigText = buildString {
            append(ratesLine)
            append('\n')
            append(String.format(Locale.US, "Screen on: %s (%s%%)", formatDuration(activeMs), formatOneDecimal(cleanScreenOnPct)))
            append('\n')
            append(String.format(Locale.US, "Screen off: %s (%s%%)", formatDuration(screenOffMs), formatOneDecimal(cleanScreenOffPct)))
            append('\n')
            append(String.format(Locale.US, "Deep sleep: %s (%s%%)", formatDuration(deepSleepMs), formatOneDecimal(deepSleepPct)))
            append('\n')
            append(String.format(Locale.US, "Awake: %s (%s%%)", formatDuration(awakeMs), formatOneDecimal(awakePct)))
        }

        val openIntent = PendingIntent.getActivity(
            this,
            0,
            Intent(this, OxideActivity::class.java).apply {
                flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
            },
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )

        val stopIntent = PendingIntent.getService(
            this,
            1,
            Intent(this, BatteryMonitorService::class.java).apply { action = ACTION_STOP },
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )

        return NotificationCompat.Builder(this, CHANNEL_ID)
            // Use dedicated monochrome vector icon — adaptive mipmaps crash NotificationManager on some ROMs
            .setSmallIcon(R.drawable.ic_stat_oxide)
            .setContentTitle(title)
            .setContentText(ratesLine)
            .setStyle(NotificationCompat.BigTextStyle().bigText(bigText))
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setSilent(true)
            .setContentIntent(openIntent)
            .addAction(0, "Stop", stopIntent)
            .build()
    }

    private fun updateNotification(
        existingIntent: Intent? = null,
        isScreenOn: Boolean = true,
        isDoze: Boolean = false,
        knownCurrentMa: Int = -1
    ) {
        try {
            val mgr = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
            mgr.notify(
                NOTIFICATION_ID,
                buildNotification(existingIntent, isScreenOn, isDoze, knownCurrentMa)
            )
        } catch (e: Throwable) {
            Log.e(TAG, "Failed to update monitor notification", e)
        }
    }

    private fun resetSessionInMemory() {
        startedAtMs = System.currentTimeMillis()
        lastTickElapsedMs = SystemClock.elapsedRealtime()
        lastSampleElapsedMs = 0L
        lastAppUsageQueryMs = 0L
        cachedAppUsageJson = JSONArray()
        val (pct, uah, _) = readBatteryRaw()
        lastLevelPct = pct
        lastLevelInt = pct.roundToInt().coerceIn(0, 100)
        lastChargeUah = uah
        totalElapsedMs = 0L
        activeMs = 0L
        activeDrainPct = 0f
        activeDrainMah = 0f
        screenOffMs = 0L
        screenOffDrainPct = 0f
        screenOffDrainMah = 0f
        idleMs = 0L
        idleDrainPct = 0f
        idleDrainMah = 0f
        totalDrainPct = 0f
        totalDrainMah = 0f
        liveDrainRatePctHr = UNAVAILABLE_RATE
        rollingDrainPoints.clear()
        synchronized(fileLock) {
            while (samples.length() > 0) {
                samples.remove(0)
            }
        }
    }

    private fun loadSessionState() {
        try {
            val file = stateFile(this)
            if (!file.exists()) return
            val obj = JSONObject(file.readText())
            persistedRunningOnLoad = obj.optBoolean("is_running", false)
            startedAtMs = obj.optLong("started_at_ms", 0L)
            totalElapsedMs = obj.optLong("total_elapsed_ms", obj.optLong("total_elapsed_secs", 0L) * 1000L)
            activeMs = obj.optLong("active_ms", obj.optLong("active_secs", 0L) * 1000L)
            activeDrainPct = obj.optDouble("active_drain_pct", 0.0).toFloat()
            activeDrainMah = obj.optDouble("active_drain_mah", 0.0).toFloat()
            screenOffMs = obj.optLong("screen_off_ms", obj.optLong("screen_off_secs", 0L) * 1000L)
            screenOffDrainPct = obj.optDouble("screen_off_drain_pct", 0.0).toFloat()
            screenOffDrainMah = obj.optDouble("screen_off_drain_mah", 0.0).toFloat()
            idleMs = obj.optLong("idle_ms", obj.optLong("idle_secs", 0L) * 1000L)
            idleDrainPct = obj.optDouble("idle_drain_pct", 0.0).toFloat()
            idleDrainMah = obj.optDouble("idle_drain_mah", 0.0).toFloat()
            totalDrainPct = obj.optDouble("total_drain_pct", 0.0).toFloat()
            totalDrainMah = obj.optDouble("total_drain_mah", 0.0).toFloat()
            val savedRate = obj.optDouble("live_drain_rate_pct_hr", -1.0).toFloat()
            liveDrainRatePctHr = if (savedRate.isFinite() && savedRate >= 0f) savedRate else UNAVAILABLE_RATE
            lastLevelPct = obj.optDouble("last_level_pct", 0.0).toFloat()
            lastLevelInt = lastLevelPct.roundToInt().coerceIn(0, 100)
            lastChargeUah = obj.optInt("last_charge_uah", 0)
            val savedSamples = obj.optJSONArray("samples")
            if (savedSamples != null) {
                synchronized(fileLock) {
                    for (i in 0 until savedSamples.length()) {
                        samples.put(savedSamples.get(i))
                    }
                }
            }
        } catch (e: Throwable) {
            Log.e(TAG, "Failed to load monitor session state", e)
        }
    }

    private fun saveSessionState(running: Boolean) {
        try {
            val serialized = synchronized(fileLock) {
                val obj = JSONObject().apply {
                    put("is_running", running)
                    put("started_at_ms", startedAtMs)
                    put("total_elapsed_ms", totalElapsedMs)
                    put("active_ms", activeMs)
                    put("active_drain_pct", safeDouble(activeDrainPct))
                    put("active_drain_mah", safeDouble(activeDrainMah))
                    put("screen_off_ms", screenOffMs)
                    put("screen_off_drain_pct", safeDouble(screenOffDrainPct))
                    put("screen_off_drain_mah", safeDouble(screenOffDrainMah))
                    put("idle_ms", idleMs)
                    put("idle_drain_pct", safeDouble(idleDrainPct))
                    put("idle_drain_mah", safeDouble(idleDrainMah))
                    put("total_drain_pct", safeDouble(totalDrainPct))
                    put("total_drain_mah", safeDouble(totalDrainMah))
                    put("live_drain_rate_pct_hr", safeRateDouble(liveDrainRatePctHr))
                    put("last_level_pct", safeDouble(lastLevelPct))
                    put("last_charge_uah", lastChargeUah)
                    put("samples", samples)
                }
                obj.toString()
            }
            // Atomic write owned by :monitor process so UI reads never observe partial JSON
            synchronized(fileLock) {
                val target = stateFile(this)
                val tmp = File(filesDir, "$STATE_FILE.tmp")
                tmp.writeText(serialized)
                if (!tmp.renameTo(target)) {
                    Log.e(TAG, "Atomic rename failed for $STATE_FILE")
                    tmp.delete()
                }
            }
        } catch (e: Throwable) {
            Log.e(TAG, "Failed to save monitor session state", e)
        }
    }
}
