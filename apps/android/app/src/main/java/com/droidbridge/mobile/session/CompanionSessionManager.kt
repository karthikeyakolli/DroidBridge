package com.droidbridge.mobile.session

import com.droidbridge.mobile.BuildConfig
import com.droidbridge.mobile.protocol.BridgeProtocolCodec
import com.droidbridge.mobile.protocol.DeviceTelemetrySnapshot
import com.droidbridge.mobile.protocol.MessageType
import com.droidbridge.mobile.protocol.ProtocolConstants
import com.droidbridge.mobile.protocol.ProtocolErrorCode
import com.droidbridge.mobile.protocol.ProtocolException
import com.droidbridge.mobile.telemetry.TelemetrySource
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import org.json.JSONObject
import java.io.BufferedReader
import java.io.BufferedWriter
import java.io.InputStreamReader
import java.io.OutputStreamWriter
import java.net.Inet4Address
import java.net.InetAddress
import java.net.NetworkInterface
import java.net.ServerSocket
import java.net.Socket
import java.security.MessageDigest
import java.security.SecureRandom
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.ConcurrentLinkedQueue

enum class CompanionSessionStatus {
    IDLE,
    LISTENING,
    CONNECTED,
    LOCKED,
    ERROR,
}

data class CompanionUiState(
    val status: CompanionSessionStatus = CompanionSessionStatus.IDLE,
    val port: Int = ProtocolConstants.DEFAULT_COMPANION_PORT,
    val sessionId: String? = null,
    val pairingCode: String? = null,
    val codeExpiresAtMs: Long? = null,
    val remainingSeconds: Long = 0L,
    val remainingAuthAttempts: Int = ProtocolConstants.MAX_AUTH_ATTEMPTS,
    val failedAuthAttempts: Int = 0,
    val connectedPcName: String? = null,
    val transportMode: String = "usb-adb",
    val mirrorActive: Boolean = false,
    val controlActive: Boolean = false,
    val localWifiIp: String? = null,
    val supportsNativeWirelessDebugging: Boolean = android.os.Build.VERSION.SDK_INT >= 30,
    val sessionStartedAtMs: Long? = null,
    val latestTelemetry: DeviceTelemetrySnapshot? = null,
    val activeClientCount: Int = 0,
    val lastError: String? = null,
    val eventLog: List<String> = emptyList(),
)

