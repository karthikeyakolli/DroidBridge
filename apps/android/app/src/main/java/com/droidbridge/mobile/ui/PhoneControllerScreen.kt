package com.droidbridge.mobile.ui

import android.view.HapticFeedbackConstants
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.droidbridge.mobile.controller.ControllerForegroundService
import com.droidbridge.mobile.controller.GamepadKeyMapping
import com.droidbridge.mobile.session.CompanionSessionStatus
import com.droidbridge.mobile.session.CompanionUiState
import org.json.JSONObject
import kotlin.math.hypot

enum class PhoneControllerPreset(val label: String) {
    CLASSIC("Classic"),
    FPS("FPS"),
    ARCADE("Arcade"),
    RACING("Racing"),
    CUSTOM("Custom"),
}

@Composable
fun PhoneControllerScreen(
    state: CompanionUiState,
    onRegisterDevice: (JSONObject) -> Unit,
    onControllerEvent: (JSONObject) -> Unit,
    onReconnect: () -> Unit,
) {
    val context = LocalContext.current
    val view = LocalView.current
    val deviceId = "phone-controller-local"
    val source = "phone_controller"

    var preset by remember { mutableStateOf(PhoneControllerPreset.CLASSIC) }
    var deadzone by remember { mutableFloatStateOf(0.12f) }
    var buttonOpacity by remember { mutableFloatStateOf(0.88f) }
    var buttonScale by remember { mutableFloatStateOf(1.0f) }
    var hapticsEnabled by remember { mutableStateOf(true) }
    var backgroundServiceActive by remember { mutableStateOf(false) }
    var showSettings by remember { mutableStateOf(false) }

    LaunchedEffect(state.status, state.transportMode) {
        onRegisterDevice(
            GamepadKeyMapping.buildDeviceJson(
                deviceId = deviceId,
                name = "DroidBridge Phone Controller",
                source = source,
                transport = if (state.transportMode.contains("wifi")) "wifi" else "usb",
                state = "connected",
            ),
        )
    }

    fun emitButton(control: String, pressed: Boolean) {
        if (pressed && hapticsEnabled) {
            view.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP)
        }
        onControllerEvent(GamepadKeyMapping.buildButtonEventJson(deviceId, source, control, pressed))
    }

    fun emitAxis(control: String, value: Double) {
        onControllerEvent(GamepadKeyMapping.buildAxisEventJson(deviceId, source, control, value))
    }

    fun emitTrigger(control: String, value: Double) {
        onControllerEvent(GamepadKeyMapping.buildTriggerEventJson(deviceId, source, control, value))
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(Color(0xFF0A0F18))
            .padding(12.dp),
    ) {
        // Status & preset bar
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Box(
                    modifier = Modifier
                        .size(10.dp)
                        .clip(CircleShape)
                        .background(
                            if (state.status == CompanionSessionStatus.CONNECTED) Color(0xFF22C55E)
                            else Color(0xFFF59E0B),
                        ),
                )
                Text(
                    text = if (state.status == CompanionSessionStatus.CONNECTED) "Connected (${state.transportMode})"
                    else "Waiting for Desktop",
                    color = Color(0xFFE2E8F0),
                    fontSize = 12.sp,
                    fontWeight = FontWeight.SemiBold,
                )
            }
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                FilterChip(
                    selected = backgroundServiceActive,
                    onClick = {
                        backgroundServiceActive = !backgroundServiceActive
                        if (backgroundServiceActive) {
                            ControllerForegroundService.start(context)
                        } else {
                            ControllerForegroundService.stop(context)
                        }
                    },
                    label = { Text(if (backgroundServiceActive) "BG On" else "BG Off", fontSize = 11.sp) },
                )
                FilterChip(
                    selected = showSettings,
                    onClick = { showSettings = !showSettings },
                    label = { Text("Tune", fontSize = 11.sp) },
                )
            }
        }

        // Preset row
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(vertical = 4.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            PhoneControllerPreset.entries.forEach { p ->
                FilterChip(
                    selected = preset == p,
                    onClick = { preset = p },
                    label = { Text(p.label, fontSize = 11.sp) },
                )
            }
        }

        if (showSettings) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(Color(0xFF111927), RoundedCornerShape(12.dp))
                    .padding(10.dp),
            ) {
                Text("Deadzone: ${(deadzone * 100).toInt()}%", color = Color(0xFF94A3B8), fontSize = 11.sp)
                Slider(value = deadzone, onValueChange = { deadzone = it }, valueRange = 0f..0.4f)
                Text("Opacity: ${(buttonOpacity * 100).toInt()}% · Scale: ${(buttonScale * 100).toInt()}%", color = Color(0xFF94A3B8), fontSize = 11.sp)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Slider(modifier = Modifier.weight(1f), value = buttonOpacity, onValueChange = { buttonOpacity = it }, valueRange = 0.3f..1f)
                    Slider(modifier = Modifier.weight(1f), value = buttonScale, onValueChange = { buttonScale = it }, valueRange = 0.75f..1.25f)
                }
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween, modifier = Modifier.fillMaxWidth()) {
                    Text("Haptic Feedback", color = Color(0xFFE2E8F0), fontSize = 12.sp)
                    Switch(checked = hapticsEnabled, onCheckedChange = { hapticsEnabled = it })
                }
            }
        }

        // Shoulder & Trigger row
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(vertical = 6.dp)
                .alpha(buttonOpacity),
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                ControllerPadButton("L2", 64.dp * buttonScale, 36.dp * buttonScale) { p ->
                    emitTrigger("LeftTrigger", if (p) 1.0 else 0.0)
                    emitButton("LeftTriggerBtn", p)
                }
                ControllerPadButton("L1", 64.dp * buttonScale, 36.dp * buttonScale) { p ->
                    emitButton("LeftShoulder", p)
                }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                ControllerPadButton("SELECT", 66.dp * buttonScale, 32.dp * buttonScale) { p ->
                    emitButton("Select", p)
                }
                ControllerPadButton("START", 66.dp * buttonScale, 32.dp * buttonScale) { p ->
                    emitButton("Start", p)
                }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                ControllerPadButton("R1", 64.dp * buttonScale, 36.dp * buttonScale) { p ->
                    emitButton("RightShoulder", p)
                }
                ControllerPadButton("R2", 64.dp * buttonScale, 36.dp * buttonScale) { p ->
                    emitTrigger("RightTrigger", if (p) 1.0 else 0.0)
                    emitButton("RightTriggerBtn", p)
                }
            }
        }

        Spacer(modifier = Modifier.weight(1f))

        // Main gaming surface: Left stick + D-pad | Right stick + ABXY
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .alpha(buttonOpacity),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            // Left cluster
            Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(12.dp)) {
                VirtualAnalogStick(
                    label = "L",
                    size = 128.dp * buttonScale,
                    deadzone = deadzone,
                    onMove = { x, y ->
                        emitAxis("LeftStickX", x)
                        emitAxis("LeftStickY", y)
                    },
                )
                if (preset != PhoneControllerPreset.RACING) {
                    DpadCluster(scale = buttonScale, onDirection = ::emitButton)
                }
            }

            // Right cluster
            Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(12.dp)) {
                FaceButtonDiamond(scale = buttonScale, onButton = ::emitButton)
                if (preset != PhoneControllerPreset.ARCADE) {
                    VirtualAnalogStick(
                        label = "R",
                        size = 116.dp * buttonScale,
                        deadzone = deadzone,
                        onMove = { x, y ->
                            emitAxis("RightStickX", x)
                            emitAxis("RightStickY", y)
                        },
                    )
                }
            }
        }

        Spacer(modifier = Modifier.height(8.dp))
    }
}

