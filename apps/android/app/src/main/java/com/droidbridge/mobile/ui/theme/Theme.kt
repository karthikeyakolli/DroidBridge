package com.droidbridge.mobile.ui.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

private val DroidBridgeDarkScheme = darkColorScheme(
    primary = Color(0xFF4F8FF7),
    onPrimary = Color(0xFF06162E),
    primaryContainer = Color(0xFF153463),
    onPrimaryContainer = Color(0xFFD7E4FF),
    secondary = Color(0xFF10B981),
    onSecondary = Color(0xFF032117),
    secondaryContainer = Color(0xFF0A3A2B),
    onSecondaryContainer = Color(0xFFA7F3D0),
    tertiary = Color(0xFFF59E0B),
    background = Color(0xFF0D1117),
    onBackground = Color(0xFFF1F5F9),
    surface = Color(0xFF141A23),
    onSurface = Color(0xFFF1F5F9),
    surfaceVariant = Color(0xFF1D2532),
    onSurfaceVariant = Color(0xFF94A3B8),
    outline = Color(0xFF2D384B),
    error = Color(0xFFEF4444),
    onError = Color(0xFF2D0707),
)

@Composable
fun DroidBridgeTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = DroidBridgeDarkScheme,
        content = content,
    )
}
