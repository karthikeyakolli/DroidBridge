package com.droidbridge.mobile.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.BatteryChargingFull
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.Link
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Security
import androidx.compose.material.icons.filled.Stop
import androidx.compose.material.icons.filled.Usb
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.droidbridge.mobile.protocol.ProtocolConstants
import com.droidbridge.mobile.session.CompanionSessionStatus
import com.droidbridge.mobile.session.CompanionUiState

@Composable
fun WelcomeScreen(onContinue: () -> Unit) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(20.dp),
        verticalArrangement = Arrangement.SpaceBetween,
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
            Surface(
                color = MaterialTheme.colorScheme.primaryContainer,
                shape = MaterialTheme.shapes.medium,
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Icon(
                        imageVector = Icons.Default.Usb,
                        contentDescription = null,
                        tint = MaterialTheme.colorScheme.onPrimaryContainer,
                    )
                    Text(
                        text = "DroidBridge Mobile · Phase 1",
                        color = MaterialTheme.colorScheme.onPrimaryContainer,
                        style = MaterialTheme.typography.labelLarge,
                    )
                }
            }

            Text(
                text = "Trusted USB Device Link for Windows",
                style = MaterialTheme.typography.headlineMedium,
                fontWeight = FontWeight.Bold,
            )

            Text(
                text = "Connect your Android phone directly to DroidBridge on Windows over ADB without cloud accounts or background services.",
                style = MaterialTheme.typography.bodyLarge,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )

            Card(
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Column(
                    modifier = Modifier.padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Text(
                        text = "How Pairing Works",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold,
                    )
                    InstructionRow("1", "Connect your phone to Windows via USB with USB Debugging enabled.")
                    InstructionRow("2", "Start a temporary local session on 127.0.0.1:${ProtocolConstants.DEFAULT_COMPANION_PORT}.")
                    InstructionRow("3", "Enter the 6-digit ephemeral pairing code on DroidBridge Desktop.")
                }
            }
        }

        Spacer(modifier = Modifier.height(24.dp))

        Button(
            onClick = onContinue,
            modifier = Modifier
                .fillMaxWidth()
                .height(50.dp),
        ) {
            Text("Continue to Device Link")
        }
    }
}

