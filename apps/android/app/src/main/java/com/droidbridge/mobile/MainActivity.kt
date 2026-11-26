package com.droidbridge.mobile

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Build
import androidx.compose.material.icons.filled.Link
import androidx.compose.material.icons.filled.PhoneAndroid
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import com.droidbridge.mobile.session.CompanionSessionManager
import com.droidbridge.mobile.telemetry.AndroidTelemetrySource
import com.droidbridge.mobile.ui.ActiveSessionScreen
import com.droidbridge.mobile.ui.DeviceConnectionScreen
import com.droidbridge.mobile.ui.DiagnosticsScreen
import com.droidbridge.mobile.ui.SettingsScreen
import com.droidbridge.mobile.ui.WelcomeScreen
import com.droidbridge.mobile.ui.theme.DroidBridgeTheme

private enum class CompanionRoute(val title: String) {
    WELCOME("Welcome"),
    CONNECT("Connect"),
    SESSION("Session"),
    DIAGNOSTICS("Diagnostics"),
    SETTINGS("Settings"),
}

class MainActivity : ComponentActivity() {
    private lateinit var sessionManager: CompanionSessionManager

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        sessionManager = CompanionSessionManager(AndroidTelemetrySource(applicationContext))

        setContent {
            DroidBridgeTheme {
                DroidBridgeMobileApp(sessionManager = sessionManager)
            }
        }
    }

    override fun onDestroy() {
        super.onDestroy()
        if (isFinishing) {
            sessionManager.stopSession()
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun DroidBridgeMobileApp(sessionManager: CompanionSessionManager) {
    val state by sessionManager.uiState.collectAsState()
    var route by rememberSaveable { mutableStateOf(CompanionRoute.WELCOME) }

    Scaffold(
        topBar = {
            if (route != CompanionRoute.WELCOME) {
                TopAppBar(
                    title = { Text("DroidBridge Mobile") },
                )
            }
        },
        bottomBar = {
            if (route != CompanionRoute.WELCOME) {
                NavigationBar {
                    NavigationBarItem(
                        selected = route == CompanionRoute.CONNECT,
                        onClick = { route = CompanionRoute.CONNECT },
                        icon = { Icon(Icons.Default.PhoneAndroid, contentDescription = null) },
                        label = { Text("Connect") },
                    )
                    NavigationBarItem(
                        selected = route == CompanionRoute.SESSION,
                        onClick = { route = CompanionRoute.SESSION },
                        icon = { Icon(Icons.Default.Link, contentDescription = null) },
                        label = { Text("Session") },
                    )
                    NavigationBarItem(
                        selected = route == CompanionRoute.DIAGNOSTICS,
                        onClick = { route = CompanionRoute.DIAGNOSTICS },
                        icon = { Icon(Icons.Default.Build, contentDescription = null) },
                        label = { Text("Diagnostics") },
                    )
                    NavigationBarItem(
                        selected = route == CompanionRoute.SETTINGS,
                        onClick = { route = CompanionRoute.SETTINGS },
                        icon = { Icon(Icons.Default.Settings, contentDescription = null) },
                        label = { Text("Settings") },
                    )
                }
            }
        },
    ) { innerPadding ->
        Box(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding),
        ) {
            when (route) {
                CompanionRoute.WELCOME -> WelcomeScreen(
                    onContinue = { route = CompanionRoute.CONNECT },
                )

                CompanionRoute.CONNECT -> DeviceConnectionScreen(
                    state = state,
                    onStartSession = { sessionManager.startSession() },
                    onStopSession = { sessionManager.stopSession() },
                    onRegenerateCode = { sessionManager.regeneratePairingCode() },
                    onRefreshTelemetry = { sessionManager.refreshTelemetry() },
                )

                CompanionRoute.SESSION -> ActiveSessionScreen(
                    state = state,
                    onStopSession = { sessionManager.stopSession() },
                    onRefreshTelemetry = { sessionManager.refreshTelemetry() },
                )

                CompanionRoute.DIAGNOSTICS -> DiagnosticsScreen(state = state)

                CompanionRoute.SETTINGS -> SettingsScreen(
                    state = state,
                    onUpdatePort = { sessionManager.updatePort(it) },
                    onOpenWelcome = { route = CompanionRoute.WELCOME },
                )
            }
        }
    }
}