@Composable
private fun ControllerPadButton(
    label: String,
    width: Dp,
    height: Dp,
    onPressChange: (Boolean) -> Unit,
) {
    var pressed by remember { mutableStateOf(false) }
    Box(
        contentAlignment = Alignment.Center,
        modifier = Modifier
            .size(width, height)
            .clip(RoundedCornerShape(10.dp))
            .background(if (pressed) Color(0xFF3B82F6) else Color(0xFF172030))
            .border(1.dp, Color(0xFF334155), RoundedCornerShape(10.dp))
            .pointerInput(label) {
                detectTapGestures(
                    onPress = {
                        pressed = true
                        onPressChange(true)
                        tryAwaitRelease()
                        pressed = false
                        onPressChange(false)
                    },
                )
            },
    ) {
        Text(label, color = Color.White, fontSize = 11.sp, fontWeight = FontWeight.Bold)
    }
}

@Composable
private fun FaceButtonDiamond(
    scale: Float,
    onButton: (String, Boolean) -> Unit,
) {
    val btnSize = 48.dp * scale
    Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(4.dp)) {
        CircleActionButton("Y", Color(0xFFEAB308), btnSize) { onButton("ButtonNorth", it) }
        Row(horizontalArrangement = Arrangement.spacedBy(26.dp * scale)) {
            CircleActionButton("X", Color(0xFF3B82F6), btnSize) { onButton("ButtonWest", it) }
            CircleActionButton("B", Color(0xFFEF4444), btnSize) { onButton("ButtonEast", it) }
        }
        CircleActionButton("A", Color(0xFF22C55E), btnSize) { onButton("ButtonSouth", it) }
    }
}

