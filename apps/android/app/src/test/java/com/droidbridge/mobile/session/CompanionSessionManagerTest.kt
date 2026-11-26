package com.droidbridge.mobile.session

import com.droidbridge.mobile.protocol.BatteryTelemetry
import com.droidbridge.mobile.protocol.BridgeProtocolCodec
import com.droidbridge.mobile.protocol.DeviceTelemetrySnapshot
import com.droidbridge.mobile.protocol.MessageType
import com.droidbridge.mobile.telemetry.TelemetrySource
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test
import java.io.BufferedReader
import java.io.BufferedWriter
import java.io.InputStreamReader
import java.io.OutputStreamWriter
import java.net.Socket

private class FakeTelemetrySource : TelemetrySource {
    override fun deviceDisplayName(): String = "Test Pixel"

    override fun captureSnapshot(
        sessionStartedAtMs: Long,
        localEndpoint: String,
    ): DeviceTelemetrySnapshot {
        return DeviceTelemetrySnapshot(
            deviceName = "Test Pixel",
            manufacturer = "Google",
            model = "Pixel 8",
            androidVersion = "15",
            sdkInt = 35,
            companionVersion = "0.1.0",
            battery = BatteryTelemetry(
                levelPercent = 77,
                isCharging = true,
                chargeSource = "usb",
                temperatureCelsius = 30.5,
            ),
            orientation = "portrait",
            sessionStartedAtMs = sessionStartedAtMs,
            localEndpoint = localEndpoint,
        )
    }
}

class CompanionSessionManagerTest {
    @Test
    fun authenticatesPairingCodeReturnsStatusAndCleansUpOnDisconnect() {
        val manager = CompanionSessionManager(FakeTelemetrySource())
        manager.updatePort(38991)
        manager.startSession()

        val startedState = manager.uiState.value
        assertEquals(CompanionSessionStatus.LISTENING, startedState.status)
        val pairingCode = startedState.pairingCode
        assertNotNull(pairingCode)

        val socket = Socket("127.0.0.1", 38991)
        try {
            val writer = BufferedWriter(OutputStreamWriter(socket.getOutputStream(), Charsets.UTF_8))
            val reader = BufferedReader(InputStreamReader(socket.getInputStream(), Charsets.UTF_8))

            writer.write(
                BridgeProtocolCodec.encodeFrame(
                    MessageType.HELLO,
                    "r1",
                    JSONObject().put("clientName", "Desktop Test"),
                ),
            )
            writer.flush()
            val helloResp = BridgeProtocolCodec.decodeLine(reader.readLine())
            assertEquals(MessageType.HELLO, helloResp.type)

            // Reject invalid pairing code
            writer.write(
                BridgeProtocolCodec.encodeFrame(
                    MessageType.AUTH_REQUEST,
                    "r2",
                    JSONObject().put("pairingCode", "000000").put("clientName", "Desktop Test"),
                ),
            )
            writer.flush()
            val badResp = BridgeProtocolCodec.decodeLine(reader.readLine())
            assertEquals(MessageType.ERROR, badResp.type)
            assertEquals("AUTH_FAILED", badResp.payload.getString("code"))

            // Accept valid pairing code
            writer.write(
                BridgeProtocolCodec.encodeFrame(
                    MessageType.AUTH_REQUEST,
                    "r3",
                    JSONObject().put("pairingCode", pairingCode!!).put("clientName", "Desktop Test"),
                ),
            )
            writer.flush()
            val okResp = BridgeProtocolCodec.decodeLine(reader.readLine())
            assertEquals(MessageType.AUTH_SUCCESS, okResp.type)

            // Query device status
            writer.write(
                BridgeProtocolCodec.encodeFrame(
                    MessageType.GET_DEVICE_STATUS,
                    "r4",
                    JSONObject().put("includeBattery", true).put("includeOrientation", true),
                ),
            )
            writer.flush()
            val statusResp = BridgeProtocolCodec.decodeLine(reader.readLine())
            assertEquals(MessageType.DEVICE_STATUS, statusResp.type)
            assertEquals("Pixel 8", statusResp.payload.getString("model"))

            // Disconnect terminates session
            writer.write(
                BridgeProtocolCodec.encodeFrame(
                    MessageType.DISCONNECT,
                    "r5",
                    JSONObject().put("reason", "test_done"),
                ),
            )
            writer.flush()
            Thread.sleep(150)

            assertEquals(CompanionSessionStatus.IDLE, manager.uiState.value.status)
            assertNull(manager.uiState.value.pairingCode)
        } finally {
            socket.close()
            manager.stopSession()
        }
    }

