package com.droidbridge.mobile.protocol

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test

class BridgeProtocolTest {
    @Test
    fun encodesAndDecodesHelloFrame() {
        val frame = BridgeProtocolCodec.encodeFrame(
            type = MessageType.HELLO,
            requestId = "req-android-1",
            payload = JSONObject().put("clientName", "Desktop"),
            timestampMs = 1764181680000L,
        )

        val decoded = BridgeProtocolCodec.decodeLine(frame)
        assertEquals(ProtocolConstants.PROTOCOL_VERSION, decoded.version)
        assertEquals(MessageType.HELLO, decoded.type)
        assertEquals("req-android-1", decoded.requestId)
        assertEquals("Desktop", decoded.payload.getString("clientName"))
    }

    @Test
    fun rejectsUnsupportedMajorVersion() {
        val badLine = """{"version":"2.0","type":"PING","requestId":"r1","timestampMs":100,"payload":{}}"""
        val ex = assertThrows(ProtocolException::class.java) {
            BridgeProtocolCodec.decodeLine(badLine)
        }
        assertEquals(ProtocolErrorCode.UNSUPPORTED_VERSION, ex.code)
    }
}
