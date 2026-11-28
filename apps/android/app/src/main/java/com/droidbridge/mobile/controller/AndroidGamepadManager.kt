package com.droidbridge.mobile.controller

import android.content.Context
import android.hardware.input.InputManager
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import org.json.JSONObject
import kotlin.math.abs

object GamepadKeyMapping {
    fun mapKeyCode(keyCode: Int): String? = when (keyCode) {
        KeyEvent.KEYCODE_BUTTON_A -> "ButtonSouth"
        KeyEvent.KEYCODE_BUTTON_B -> "ButtonEast"
        KeyEvent.KEYCODE_BUTTON_X -> "ButtonWest"
        KeyEvent.KEYCODE_BUTTON_Y -> "ButtonNorth"
        KeyEvent.KEYCODE_BUTTON_L1 -> "LeftShoulder"
        KeyEvent.KEYCODE_BUTTON_R1 -> "RightShoulder"
        KeyEvent.KEYCODE_BUTTON_L2 -> "LeftTriggerBtn"
        KeyEvent.KEYCODE_BUTTON_R2 -> "RightTriggerBtn"
        KeyEvent.KEYCODE_BUTTON_THUMBL -> "LeftStick"
        KeyEvent.KEYCODE_BUTTON_THUMBR -> "RightStick"
        KeyEvent.KEYCODE_BUTTON_START -> "Start"
        KeyEvent.KEYCODE_BUTTON_SELECT -> "Select"
        KeyEvent.KEYCODE_DPAD_UP -> "DpadUp"
        KeyEvent.KEYCODE_DPAD_DOWN -> "DpadDown"
        KeyEvent.KEYCODE_DPAD_LEFT -> "DpadLeft"
        KeyEvent.KEYCODE_DPAD_RIGHT -> "DpadRight"
        else -> null
    }

    fun applyDeadzone(value: Float, deadzone: Float = 0.12f): Double {
        val v = value.coerceIn(-1f, 1f)
        if (abs(v) <= deadzone) return 0.0
        val rescaled = (abs(v) - deadzone) / (1f - deadzone)
        return (if (v < 0) -rescaled else rescaled).toDouble().coerceIn(-1.0, 1.0)
    }

    fun buildDeviceJson(
        deviceId: String,
        name: String,
        source: String,
        transport: String,
        state: String = "connected",
    ): JSONObject {
        val caps = JSONObject()
            .put("buttons", true)
            .put("axes", true)
            .put("triggers", true)
            .put("dpad", true)
            .put("touch", false)
            .put("maxPointers", 0)
        return JSONObject()
            .put("deviceId", deviceId)
            .put("name", name)
            .put("source", source)
            .put("transport", transport)
            .put("state", state)
            .put("capabilities", caps)
            .put("activeProfileId", JSONObject.NULL)
            .put("deadzone", 0.12)
            .put("sensitivity", 1.0)
            .put("lastSeenMs", System.currentTimeMillis())
    }

    fun buildButtonEventJson(
        deviceId: String,
        source: String,
        control: String,
        pressed: Boolean,
    ): JSONObject {
        val payload = JSONObject()
            .put("type", "button")
            .put("control", control)
            .put("pressed", pressed)
        return JSONObject()
            .put("eventId", JSONObject.NULL)
            .put("deviceId", deviceId)
            .put("source", source)
            .put("timestampMs", System.currentTimeMillis())
            .put("payload", payload)
    }

    fun buildAxisEventJson(
        deviceId: String,
        source: String,
        control: String,
        value: Double,
    ): JSONObject {
        val payload = JSONObject()
            .put("type", "axis")
            .put("control", control)
            .put("value", value.coerceIn(-1.0, 1.0))
        return JSONObject()
            .put("eventId", JSONObject.NULL)
            .put("deviceId", deviceId)
            .put("source", source)
            .put("timestampMs", System.currentTimeMillis())
            .put("payload", payload)
    }

    fun buildTriggerEventJson(
        deviceId: String,
        source: String,
        control: String,
        value: Double,
    ): JSONObject {
        val payload = JSONObject()
            .put("type", "trigger")
            .put("control", control)
            .put("value", value.coerceIn(0.0, 1.0))
        return JSONObject()
            .put("eventId", JSONObject.NULL)
            .put("deviceId", deviceId)
            .put("source", source)
            .put("timestampMs", System.currentTimeMillis())
            .put("payload", payload)
    }
}

/**
 * Discovers USB and Bluetooth gamepads attached to Android and forwards their
 * normalized events to [onDeviceUpdate] and [onEvent].
 */