@Composable
private fun InstructionRow(step: String, text: String) {
    Row(
        verticalAlignment = Alignment.Top,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Surface(
            color = MaterialTheme.colorScheme.surfaceVariant,
            shape = MaterialTheme.shapes.small,
        ) {
            Text(
                text = step,
                modifier = Modifier.padding(horizontal = 8.dp, vertical = 2.dp),
                style = MaterialTheme.typography.labelMedium,
                fontFamily = FontFamily.Monospace,
            )
        }
        Text(
            text = text,
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

@Composable
fun DeviceConnectionScreen(
    state: CompanionUiState,
    onStartSession: () -> Unit,
    onStopSession: () -> Unit,
    onRegenerateCode: () -> Unit,
    onRefreshTelemetry: () -> Unit,
) {
    val telemetry = state.latestTelemetry
    val isActive = state.status != CompanionSessionStatus.IDLE &&
        state.status != CompanionSessionStatus.ERROR

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        StatusBannerCard(state)

        if (state.lastError != null) {
            Card(
                colors = CardDefaults.cardColors(
                    containerColor = MaterialTheme.colorScheme.error.copy(alpha = 0.16f),
                ),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text(
                    text = state.lastError,
                    modifier = Modifier.padding(14.dp),
                    color = MaterialTheme.colorScheme.error,
                    style = MaterialTheme.typography.bodyMedium,
                )
            }
        }

        if (isActive && state.pairingCode != null) {
            Card(
                colors = CardDefaults.cardColors(
                    containerColor = MaterialTheme.colorScheme.primaryContainer.copy(alpha = 0.45f),
                ),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Column(
                    modifier = Modifier.padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = "Ephemeral Pairing Code",
                            style = MaterialTheme.typography.titleMedium,
                            fontWeight = FontWeight.SemiBold,
                        )
                        Text(
                            text = "${state.remainingSeconds}s TTL",
                            style = MaterialTheme.typography.labelLarge,
                            fontFamily = FontFamily.Monospace,
                            color = MaterialTheme.colorScheme.tertiary,
                        )
                    }
                    Text(
                        text = state.pairingCode.chunked(3).joinToString(" "),
                        fontSize = 34.sp,
                        fontWeight = FontWeight.Bold,
                        fontFamily = FontFamily.Monospace,
                        letterSpacing = 4.sp,
                    )
                    Text(
                        text = "Enter this code on DroidBridge Desktop. Remaining attempts: ${state.remainingAuthAttempts}",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    OutlinedButton(
                        onClick = onRegenerateCode,
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Icon(Icons.Default.Refresh, contentDescription = null)
                        Spacer(Modifier.width(8.dp))
                        Text("Regenerate Code")
                    }
                }
            }
        }

        Card(
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
            modifier = Modifier.fillMaxWidth(),
        ) {
            Column(
                modifier = Modifier.padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "This Android Device",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold,
                    )
                    OutlinedButton(onClick = onRefreshTelemetry) {
                        Text("Refresh")
                    }
                }
                KeyValueRow("Model", telemetry?.deviceName ?: "Android")
                KeyValueRow("Android OS", "${telemetry?.androidVersion ?: "-"} (API ${telemetry?.sdkInt ?: "-"})")
                KeyValueRow(
                    "Battery",
                    telemetry?.let {
                        "${it.battery.levelPercent}% (${if (it.battery.isCharging) "Charging · ${it.battery.chargeSource}" else "Discharging"})"
                    } ?: "-",
                )
                KeyValueRow("Orientation", telemetry?.orientation ?: "-")
                KeyValueRow("Local Endpoint", "127.0.0.1:${state.port}")
                KeyValueRow("Local Wi-Fi IP", state.localWifiIp ?: "Not connected")
            }
        }

        Card(
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
            modifier = Modifier.fillMaxWidth(),
        ) {
            Column(
                modifier = Modifier.padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(
                    text = "Wireless Setup Guidance",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                )
                Text(
                    text = if (state.supportsNativeWirelessDebugging) {
                        "Android 11+ detected: Enable Developer Options -> Wireless Debugging, then pair using the 6-digit Wireless Debugging pairing code and port on DroidBridge Desktop. Companion still listens safely on 127.0.0.1:${state.port} via ADB forward."
                    } else {
                        "Android 10 or older detected: Connect once via USB first and use DroidBridge Desktop's Legacy Wi-Fi Bootstrap option (adb tcpip 5555) if supported by your device."
                    },
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }

        if (!isActive) {
            Button(
                onClick = onStartSession,
                modifier = Modifier
                    .fillMaxWidth()
                    .height(50.dp),
            ) {
                Icon(Icons.Default.PlayArrow, contentDescription = null)
                Spacer(Modifier.width(8.dp))
                Text("Start Companion Session")
            }
        } else {
            Button(
                onClick = onStopSession,
                colors = ButtonDefaults.buttonColors(
                    containerColor = MaterialTheme.colorScheme.error,
                    contentColor = MaterialTheme.colorScheme.onError,
                ),
                modifier = Modifier
                    .fillMaxWidth()
                    .height(50.dp),
            ) {
                Icon(Icons.Default.Stop, contentDescription = null)
                Spacer(Modifier.width(8.dp))
                Text("Stop Companion Session")
            }
        }
    }
}

@Composable
fun ActiveSessionScreen(
    state: CompanionUiState,
    onStopSession: () -> Unit,
    onRefreshTelemetry: () -> Unit,
) {
    val telemetry = state.latestTelemetry
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        StatusBannerCard(state)

        Card(
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
            modifier = Modifier.fillMaxWidth(),
        ) {
            Column(
                modifier = Modifier.padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Text(
                    text = "Desktop Link Details",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                )
                KeyValueRow("Connected PC", state.connectedPcName ?: "Waiting for authentication")
                KeyValueRow(
                    "Transport",
                    if (state.transportMode == "wifi-adb") "Wi-Fi (Wireless ADB)" else "USB (ADB)",
                )
                KeyValueRow(
                    "Screen Mirroring",
                    if (state.mirrorActive) "Active" else "Inactive",
                )
                KeyValueRow(
                    "Input Control",
                    if (state.controlActive) "Active" else "Inactive",
                )
                KeyValueRow("Session ID", state.sessionId?.take(18) ?: "None")
                KeyValueRow("Listener", "127.0.0.1:${state.port}")
                KeyValueRow("Protocol", "NDJSON v${ProtocolConstants.PROTOCOL_VERSION}")
            }
        }

        Card(
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
            modifier = Modifier.fillMaxWidth(),
        ) {
            Column(
                modifier = Modifier.padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Icon(Icons.Default.BatteryChargingFull, contentDescription = null)
                        Text(
                            text = "Device Telemetry",
                            style = MaterialTheme.typography.titleMedium,
                            fontWeight = FontWeight.SemiBold,
                        )
                    }
                    OutlinedButton(onClick = onRefreshTelemetry) {
                        Text("Update")
                    }
                }
                KeyValueRow("Battery", telemetry?.let { "${it.battery.levelPercent}%" } ?: "-")
                KeyValueRow(
                    "Power Source",
                    telemetry?.let {
                        if (it.battery.isCharging) "Charging (${it.battery.chargeSource})" else "Battery"
                    } ?: "-",
                )
                KeyValueRow("Orientation", telemetry?.orientation ?: "-")
            }
        }

        if (state.status != CompanionSessionStatus.IDLE) {
            Button(
                onClick = onStopSession,
                colors = ButtonDefaults.buttonColors(
                    containerColor = MaterialTheme.colorScheme.error,
                    contentColor = MaterialTheme.colorScheme.onError,
                ),
                modifier = Modifier
                    .fillMaxWidth()
                    .height(50.dp),
            ) {
                Icon(Icons.Default.Stop, contentDescription = null)
                Spacer(Modifier.width(8.dp))
                Text("Disconnect & Stop Session")
            }
        }
    }
}