class CompanionSessionManager(
    private val telemetrySource: TelemetrySource,
) {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val random = SecureRandom()

    private val _uiState = MutableStateFlow(
        CompanionUiState(
            localWifiIp = readLocalWifiIpv4(),
            latestTelemetry = telemetrySource.captureSnapshot(
                sessionStartedAtMs = 0L,
                localEndpoint = "127.0.0.1:${ProtocolConstants.DEFAULT_COMPANION_PORT}",
            ),
        ),
    )
    val uiState: StateFlow<CompanionUiState> = _uiState.asStateFlow()

    @Volatile
    private var serverSocket: ServerSocket? = null

    @Volatile
    private var activeClientSocket: Socket? = null

    private var acceptJob: Job? = null
    private var countdownJob: Job? = null
    private val controllerDevices = ConcurrentHashMap<String, JSONObject>()
    private val controllerEventQueue = ConcurrentLinkedQueue<JSONObject>()

    fun registerControllerDevice(deviceJson: JSONObject) {
        val devId = deviceJson.optString("deviceId", "")
        if (devId.isNotEmpty()) {
            controllerDevices[devId] = deviceJson
        }
    }

    fun disconnectControllerDevice(deviceId: String) {
        controllerDevices[deviceId]?.let { existing ->
            val updated = JSONObject(existing.toString()).put("state", "disconnected")
            controllerDevices[deviceId] = updated
        }
        val stateEvent = JSONObject()
            .put("eventId", JSONObject.NULL)
            .put("deviceId", deviceId)
            .put("source", "android_gamepad")
            .put("timestampMs", System.currentTimeMillis())
            .put("payload", JSONObject().put("type", "device_state").put("state", "disconnected"))
        enqueueControllerEvent(stateEvent)
    }

    fun enqueueControllerEvent(eventJson: JSONObject) {
        while (controllerEventQueue.size >= 256) {
            controllerEventQueue.poll()
        }
        controllerEventQueue.offer(eventJson)
    }

    fun refreshTelemetry() {
        val current = _uiState.value
        val snapshot = telemetrySource.captureSnapshot(
            sessionStartedAtMs = current.sessionStartedAtMs ?: 0L,
            localEndpoint = "127.0.0.1:${current.port}",
        )
        _uiState.update {
            it.copy(
                localWifiIp = readLocalWifiIpv4(),
                latestTelemetry = snapshot,
            )
        }
    }

    fun updatePort(newPort: Int) {
        if (newPort !in 1024..65535) return
        if (_uiState.value.status != CompanionSessionStatus.IDLE &&
            _uiState.value.status != CompanionSessionStatus.ERROR
        ) {
            return
        }
        _uiState.update {
            it.copy(port = newPort, lastError = null)
        }
        refreshTelemetry()
    }

    fun startSessionIfIdle() {
        val current = _uiState.value.status
        if (current == CompanionSessionStatus.IDLE || current == CompanionSessionStatus.ERROR) {
            startSession()
        } else {
            refreshTelemetry()
        }
    }

    fun startSession() {
        stopSessionInternal(reason = null)

        val port = _uiState.value.port
        val sessionId = UUID.randomUUID().toString()
        val now = System.currentTimeMillis()
        val code = generatePairingCode()
        val expiresAt = now + ProtocolConstants.PAIRING_CODE_TTL_SECONDS * 1000L

        try {
            val loopback = InetAddress.getByName("127.0.0.1")
            val socket = ServerSocket(port, 4, loopback)
            serverSocket = socket

            val snapshot = telemetrySource.captureSnapshot(now, "127.0.0.1:$port")
            _uiState.update {
                it.copy(
                    status = CompanionSessionStatus.LISTENING,
                    sessionId = sessionId,
                    pairingCode = code,
                    codeExpiresAtMs = expiresAt,
                    remainingSeconds = ProtocolConstants.PAIRING_CODE_TTL_SECONDS,
                    remainingAuthAttempts = ProtocolConstants.MAX_AUTH_ATTEMPTS,
                    failedAuthAttempts = 0,
                    connectedPcName = null,
                    sessionStartedAtMs = now,
                    latestTelemetry = snapshot,
                    activeClientCount = 0,
                    lastError = null,
                    eventLog = appendLog(it.eventLog, "Listening on 127.0.0.1:$port (Session ${sessionId.take(8)})"),
                )
            }

            startCountdownTimer()
            acceptJob = scope.launch {
                acceptLoop(socket, sessionId)
            }
        } catch (ex: Exception) {
            _uiState.update {
                it.copy(
                    status = CompanionSessionStatus.ERROR,
                    pairingCode = null,
                    lastError = "Failed to bind 127.0.0.1:$port: ${ex.message}",
                    eventLog = appendLog(it.eventLog, "Bind error: ${ex.message}"),
                )
            }
        }
    }

    fun regeneratePairingCode() {
        val state = _uiState.value
        if (state.status == CompanionSessionStatus.IDLE) return

        val now = System.currentTimeMillis()
        val code = generatePairingCode()
        val expiresAt = now + ProtocolConstants.PAIRING_CODE_TTL_SECONDS * 1000L

        _uiState.update {
            it.copy(
                status = if (it.connectedPcName != null) {
                    CompanionSessionStatus.CONNECTED
                } else {
                    CompanionSessionStatus.LISTENING
                },
                pairingCode = code,
                codeExpiresAtMs = expiresAt,
                remainingSeconds = ProtocolConstants.PAIRING_CODE_TTL_SECONDS,
                remainingAuthAttempts = ProtocolConstants.MAX_AUTH_ATTEMPTS,
                failedAuthAttempts = 0,
                lastError = null,
                eventLog = appendLog(it.eventLog, "Generated fresh pairing code"),
            )
        }
    }

    fun stopSession() {
        stopSessionInternal(reason = "Session stopped on Android")
    }

    private fun stopSessionInternal(reason: String?) {
        acceptJob?.cancel()
        acceptJob = null
        countdownJob?.cancel()
        countdownJob = null

        try {
            activeClientSocket?.close()
        } catch (_: Exception) {
        }
        activeClientSocket = null

        try {
            serverSocket?.close()
        } catch (_: Exception) {
        }
        serverSocket = null

        _uiState.update {
            val nextLog = if (reason != null) appendLog(it.eventLog, reason) else it.eventLog
            it.copy(
                status = CompanionSessionStatus.IDLE,
                sessionId = null,
                pairingCode = null,
                codeExpiresAtMs = null,
                remainingSeconds = 0L,
                remainingAuthAttempts = ProtocolConstants.MAX_AUTH_ATTEMPTS,
                failedAuthAttempts = 0,
                connectedPcName = null,
                transportMode = "usb-adb",
                mirrorActive = false,
                controlActive = false,
                sessionStartedAtMs = null,
                activeClientCount = 0,
                lastError = null,
                eventLog = nextLog,
            )
        }
    }

    private fun startCountdownTimer() {
        countdownJob?.cancel()
        countdownJob = scope.launch {
            while (isActive) {
                val expiresAt = _uiState.value.codeExpiresAtMs ?: break
                val remaining = ((expiresAt - System.currentTimeMillis()) / 1000L).coerceAtLeast(0L)
                _uiState.update { it.copy(remainingSeconds = remaining) }
                if (remaining == 0L) {
                    break
                }
                delay(1000L)
            }
        }
    }

    private suspend fun acceptLoop(server: ServerSocket, sessionId: String) {
        while (!server.isClosed) {
            val client = try {
                server.accept()
            } catch (_: Exception) {
                break
            }

            try {
                activeClientSocket?.close()
            } catch (_: Exception) {
            }
            activeClientSocket = client
            _uiState.update {
                it.copy(
                    activeClientCount = 1,
                    eventLog = appendLog(it.eventLog, "Desktop TCP client connected"),
                )
            }

            handleClient(client, sessionId)
        }
    }

    private fun handleClient(client: Socket, sessionId: String) {
        var authenticated = false
        try {
            client.soTimeout = 0
            client.keepAlive = true
            client.tcpNoDelay = true
            val reader = BufferedReader(InputStreamReader(client.getInputStream(), Charsets.UTF_8))
            val writer = BufferedWriter(OutputStreamWriter(client.getOutputStream(), Charsets.UTF_8))

            while (!client.isClosed) {
                val line = reader.readLine() ?: break
                if (line.isBlank()) continue

                val frame = try {
                    BridgeProtocolCodec.decodeLine(line)
                } catch (ex: ProtocolException) {
                    writeLine(
                        writer,
                        BridgeProtocolCodec.encodeError(
                            requestId = "unknown",
                            code = ex.code,
                            message = ex.message,
                            retryable = ex.retryable,
                        ),
                    )
                    continue
                }

                when (frame.type) {
                    MessageType.HELLO -> {
                        val state = _uiState.value
                        val payload = JSONObject()
                            .put("deviceName", telemetrySource.deviceDisplayName())
                            .put("companionVersion", BuildConfig.VERSION_NAME)
                            .put("protocolVersion", ProtocolConstants.PROTOCOL_VERSION)
                            .put("requiresAuth", true)
                            .put("sessionId", sessionId)
                            .put("codeExpiresAtMs", state.codeExpiresAtMs ?: 0L)
                            .put("maxAuthAttempts", ProtocolConstants.MAX_AUTH_ATTEMPTS)
                        writeLine(writer, BridgeProtocolCodec.encodeFrame(MessageType.HELLO, frame.requestId, payload))
                        logEvent("HELLO handshake completed")
                    }

                    MessageType.AUTH_REQUEST -> {
                        val submittedCode = frame.payload.optString("pairingCode", "").trim()
                        val clientName = frame.payload.optString("clientName", "DroidBridge Desktop")
                        val state = _uiState.value
                        val activeCode = state.pairingCode
                        val expiresAt = state.codeExpiresAtMs ?: 0L

                        if (activeCode == null || System.currentTimeMillis() > expiresAt) {
                            writeLine(
                                writer,
                                BridgeProtocolCodec.encodeError(
                                    requestId = frame.requestId,
                                    code = ProtocolErrorCode.AUTH_EXPIRED,
                                    message = "Pairing code expired. Regenerate the code on Android.",
                                    retryable = false,
                                ),
                            )
                            logEvent("Rejected expired pairing attempt")
                            continue
                        }

                        if (state.failedAuthAttempts >= ProtocolConstants.MAX_AUTH_ATTEMPTS) {
                            writeLine(
                                writer,
                                BridgeProtocolCodec.encodeError(
                                    requestId = frame.requestId,
                                    code = ProtocolErrorCode.AUTH_LOCKED,
                                    message = "Maximum pairing attempts exceeded.",
                                    retryable = false,
                                    remainingAttempts = 0,
                                ),
                            )
                            continue
                        }

                        if (!constantTimeEquals(submittedCode, activeCode)) {
                            val nextFailed = state.failedAuthAttempts + 1
                            val remaining = (ProtocolConstants.MAX_AUTH_ATTEMPTS - nextFailed).coerceAtLeast(0)
                            val locked = remaining == 0
                            _uiState.update {
                                it.copy(
                                    status = if (locked) CompanionSessionStatus.LOCKED else it.status,
                                    failedAuthAttempts = nextFailed,
                                    remainingAuthAttempts = remaining,
                                    eventLog = appendLog(
                                        it.eventLog,
                                        if (locked) "Session locked after failed auth attempts"
                                        else "Invalid pairing code ($remaining attempts left)",
                                    ),
                                )
                            }
                            writeLine(
                                writer,
                                BridgeProtocolCodec.encodeError(
                                    requestId = frame.requestId,
                                    code = if (locked) ProtocolErrorCode.AUTH_LOCKED else ProtocolErrorCode.AUTH_FAILED,
                                    message = if (locked) {
                                        "Too many failed attempts. Regenerate pairing code on Android."
                                    } else {
                                        "Invalid pairing code ($remaining attempts remaining)."
                                    },
                                    retryable = !locked,
                                    remainingAttempts = remaining,
                                ),
                            )
                            continue
                        }

                        authenticated = true
                        val authTime = System.currentTimeMillis()
                        val transport = frame.payload.optString("transport", "usb-adb")
                            .ifBlank { "usb-adb" }
                        _uiState.update {
                            it.copy(
                                status = CompanionSessionStatus.CONNECTED,
                                connectedPcName = clientName,
                                transportMode = transport,
                                lastError = null,
                                eventLog = appendLog(it.eventLog, "Authenticated desktop ($transport): $clientName"),
                            )
                        }
                        val payload = JSONObject()
                            .put("sessionId", sessionId)
                            .put("authenticatedAtMs", authTime)
                            .put("deviceName", telemetrySource.deviceDisplayName())
                        writeLine(
                            writer,
                            BridgeProtocolCodec.encodeFrame(MessageType.AUTH_SUCCESS, frame.requestId, payload),
                        )
                    }

                    MessageType.GET_DEVICE_STATUS -> {
                        if (!authenticated) {
                            writeLine(
                                writer,
                                BridgeProtocolCodec.encodeError(
                                    requestId = frame.requestId,
                                    code = ProtocolErrorCode.AUTH_REQUIRED,
                                    message = "Authenticate before requesting device status.",
                                    retryable = true,
                                ),
                            )
                            continue
                        }
                        val state = _uiState.value
                        val snapshot = telemetrySource.captureSnapshot(
                            sessionStartedAtMs = state.sessionStartedAtMs ?: System.currentTimeMillis(),
                            localEndpoint = "127.0.0.1:${state.port}",
                        )
                        _uiState.update { it.copy(latestTelemetry = snapshot) }
                        writeLine(
                            writer,
                            BridgeProtocolCodec.encodeDeviceStatus(frame.requestId, snapshot),
                        )
                    }

                    MessageType.SESSION_SYNC -> {
                        if (!authenticated) continue
                        val transport = frame.payload.optString("transport", "usb-adb")
                            .ifBlank { "usb-adb" }
                        val mirrorActive = frame.payload.optBoolean("mirrorActive", false)
                        val controlActive = frame.payload.optBoolean("controlActive", false)
                        _uiState.update {
                            it.copy(
                                transportMode = transport,
                                mirrorActive = mirrorActive,
                                controlActive = controlActive,
                                eventLog = appendLog(
                                    it.eventLog,
                                    "Session sync: $transport · mirror=$mirrorActive · control=$controlActive",
                                ),
                            )
                        }
                    }

                    MessageType.PING -> {
                        val sentAtMs = frame.payload.optLong("sentAtMs", System.currentTimeMillis())
                        val payload = JSONObject()
                            .put("sentAtMs", sentAtMs)
                            .put("receivedAtMs", System.currentTimeMillis())
                        writeLine(
                            writer,
                            BridgeProtocolCodec.encodeFrame(MessageType.PONG, frame.requestId, payload),
                        )
                    }

                    MessageType.POLL_CONTROLLER_EVENTS -> {
                        if (!authenticated) {
                            writeLine(
                                writer,
                                BridgeProtocolCodec.encodeError(
                                    requestId = frame.requestId,
                                    code = ProtocolErrorCode.AUTH_REQUIRED,
                                    message = "Authenticate before polling controller events.",
                                    retryable = false,
                                ),
                            )
                            continue
                        }
                        val maxEvents = frame.payload.optInt("maxEvents", 64).coerceIn(1, 256)
                        val devicesArr = org.json.JSONArray()
                        for (dev in controllerDevices.values) {
                            devicesArr.put(dev)
                        }
                        val eventsArr = org.json.JSONArray()
                        var count = 0
                        while (count < maxEvents) {
                            val ev = controllerEventQueue.poll() ?: break
                            eventsArr.put(ev)
                            count++
                        }
                        val respPayload = JSONObject()
                            .put("devices", devicesArr)
                            .put("events", eventsArr)
                        writeLine(
                            writer,
                            BridgeProtocolCodec.encodeFrame(
                                MessageType.CONTROLLER_EVENTS,
                                frame.requestId,
                                respPayload,
                            ),
                        )
                    }

                    MessageType.DISCONNECT -> {
                        logEvent("Desktop requested disconnect")
                        stopSessionInternal("Session terminated by desktop")
                        break
                    }

                    else -> {
                        writeLine(
                            writer,
                            BridgeProtocolCodec.encodeError(
                                requestId = frame.requestId,
                                code = ProtocolErrorCode.INVALID_MESSAGE,
                                message = "Unsupported message type: ${frame.type.wireName}",
                                retryable = false,
                            ),
                        )
                    }
                }
            }
        } catch (_: Exception) {
        } finally {
            try {
                client.close()
            } catch (_: Exception) {
            }
            if (activeClientSocket === client) {
                activeClientSocket = null
                val stillListening = serverSocket?.let { !it.isClosed } == true
                _uiState.update {
                    it.copy(
                        activeClientCount = 0,
                        status = if (it.status == CompanionSessionStatus.CONNECTED && stillListening) {
                            CompanionSessionStatus.LISTENING
                        } else {
                            it.status
                        },
                        connectedPcName = if (it.status == CompanionSessionStatus.CONNECTED) null else it.connectedPcName,
                    )
                }
            }
        }
    }

    private fun writeLine(writer: BufferedWriter, line: String) {
        writer.write(line)
        writer.flush()
    }

    private fun generatePairingCode(): String {
        val value = random.nextInt(900_000) + 100_000
        return value.toString()
    }

    private fun constantTimeEquals(a: String, b: String): Boolean {
        return MessageDigest.isEqual(a.toByteArray(Charsets.UTF_8), b.toByteArray(Charsets.UTF_8))
    }

    private fun logEvent(message: String) {
        _uiState.update { it.copy(eventLog = appendLog(it.eventLog, message)) }
    }

    private fun appendLog(existing: List<String>, message: String): List<String> {
        return (existing + message).takeLast(25)
    }

    private fun readLocalWifiIpv4(): String? {
        return try {
            val interfaces = NetworkInterface.getNetworkInterfaces() ?: return null
            while (interfaces.hasMoreElements()) {
                val iface = interfaces.nextElement()
                if (!iface.isUp || iface.isLoopback) continue
                val addrs = iface.inetAddresses
                while (addrs.hasMoreElements()) {
                    val addr = addrs.nextElement()
                    if (addr is Inet4Address && !addr.isLoopbackAddress) {
                        return addr.hostAddress
                    }
                }
            }
            null
        } catch (_: Exception) {
            null
        }
    }
}
