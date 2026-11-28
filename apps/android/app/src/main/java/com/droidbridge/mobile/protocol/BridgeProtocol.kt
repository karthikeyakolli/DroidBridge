package com.droidbridge.mobile.protocol

import org.json.JSONObject

object ProtocolConstants {
    const val PROTOCOL_VERSION = "1.0"
    const val DEFAULT_COMPANION_PORT = 38271
    const val PAIRING_CODE_LENGTH = 6
    const val PAIRING_CODE_TTL_SECONDS = 180L
    const val MAX_AUTH_ATTEMPTS = 5
    const val MAX_MESSAGE_BYTES = 65_536
}

enum class MessageType(val wireName: String) {
    HELLO("HELLO"),
    AUTH_REQUEST("AUTH_REQUEST"),
    AUTH_SUCCESS("AUTH_SUCCESS"),
    GET_DEVICE_STATUS("GET_DEVICE_STATUS"),
    DEVICE_STATUS("DEVICE_STATUS"),
    SESSION_SYNC("SESSION_SYNC"),
    PING("PING"),
    PONG("PONG"),
    POLL_CONTROLLER_EVENTS("POLL_CONTROLLER_EVENTS"),
    CONTROLLER_EVENTS("CONTROLLER_EVENTS"),
    DISCONNECT("DISCONNECT"),
    ERROR("ERROR");

    companion object {
        fun fromWire(value: String): MessageType? = entries.firstOrNull { it.wireName == value }
    }
}

enum class ProtocolErrorCode(val wireName: String) {
    UNSUPPORTED_VERSION("UNSUPPORTED_VERSION"),
    INVALID_MESSAGE("INVALID_MESSAGE"),
    AUTH_REQUIRED("AUTH_REQUIRED"),
    AUTH_FAILED("AUTH_FAILED"),
    AUTH_EXPIRED("AUTH_EXPIRED"),
    AUTH_LOCKED("AUTH_LOCKED"),
    SESSION_NOT_ACTIVE("SESSION_NOT_ACTIVE"),
    INTERNAL_ERROR("INTERNAL_ERROR"),
}

data class ProtocolFrame(
    val version: String,
    val type: MessageType,
    val requestId: String,
    val timestampMs: Long,
    val payload: JSONObject,
)

data class BatteryTelemetry(
    val levelPercent: Int,
    val isCharging: Boolean,
    val chargeSource: String,
    val temperatureCelsius: Double?,
)

data class DeviceTelemetrySnapshot(
    val deviceName: String,
    val manufacturer: String,
    val model: String,
    val androidVersion: String,
    val sdkInt: Int,
    val companionVersion: String,
    val battery: BatteryTelemetry,
    val orientation: String,
    val sessionStartedAtMs: Long,
    val localEndpoint: String,
)

class ProtocolException(
    val code: ProtocolErrorCode,
    override val message: String,
    val retryable: Boolean = false,
) : Exception(message)

object BridgeProtocolCodec {
    fun isCompatibleVersion(version: String): Boolean {
        val major = version.substringBefore('.', missingDelimiterValue = "")
        val expectedMajor = ProtocolConstants.PROTOCOL_VERSION.substringBefore('.')
        return major.isNotEmpty() && major == expectedMajor
    }

    fun decodeLine(rawLine: String): ProtocolFrame {
        val trimmed = rawLine.trim()
        if (trimmed.isEmpty()) {
            throw ProtocolException(ProtocolErrorCode.INVALID_MESSAGE, "Empty protocol frame")
        }
        val byteLen = trimmed.toByteArray(Charsets.UTF_8).size
        if (byteLen > ProtocolConstants.MAX_MESSAGE_BYTES) {
            throw ProtocolException(
                ProtocolErrorCode.INVALID_MESSAGE,
                "Protocol frame exceeds ${ProtocolConstants.MAX_MESSAGE_BYTES} bytes",
            )
        }

        val json = try {
            JSONObject(trimmed)
        } catch (ex: Exception) {
            throw ProtocolException(
                ProtocolErrorCode.INVALID_MESSAGE,
                "Malformed JSON frame: ${ex.message}",
            )
        }

        val version = json.optString("version", "")
        if (version.isEmpty()) {
            throw ProtocolException(ProtocolErrorCode.INVALID_MESSAGE, "Missing protocol version")
        }
        if (!isCompatibleVersion(version)) {
            throw ProtocolException(
                ProtocolErrorCode.UNSUPPORTED_VERSION,
                "Unsupported protocol version: $version",
            )
        }

        val typeRaw = json.optString("type", "")
        val type = MessageType.fromWire(typeRaw)
            ?: throw ProtocolException(
                ProtocolErrorCode.INVALID_MESSAGE,
                "Unknown message type: $typeRaw",
            )

        val requestId = json.optString("requestId", "")
        if (requestId.isEmpty()) {
            throw ProtocolException(ProtocolErrorCode.INVALID_MESSAGE, "Missing requestId")
        }

        if (!json.has("timestampMs")) {
            throw ProtocolException(ProtocolErrorCode.INVALID_MESSAGE, "Missing timestampMs")
        }
        val timestampMs = json.optLong("timestampMs", 0L)
        val payload = json.optJSONObject("payload")
            ?: throw ProtocolException(ProtocolErrorCode.INVALID_MESSAGE, "Missing payload object")

        return ProtocolFrame(
            version = version,
            type = type,
            requestId = requestId,
            timestampMs = timestampMs,
            payload = payload,
        )
    }

    fun encodeFrame(
        type: MessageType,
        requestId: String,
        payload: JSONObject,
        timestampMs: Long = System.currentTimeMillis(),
    ): String {
        val root = JSONObject()
            .put("version", ProtocolConstants.PROTOCOL_VERSION)
            .put("type", type.wireName)
            .put("requestId", requestId)
            .put("timestampMs", timestampMs)
            .put("payload", payload)
        return root.toString() + "\n"
    }

    fun encodeError(
        requestId: String,
        code: ProtocolErrorCode,
        message: String,
        retryable: Boolean,
        remainingAttempts: Int? = null,
    ): String {
        val payload = JSONObject()
            .put("code", code.wireName)
            .put("message", message)
            .put("retryable", retryable)
        if (remainingAttempts != null) {
            payload.put("remainingAttempts", remainingAttempts)
        }
        return encodeFrame(MessageType.ERROR, requestId, payload)
    }

    fun encodeDeviceStatus(
        requestId: String,
        snapshot: DeviceTelemetrySnapshot,
    ): String {
        val batteryJson = JSONObject()
            .put("levelPercent", snapshot.battery.levelPercent)
            .put("isCharging", snapshot.battery.isCharging)
            .put("chargeSource", snapshot.battery.chargeSource)
            .put("temperatureCelsius", snapshot.battery.temperatureCelsius ?: JSONObject.NULL)

        val payload = JSONObject()
            .put("deviceName", snapshot.deviceName)
            .put("manufacturer", snapshot.manufacturer)
            .put("model", snapshot.model)
            .put("androidVersion", snapshot.androidVersion)
            .put("sdkInt", snapshot.sdkInt)
            .put("companionVersion", snapshot.companionVersion)
            .put("battery", batteryJson)
            .put("orientation", snapshot.orientation)
            .put("sessionStartedAtMs", snapshot.sessionStartedAtMs)
            .put("localEndpoint", snapshot.localEndpoint)

        return encodeFrame(MessageType.DEVICE_STATUS, requestId, payload)
    }
}