@Composable
fun DiagnosticsScreen(state: CompanionUiState) {
    val telemetry = state.latestTelemetry
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Card(
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
            modifier = Modifier.fillMaxWidth(),
        ) {
            Column(
                modifier = Modifier.padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(
                    text = "Bridge Diagnostics",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                )
                KeyValueRow("Session State", state.status.name)
                KeyValueRow("Loopback Socket", "127.0.0.1:${state.port}")
                KeyValueRow("Active TCP Clients", state.activeClientCount.toString())
                KeyValueRow("Failed Auth Attempts", "${state.failedAuthAttempts} / ${ProtocolConstants.MAX_AUTH_ATTEMPTS}")
                KeyValueRow("Companion Version", telemetry?.companionVersion ?: "-")
                KeyValueRow(
                    "Transport Mode",
                    if (state.transportMode == "wifi-adb") "Wi-Fi ADB Forward" else "USB ADB Forward",
                )
                KeyValueRow("Mirroring Session", if (state.mirrorActive) "Active" else "Stopped")
                KeyValueRow("Control Session", if (state.controlActive) "Active" else "Stopped")
                KeyValueRow("Local Wi-Fi IP", state.localWifiIp ?: "Unavailable")
                KeyValueRow(
                    "Wireless Mode",
                    if (state.supportsNativeWirelessDebugging) "Android 11+ Native" else "Legacy USB Bootstrap",
                )
            }
        }

        Card(
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
            modifier = Modifier.fillMaxWidth(),
        ) {
            Column(
                modifier = Modifier.padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(
                    text = "Recent Session Events",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                )
                if (state.eventLog.isEmpty()) {
                    Text(
                        text = "No events recorded yet. Start a companion session to accept USB-forwarded connections.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                } else {
                    state.eventLog.asReversed().forEach { entry ->
                        Text(
                            text = "• $entry",
                            style = MaterialTheme.typography.bodySmall,
                            fontFamily = FontFamily.Monospace,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            }
        }
    }
}

@Composable
fun SettingsScreen(
    state: CompanionUiState,
    onUpdatePort: (Int) -> Unit,
    onOpenWelcome: () -> Unit,
) {
    var portInput by remember(state.port) { mutableStateOf(state.port.toString()) }
    val canEditPort = state.status == CompanionSessionStatus.IDLE ||
        state.status == CompanionSessionStatus.ERROR

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Card(
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
            modifier = Modifier.fillMaxWidth(),
        ) {
            Column(
                modifier = Modifier.padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Text(
                    text = "Companion Listener Settings",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                )
                OutlinedTextField(
                    value = portInput,
                    onValueChange = { portInput = it.filter(Char::isDigit).take(5) },
                    label = { Text("Loopback TCP Port (127.0.0.1)") },
                    enabled = canEditPort,
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    modifier = Modifier.fillMaxWidth(),
                )
                Button(
                    onClick = {
                        val parsed = portInput.toIntOrNull()
                        if (parsed != null && parsed in 1024..65535) {
                            onUpdatePort(parsed)
                        }
                    },
                    enabled = canEditPort,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text("Apply Port")
                }
                if (!canEditPort) {
                    Text(
                        text = "Stop the active session before changing the listening port.",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
        }

        Card(
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
            modifier = Modifier.fillMaxWidth(),
        ) {
            Column(
                modifier = Modifier.padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Icon(Icons.Default.Security, contentDescription = null)
                    Text(
                        text = "Security & Lifecycle Policy",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold,
                    )
                }
                Text(
                    text = "• Loopback-only binding (127.0.0.1) reachable only via ADB USB forwarding.\n" +
                        "• Pairing codes exist strictly in RAM and expire after ${ProtocolConstants.PAIRING_CODE_TTL_SECONDS}s.\n" +
                        "• Keep DroidBridge Mobile open while a Phase 1 session is active.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                OutlinedButton(
                    onClick = onOpenWelcome,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text("View Onboarding Guide")
                }
            }
        }
    }
}

@Composable
private fun StatusBannerCard(state: CompanionUiState) {
    val (title, subtitle, accentColor) = when (state.status) {
        CompanionSessionStatus.IDLE -> Triple(
            "Session Stopped",
            "Tap Start Companion Session to listen on 127.0.0.1:${state.port}.",
            MaterialTheme.colorScheme.onSurfaceVariant,
        )
        CompanionSessionStatus.LISTENING -> Triple(
            "Waiting for Desktop",
            "Listening on 127.0.0.1:${state.port} via ADB USB forward.",
            MaterialTheme.colorScheme.tertiary,
        )
        CompanionSessionStatus.CONNECTED -> Triple(
            "Connected to ${state.connectedPcName ?: "Windows PC"}",
            "Authenticated local Device Link active.",
            MaterialTheme.colorScheme.secondary,
        )
        CompanionSessionStatus.LOCKED -> Triple(
            "Pairing Locked",
            "Too many failed pairing attempts. Regenerate the pairing code.",
            MaterialTheme.colorScheme.error,
        )
        CompanionSessionStatus.ERROR -> Triple(
            "Listener Error",
            state.lastError ?: "Unable to start local listener.",
            MaterialTheme.colorScheme.error,
        )
    }

    Card(
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceVariant),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Row(
            modifier = Modifier.padding(16.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Icon(
                imageVector = if (state.status == CompanionSessionStatus.CONNECTED) {
                    Icons.Default.CheckCircle
                } else {
                    Icons.Default.Link
                },
                contentDescription = null,
                tint = accentColor,
            )
            Column {
                Text(
                    text = title,
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                    color = accentColor,
                )
                Text(
                    text = subtitle,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
    }
}

@Composable
private fun KeyValueRow(label: String, value: String) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Text(
            text = value,
            style = MaterialTheme.typography.bodyMedium,
            fontWeight = FontWeight.Medium,
            fontFamily = FontFamily.Monospace,
        )
    }
}
