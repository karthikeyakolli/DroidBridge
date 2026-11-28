package com.droidbridge.mobile

import android.content.Intent
import android.os.Bundle
import android.view.KeyEvent
import android.view.MotionEvent
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Gamepad
import androidx.compose.material.icons.filled.HelpOutline
import androidx.compose.material.icons.filled.Link
import androidx.compose.material.icons.filled.PhoneAndroid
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
import com.droidbridge.mobile.controller.AndroidGamepadManager
import com.droidbridge.mobile.session.CompanionSessionHolder
import com.droidbridge.mobile.session.CompanionSessionManager
import com.droidbridge.mobile.session.CompanionSessionStatus
import com.droidbridge.mobile.ui.ActiveSessionScreen
import com.droidbridge.mobile.ui.DeviceConnectionScreen
import com.droidbridge.mobile.ui.HelpAndDetailsScreen
import com.droidbridge.mobile.ui.PhoneControllerScreen
import com.droidbridge.mobile.ui.WelcomeScreen
import com.droidbridge.mobile.ui.theme.DroidBridgeTheme

private enum class CompanionRoute(val title: String) {
    WELCOME("Welcome"),
    CONNECT("Connect"),
    SESSION("Session"),
    CONTROLLER("Controller"),
    HELP("Help"),
}

class MainActivity : ComponentActivity() {
    private lateinit var sessionManager: CompanionSessionManager
    private lateinit var gamepadManager: AndroidGamepadManager

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        sessionManager = CompanionSessionHolder.get(this)
        gamepadManager = AndroidGamepadManager(
            context = this,
            onDeviceUpdate = { dev -> sessionManager.registerControllerDevice(dev) },
            onDeviceRemoved = { id -> sessionManager.disconnectControllerDevice(id) },
            onEvent = { ev -> sessionManager.enqueueControllerEvent(ev) },
        )
        val autoStart = intent?.getBooleanExtra("auto_start", false) == true
        if (autoStart) {
            sessionManager.startSessionIfIdle()
        }

        setContent {
            DroidBridgeTheme {
                DroidBridgeMobileApp(
                    sessionManager = sessionManager,
                    initialBypassWelcome = autoStart ||
                        sessionManager.uiState.value.status != CompanionSessionStatus.IDLE,
                )
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        if (intent.getBooleanExtra("auto_start", false)) {
            sessionManager.startSessionIfIdle()
        }
    }

    override fun onStart() {
        super.onStart()
        gamepadManager.start()
    }

    override fun onStop() {
        gamepadManager.stop()
        super.onStop()
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        if (gamepadManager.handleKeyEvent(event)) {
            return true
        }
        return super.dispatchKeyEvent(event)
    }

    override fun dispatchGenericMotionEvent(ev: MotionEvent): Boolean {
        if (gamepadManager.handleGenericMotionEvent(ev)) {
            return true
        }
        return super.dispatchGenericMotionEvent(ev)
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun DroidBridgeMobileApp(
    sessionManager: CompanionSessionManager,
    initialBypassWelcome: Boolean = false,
) {
    val state by sessionManager.uiState.collectAsState()
    var route by rememberSaveable {
        mutableStateOf(
            if (state.status == CompanionSessionStatus.CONNECTED) {
                CompanionRoute.SESSION
            } else if (initialBypassWelcome) {
                CompanionRoute.CONNECT
            } else {
                CompanionRoute.WELCOME
            },
        )
    }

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
                        label = { Text("Status") },
                    )
                    NavigationBarItem(
                        selected = route == CompanionRoute.CONTROLLER,
                        onClick = { route = CompanionRoute.CONTROLLER },
                        icon = { Icon(Icons.Default.Gamepad, contentDescription = null) },
                        label = { Text("Controller") },
                    )
                    NavigationBarItem(
                        selected = route == CompanionRoute.HELP,
                        onClick = { route = CompanionRoute.HELP },
                        icon = { Icon(Icons.Default.HelpOutline, contentDescription = null) },
                        label = { Text("Help") },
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
                    onContinue = {
                        sessionManager.startSessionIfIdle()
                        route = CompanionRoute.CONNECT
                    },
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

                CompanionRoute.CONTROLLER -> PhoneControllerScreen(
                    state = state,
                    onRegisterDevice = { dev -> sessionManager.registerControllerDevice(dev) },
                    onControllerEvent = { ev -> sessionManager.enqueueControllerEvent(ev) },
                    onReconnect = { sessionManager.startSessionIfIdle() },
                )

                CompanionRoute.HELP -> HelpAndDetailsScreen(
                    state = state,
                    onOpenWelcome = { route = CompanionRoute.WELCOME },
                )
            }
        }
    }
}