    @Test
    fun revertsToListeningOnUnexpectedDropAndSupportsReconnection() {
        val manager = CompanionSessionManager(FakeTelemetrySource())
        manager.updatePort(38992)
        manager.startSession()
        val pairingCode = manager.uiState.value.pairingCode!!

        val sock1 = Socket("127.0.0.1", 38992)
        try {
            val w1 = BufferedWriter(OutputStreamWriter(sock1.getOutputStream(), Charsets.UTF_8))
            val r1 = BufferedReader(InputStreamReader(sock1.getInputStream(), Charsets.UTF_8))
            w1.write(
                BridgeProtocolCodec.encodeFrame(
                    MessageType.AUTH_REQUEST,
                    "a1",
                    JSONObject().put("pairingCode", pairingCode).put("clientName", "Desktop 1"),
                ),
            )
            w1.flush()
            assertEquals(MessageType.AUTH_SUCCESS, BridgeProtocolCodec.decodeLine(r1.readLine()).type)
            assertEquals(CompanionSessionStatus.CONNECTED, manager.uiState.value.status)
        } finally {
            sock1.close()
        }

        Thread.sleep(150)
        assertEquals(CompanionSessionStatus.LISTENING, manager.uiState.value.status)
        assertNull(manager.uiState.value.connectedPcName)

        // Reconnect without restarting listener
        val sock2 = Socket("127.0.0.1", 38992)
        try {
            val w2 = BufferedWriter(OutputStreamWriter(sock2.getOutputStream(), Charsets.UTF_8))
            val r2 = BufferedReader(InputStreamReader(sock2.getInputStream(), Charsets.UTF_8))
            w2.write(
                BridgeProtocolCodec.encodeFrame(
                    MessageType.AUTH_REQUEST,
                    "a2",
                    JSONObject().put("pairingCode", pairingCode).put("clientName", "Desktop 2"),
                ),
            )
            w2.flush()
            assertEquals(MessageType.AUTH_SUCCESS, BridgeProtocolCodec.decodeLine(r2.readLine()).type)
            assertEquals("Desktop 2", manager.uiState.value.connectedPcName)
        } finally {
            sock2.close()
            manager.stopSession()
        }
    }

    @Test
    fun tracksWirelessTransportAndSessionSyncFlags() {
        val manager = CompanionSessionManager(FakeTelemetrySource())
        manager.updatePort(38993)
        manager.startSession()
        val pairingCode = manager.uiState.value.pairingCode!!

        val sock = Socket("127.0.0.1", 38993)
        try {
            val writer = BufferedWriter(OutputStreamWriter(sock.getOutputStream(), Charsets.UTF_8))
            val reader = BufferedReader(InputStreamReader(sock.getInputStream(), Charsets.UTF_8))

            writer.write(
                BridgeProtocolCodec.encodeFrame(
                    MessageType.AUTH_REQUEST,
                    "w1",
                    JSONObject()
                        .put("pairingCode", pairingCode)
                        .put("clientName", "Desktop WiFi")
                        .put("transport", "wifi-adb"),
                ),
            )
            writer.flush()
            assertEquals(MessageType.AUTH_SUCCESS, BridgeProtocolCodec.decodeLine(reader.readLine()).type)
            assertEquals("wifi-adb", manager.uiState.value.transportMode)

            writer.write(
                BridgeProtocolCodec.encodeFrame(
                    MessageType.SESSION_SYNC,
                    "w2",
                    JSONObject()
                        .put("transport", "wifi-adb")
                        .put("mirrorActive", true)
                        .put("controlActive", true),
                ),
            )
            writer.flush()
            Thread.sleep(100)
            assertEquals(true, manager.uiState.value.mirrorActive)
            assertEquals(true, manager.uiState.value.controlActive)

            writer.write(
                BridgeProtocolCodec.encodeFrame(
                    MessageType.DISCONNECT,
                    "w3",
                    JSONObject().put("reason", "wireless_disconnect"),
                ),
            )
            writer.flush()
            Thread.sleep(120)
            assertEquals(CompanionSessionStatus.IDLE, manager.uiState.value.status)
            assertEquals(false, manager.uiState.value.mirrorActive)
            assertEquals(false, manager.uiState.value.controlActive)
        } finally {
            sock.close()
            manager.stopSession()
        }
    }
}
