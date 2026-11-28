package com.droidbridge.mobile.controller

import android.view.KeyEvent
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class AndroidGamepadManagerTest {
    @Test
    fun mapsStandardGamepadKeycodesAndAppliesDeadzone() {
        assertEquals("ButtonSouth", GamepadKeyMapping.mapKeyCode(KeyEvent.KEYCODE_BUTTON_A))
        assertEquals("ButtonEast", GamepadKeyMapping.mapKeyCode(KeyEvent.KEYCODE_BUTTON_B))
        assertEquals("LeftShoulder", GamepadKeyMapping.mapKeyCode(KeyEvent.KEYCODE_BUTTON_L1))
        assertEquals("DpadUp", GamepadKeyMapping.mapKeyCode(KeyEvent.KEYCODE_DPAD_UP))
        assertNull(GamepadKeyMapping.mapKeyCode(KeyEvent.KEYCODE_VOLUME_UP))

        assertEquals(0.0, GamepadKeyMapping.applyDeadzone(0.08f, 0.12f), 1e-6)
        assertEquals(1.0, GamepadKeyMapping.applyDeadzone(1.0f, 0.12f), 1e-6)
        assertEquals(-1.0, GamepadKeyMapping.applyDeadzone(-1.0f, 0.12f), 1e-6)
    }

    @Test
    fun buildsValidUnifiedDeviceAndEventJson() {
        val dev = GamepadKeyMapping.buildDeviceJson(
            deviceId = "android-hid-1",
            name = "Xbox Controller",
            source = "android_gamepad",
            transport = "bluetooth",
        )
        assertEquals("android-hid-1", dev.getString("deviceId"))
        assertEquals("android_gamepad", dev.getString("source"))
        assertEquals("bluetooth", dev.getString("transport"))

        val ev = GamepadKeyMapping.buildButtonEventJson(
            deviceId = "android-hid-1",
            source = "android_gamepad",
            control = "ButtonSouth",
            pressed = true,
        )
        assertEquals("button", ev.getJSONObject("payload").getString("type"))
        assertEquals("ButtonSouth", ev.getJSONObject("payload").getString("control"))
        assertEquals(true, ev.getJSONObject("payload").getBoolean("pressed"))
    }
}
