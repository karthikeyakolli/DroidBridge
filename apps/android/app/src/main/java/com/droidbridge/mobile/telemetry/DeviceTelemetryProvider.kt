package com.droidbridge.mobile.telemetry

import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.res.Configuration
import android.os.BatteryManager
import android.os.Build
import com.droidbridge.mobile.BuildConfig
import com.droidbridge.mobile.protocol.BatteryTelemetry
import com.droidbridge.mobile.protocol.DeviceTelemetrySnapshot

interface TelemetrySource {
    fun captureSnapshot(sessionStartedAtMs: Long, localEndpoint: String): DeviceTelemetrySnapshot
    fun deviceDisplayName(): String
}

class AndroidTelemetrySource(
    private val context: Context,
) : TelemetrySource {

    override fun deviceDisplayName(): String {
        val manufacturer = Build.MANUFACTURER.orEmpty().trim()
        val model = Build.MODEL.orEmpty().trim()
        return if (model.startsWith(manufacturer, ignoreCase = true) || manufacturer.isEmpty()) {
            model.ifEmpty { "Android Device" }
        } else {
            "$manufacturer $model"
        }
    }

    override fun captureSnapshot(
        sessionStartedAtMs: Long,
        localEndpoint: String,
    ): DeviceTelemetrySnapshot {
        val battery = readBattery()
        val orientation = readOrientation()

        return DeviceTelemetrySnapshot(
            deviceName = deviceDisplayName(),
            manufacturer = Build.MANUFACTURER ?: "Unknown",
            model = Build.MODEL ?: "Android",
            androidVersion = Build.VERSION.RELEASE ?: "Unknown",
            sdkInt = Build.VERSION.SDK_INT,
            companionVersion = BuildConfig.VERSION_NAME,
            battery = battery,
            orientation = orientation,
            sessionStartedAtMs = sessionStartedAtMs,
            localEndpoint = localEndpoint,
        )
    }

    private fun readBattery(): BatteryTelemetry {
        val intent = context.registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
        if (intent == null) {
            return BatteryTelemetry(
                levelPercent = 0,
                isCharging = false,
                chargeSource = "unknown",
                temperatureCelsius = null,
            )
        }
        val level = intent.getIntExtra(BatteryManager.EXTRA_LEVEL, -1)
        val scale = intent.getIntExtra(BatteryManager.EXTRA_SCALE, 100)
        val pct = if (level >= 0 && scale > 0) ((level * 100f) / scale).toInt() else 0

        val status = intent.getIntExtra(BatteryManager.EXTRA_STATUS, -1)
        val isCharging = status == BatteryManager.BATTERY_STATUS_CHARGING ||
            status == BatteryManager.BATTERY_STATUS_FULL

        val plugged = intent.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0)
        val source = when (plugged) {
            BatteryManager.BATTERY_PLUGGED_USB -> "usb"
            BatteryManager.BATTERY_PLUGGED_AC -> "ac"
            BatteryManager.BATTERY_PLUGGED_WIRELESS -> "wireless"
            else -> if (isCharging) "unknown" else "none"
        }

        val tempTenths = intent.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, -1)
        val tempC = if (tempTenths > 0) tempTenths / 10.0 else null

        return BatteryTelemetry(
            levelPercent = pct.coerceIn(0, 100),
            isCharging = isCharging,
            chargeSource = source,
            temperatureCelsius = tempC,
        )
    }

    private fun readOrientation(): String {
        return when (context.resources.configuration.orientation) {
            Configuration.ORIENTATION_PORTRAIT -> "portrait"
            Configuration.ORIENTATION_LANDSCAPE -> "landscape"
            else -> "unknown"
        }
    }
}