class AndroidGamepadManager(
    context: Context,
    private val onDeviceUpdate: (JSONObject) -> Unit,
    private val onDeviceRemoved: (String) -> Unit,
    private val onEvent: (JSONObject) -> Unit,
) : InputManager.InputDeviceListener {

    private val inputManager = context.getSystemService(Context.INPUT_SERVICE) as InputManager
    private var lastHatX = 0f
    private var lastHatY = 0f

    fun start() {
        inputManager.registerInputDeviceListener(this, null)
        enumerateConnected()
    }

    fun stop() {
        inputManager.unregisterInputDeviceListener(this)
    }

    fun enumerateConnected(): List<String> {
        val ids = inputManager.inputDeviceIds
        val names = mutableListOf<String>()
        for (id in ids) {
            val dev = inputManager.getInputDevice(id) ?: continue
            if (isGamepad(dev)) {
                val devId = "android-hid-${dev.id}"
                names.add(dev.name)
                onDeviceUpdate(
                    GamepadKeyMapping.buildDeviceJson(
                        deviceId = devId,
                        name = dev.name.ifBlank { "Android Gamepad #${dev.id}" },
                        source = "android_gamepad",
                        transport = if (dev.isExternal) "bluetooth" else "usb",
                        state = "connected",
                    ),
                )
            }
        }
        return names
    }

    override fun onInputDeviceAdded(deviceId: Int) {
        val dev = inputManager.getInputDevice(deviceId) ?: return
        if (isGamepad(dev)) {
            onDeviceUpdate(
                GamepadKeyMapping.buildDeviceJson(
                    deviceId = "android-hid-${dev.id}",
                    name = dev.name.ifBlank { "Android Gamepad #${dev.id}" },
                    source = "android_gamepad",
                    transport = if (dev.isExternal) "bluetooth" else "usb",
                    state = "connected",
                ),
            )
        }
    }

    override fun onInputDeviceRemoved(deviceId: Int) {
        onDeviceRemoved("android-hid-$deviceId")
    }

    override fun onInputDeviceChanged(deviceId: Int) {
        onInputDeviceAdded(deviceId)
    }

    fun handleKeyEvent(event: KeyEvent): Boolean {
        val dev = event.device ?: return false
        if (!isGamepad(dev)) return false
        val control = GamepadKeyMapping.mapKeyCode(event.keyCode) ?: return false
        if (event.repeatCount > 0) return true
        val pressed = event.action == KeyEvent.ACTION_DOWN
        if (event.action != KeyEvent.ACTION_DOWN && event.action != KeyEvent.ACTION_UP) return false

        onEvent(
            GamepadKeyMapping.buildButtonEventJson(
                deviceId = "android-hid-${dev.id}",
                source = "android_gamepad",
                control = control,
                pressed = pressed,
            ),
        )
        return true
    }

    fun handleGenericMotionEvent(event: MotionEvent): Boolean {
        val dev = event.device ?: return false
        if (!isGamepad(dev) || event.action != MotionEvent.ACTION_MOVE) return false
        val devId = "android-hid-${dev.id}"

        val lx = GamepadKeyMapping.applyDeadzone(event.getAxisValue(MotionEvent.AXIS_X))
        val ly = GamepadKeyMapping.applyDeadzone(-event.getAxisValue(MotionEvent.AXIS_Y))
        val rx = GamepadKeyMapping.applyDeadzone(event.getAxisValue(MotionEvent.AXIS_Z))
        val ry = GamepadKeyMapping.applyDeadzone(-event.getAxisValue(MotionEvent.AXIS_RZ))
        val lt = event.getAxisValue(MotionEvent.AXIS_LTRIGGER).coerceIn(0f, 1f).toDouble()
        val rt = event.getAxisValue(MotionEvent.AXIS_RTRIGGER).coerceIn(0f, 1f).toDouble()

        onEvent(GamepadKeyMapping.buildAxisEventJson(devId, "android_gamepad", "LeftStickX", lx))
        onEvent(GamepadKeyMapping.buildAxisEventJson(devId, "android_gamepad", "LeftStickY", ly))
        onEvent(GamepadKeyMapping.buildAxisEventJson(devId, "android_gamepad", "RightStickX", rx))
        onEvent(GamepadKeyMapping.buildAxisEventJson(devId, "android_gamepad", "RightStickY", ry))
        onEvent(GamepadKeyMapping.buildTriggerEventJson(devId, "android_gamepad", "LeftTrigger", lt))
        onEvent(GamepadKeyMapping.buildTriggerEventJson(devId, "android_gamepad", "RightTrigger", rt))

        val hatX = event.getAxisValue(MotionEvent.AXIS_HAT_X)
        val hatY = event.getAxisValue(MotionEvent.AXIS_HAT_Y)
        if (hatX != lastHatX) {
            onEvent(GamepadKeyMapping.buildButtonEventJson(devId, "android_gamepad", "DpadLeft", hatX < -0.5f))
            onEvent(GamepadKeyMapping.buildButtonEventJson(devId, "android_gamepad", "DpadRight", hatX > 0.5f))
            lastHatX = hatX
        }
        if (hatY != lastHatY) {
            onEvent(GamepadKeyMapping.buildButtonEventJson(devId, "android_gamepad", "DpadUp", hatY < -0.5f))
            onEvent(GamepadKeyMapping.buildButtonEventJson(devId, "android_gamepad", "DpadDown", hatY > 0.5f))
            lastHatY = hatY
        }
        return true
    }

    private fun isGamepad(dev: InputDevice): Boolean {
        val src = dev.sources
        return (src and InputDevice.SOURCE_GAMEPAD) == InputDevice.SOURCE_GAMEPAD ||
            (src and InputDevice.SOURCE_JOYSTICK) == InputDevice.SOURCE_JOYSTICK
    }
}
