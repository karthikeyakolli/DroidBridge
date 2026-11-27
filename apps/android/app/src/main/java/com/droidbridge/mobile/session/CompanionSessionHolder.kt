package com.droidbridge.mobile.session

import android.content.Context
import com.droidbridge.mobile.telemetry.AndroidTelemetrySource

/**
 * Application-scoped singleton holder so Activity recreation on screen rotation
 * preserves the listening ServerSocket on 127.0.0.1:38271 without orphaned ports.
 */
object CompanionSessionHolder {
    @Volatile
    private var instance: CompanionSessionManager? = null

    fun get(context: Context): CompanionSessionManager {
        return instance ?: synchronized(this) {
            instance ?: CompanionSessionManager(
                AndroidTelemetrySource(context.applicationContext),
            ).also { instance = it }
        }
    }
}
