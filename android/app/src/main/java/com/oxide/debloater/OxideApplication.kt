package com.oxide.debloater

import android.app.ActivityManager
import android.app.Application
import android.os.Build
import android.os.Process
import android.util.Log

/**
 * Lightweight Application subclass strictly for StartupTrace diagnostics.
 * Intentionally does NOT load native libraries (`liboxide_app.so`) or hold locks/singletons
 * so the `:monitor` process stays pure Kotlin with zero Rust/GLES overhead.
 */
class OxideApplication : Application() {
    override fun onCreate() {
        super.onCreate()
        val proc = currentProcessName()
        Log.i("StartupTrace", "Application.onCreate process=$proc pid=${Process.myPid()}")
    }

    private fun currentProcessName(): String {
        return try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                getProcessName() ?: packageName
            } else {
                val pid = Process.myPid()
                val am = getSystemService(ACTIVITY_SERVICE) as? ActivityManager
                am?.runningAppProcesses?.firstOrNull { it.pid == pid }?.processName ?: packageName
            }
        } catch (_: Throwable) {
            packageName
        }
    }
}
