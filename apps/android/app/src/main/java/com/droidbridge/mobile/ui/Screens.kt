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
import androidx.compose.material.icons.filled.Wifi
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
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
                        text = "DroidBridge Mobile",
                        color = MaterialTheme.colorScheme.onPrimaryContainer,
                        style = MaterialTheme.typography.labelLarge,
                    )
                }
            }

            Text(
                text = "Link Your Phone to Windows",
                style = MaterialTheme.typography.headlineMedium,
                fontWeight = FontWeight.Bold,
            )

            Text(
                text = "Play and interact with your phone on your Windows PC over USB or Wi-Fi with zero cloud accounts.",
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
                        text = "Quick Setup",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold,
                    )
                    InstructionRow("1", "Plug your phone into Windows via USB (or connect to the same Wi-Fi).")
                    InstructionRow("2", "Tap Allow if Windows asks for debugging permission.")
                    InstructionRow("3", "Enter the 6-digit pairing code shown here inside DroidBridge on your PC.")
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
            Text("Ready to Connect")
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

        if (isActive && state.pairingCode != null && state.status != CompanionSessionStatus.CONNECTED) {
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
                            text = "Your Pairing Code",
                            style = MaterialTheme.typography.titleMedium,
                            fontWeight = FontWeight.SemiBold,
                        )
                        Text(
                            text = "Expires in ${state.remainingSeconds}s",
                            style = MaterialTheme.typography.labelLarge,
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
                        text = "Type this 6-digit code in DroidBridge Desktop on your PC.",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    OutlinedButton(
                        onClick = onRegenerateCode,
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Icon(Icons.Default.Refresh, contentDescription = null)
                        Spacer(Modifier.width(8.dp))
                        Text("New Code")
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
                        text = "This Phone",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold,
                    )
                    OutlinedButton(onClick = onRefreshTelemetry) {
                        Text("Refresh")
                    }
                }
                KeyValueRow("Phone", telemetry?.deviceName ?: "Android")
                KeyValueRow(
                    "Connection",
                    if (state.transportMode == "wifi-adb") "Wi-Fi" else "USB Cable",
                )
                KeyValueRow(
                    "Battery",
                    telemetry?.let {
                        "${it.battery.levelPercent}% (${if (it.battery.isCharging) "Charging" else "On Battery"})"
                    } ?: "-",
                )
                KeyValueRow("Screen", telemetry?.orientation ?: "-")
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
                Text("Start Companion Link")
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
                Text("Disconnect from PC")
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
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Icon(
                        imageVector = if (state.transportMode == "wifi-adb") {
                            Icons.Default.Wifi
                        } else {
                            Icons.Default.Usb
                        },
                        contentDescription = null,
                    )
                    Text(
                        text = "PC Session",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold,
                    )
                }
                KeyValueRow("Connected PC", state.connectedPcName ?: "Waiting for PC")
                KeyValueRow(
                    "Connection Mode",
                    if (state.transportMode == "wifi-adb") "Wi-Fi" else "USB Cable",
                )
                KeyValueRow(
                    "Screen Streaming",
                    if (state.mirrorActive) "Live on PC" else "Idle",
                )
                KeyValueRow(
                    "PC Controls",
                    if (state.controlActive) "Active" else "Standby",
                )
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
                            text = "Battery & Display",
                            style = MaterialTheme.typography.titleMedium,
                            fontWeight = FontWeight.SemiBold,
                        )
                    }
                    OutlinedButton(onClick = onRefreshTelemetry) {
                        Text("Update")
                    }
                }
                KeyValueRow("Battery Level", telemetry?.let { "${it.battery.levelPercent}%" } ?: "-")
                KeyValueRow(
                    "Power",
                    telemetry?.let {
                        if (it.battery.isCharging) "Charging" else "Battery"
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
                Text("Disconnect")
            }
        }
    }
}

@Composable
fun HelpAndDetailsScreen(
    state: CompanionUiState,
    onOpenWelcome: () -> Unit,
) {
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
                    text = "Quick Troubleshooting",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                )
                Text(
                    text = "• USB not detected? Use a data cable and turn on USB debugging in Developer options.\n" +
                        "• Using Wi-Fi? Connect phone and PC to the same Wi-Fi network (Android 11+ supports Wireless debugging).\n" +
                        "• Touch controls ignored? Keep DroidBridge Desktop focused and check USB debugging (Security settings) if prompted on your phone.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                OutlinedButton(
                    onClick = onOpenWelcome,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text("View Setup Guide")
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
                        text = "Privacy & Connection Info",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold,
                    )
                }
                Text(
                    text = "• Direct local PC bridge only — zero cloud uploads or background accounts.\n" +
                        "• Pairing PINs stay in memory only and expire after ${ProtocolConstants.PAIRING_CODE_TTL_SECONDS}s.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                KeyValueRow("Status", state.status.name)
                KeyValueRow("Android OS", telemetry?.let { "${it.androidVersion} (API ${it.sdkInt})" } ?: "-")
                KeyValueRow("App Version", telemetry?.companionVersion ?: "-")
            }
        }
    }
}

@Composable
private fun StatusBannerCard(state: CompanionUiState) {
    val (title, subtitle, accentColor) = when (state.status) {
        CompanionSessionStatus.IDLE -> Triple(
            "Not Connected",
            "Tap Start Companion Link below or connect directly from DroidBridge on your PC.",
            MaterialTheme.colorScheme.onSurfaceVariant,
        )
        CompanionSessionStatus.LISTENING -> Triple(
            "Ready for Your PC",
            "Enter the 6-digit code in DroidBridge Desktop to link.",
            MaterialTheme.colorScheme.tertiary,
        )
        CompanionSessionStatus.CONNECTED -> Triple(
            "Connected to ${state.connectedPcName ?: "Windows PC"}",
            if (state.mirrorActive) "Screen streaming live to your PC." else "Phone link active and ready.",
            MaterialTheme.colorScheme.secondary,
        )
        CompanionSessionStatus.LOCKED -> Triple(
            "Pairing Locked",
            "Too many wrong codes. Tap New Code to try again.",
            MaterialTheme.colorScheme.error,
        )
        CompanionSessionStatus.ERROR -> Triple(
            "Connection Issue",
            state.lastError ?: "Could not start local link.",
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
        )
    }
}