@Composable
private fun CircleActionButton(
    label: String,
    accent: Color,
    size: Dp,
    onPressChange: (Boolean) -> Unit,
) {
    var pressed by remember { mutableStateOf(false) }
    Box(
        contentAlignment = Alignment.Center,
        modifier = Modifier
            .size(size)
            .clip(CircleShape)
            .background(if (pressed) accent else Color(0xFF172030))
            .border(1.5.dp, accent.copy(alpha = 0.7f), CircleShape)
            .pointerInput(label) {
                detectTapGestures(
                    onPress = {
                        pressed = true
                        onPressChange(true)
                        tryAwaitRelease()
                        pressed = false
                        onPressChange(false)
                    },
                )
            },
    ) {
        Text(label, color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.Bold)
    }
}

@Composable
private fun DpadCluster(
    scale: Float,
    onDirection: (String, Boolean) -> Unit,
) {
    val sz = 38.dp * scale
    Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(3.dp)) {
        ControllerPadButton("▲", sz, sz) { onDirection("DpadUp", it) }
        Row(horizontalArrangement = Arrangement.spacedBy(22.dp * scale)) {
            ControllerPadButton("◀", sz, sz) { onDirection("DpadLeft", it) }
            ControllerPadButton("▶", sz, sz) { onDirection("DpadRight", it) }
        }
        ControllerPadButton("▼", sz, sz) { onDirection("DpadDown", it) }
    }
}

@Composable
private fun VirtualAnalogStick(
    label: String,
    size: Dp,
    deadzone: Float,
    onMove: (Double, Double) -> Unit,
) {
    var thumbOffset by remember { mutableStateOf(Offset.Zero) }
    Box(
        contentAlignment = Alignment.Center,
        modifier = Modifier
            .size(size)
            .pointerInput(label, deadzone) {
                val maxR = size.toPx() * 0.36f
                detectDragGestures(
                    onDragEnd = {
                        thumbOffset = Offset.Zero
                        onMove(0.0, 0.0)
                    },
                    onDragCancel = {
                        thumbOffset = Offset.Zero
                        onMove(0.0, 0.0)
                    },
                    onDrag = { change, dragAmount ->
                        change.consume()
                        val raw = thumbOffset + dragAmount
                        val dist = hypot(raw.x, raw.y)
                        val clamped = if (dist > maxR && dist > 0f) {
                            Offset(raw.x * maxR / dist, raw.y * maxR / dist)
                        } else {
                            raw
                        }
                        thumbOffset = clamped
                        val nx = GamepadKeyMapping.applyDeadzone(clamped.x / maxR, deadzone)
                        val ny = GamepadKeyMapping.applyDeadzone(-clamped.y / maxR, deadzone)
                        onMove(nx, ny)
                    },
                )
            },
    ) {
        Canvas(modifier = Modifier.fillMaxSize()) {
            val center = Offset(this.size.width / 2f, this.size.height / 2f)
            val outerR = this.size.minDimension * 0.45f
            drawCircle(Color(0xFF131C2B), radius = outerR, center = center)
            drawCircle(Color(0xFF334155), radius = outerR, center = center, style = Stroke(width = 3f))
            drawCircle(Color(0xFF60A5FA), radius = outerR * 0.42f, center = center + thumbOffset)
        }
    }
}
