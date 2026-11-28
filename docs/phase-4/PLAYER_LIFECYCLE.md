# DroidBridge V2 — Player Lifecycle & Dashboard Synchronization

## 1. Window Lifecycle State Machine

```
[Closed] ──open_player_window()──► [Starting] ──PLAYER_READY──► [Running]
   ▲                                                               │
   │                                                               ▼
   └── WindowEvent::Destroyed / close_player_window() ◄────────────┘
       (MirrorManager remains Streaming; ws_port preserved)
```

### Key Guarantees
1. **Duplicate-window prevention:** `open_player_window` checks `app.get_webview_window("player")`; if present, it calls `w.set_focus()` and returns the active `ws_port` without creating a second window.
2. **Closing Player preserves mirroring:** `WindowEvent::Destroyed` on `"player"` updates `PlayerManagerStatus` to `Closed` and emits `PLAYER_CLOSED` to `"main"`, without calling `MirrorManager::stop_mirroring()`.
3. **Reopening Player reuses session:** Reopening `"player"` reads `mirror.get_status().await.ws_port` and opens a new WebSocket to the existing `spawn_ws_broadcaster` port.
4. **Reload recovery:** Reloading `"player"` re-runs `PlayerApp`'s mount `syncMirror()`, restoring `mirror`, `controlStatus`, `profiles`, and persisted `DesktopSettings` (`showOverlays`, `overlayOpacity`, `playerSidebarOpen`) from SQLite.
5. **Graceful shutdown:** Closing `"main"` closes `"player"` if open (`on_window_event`), and `RunEvent::Exit` runs `input_for_exit.stop_blocking_on_exit()` and `mirror_for_exit.stop_blocking_on_exit()`.

## 2. Dashboard ↔ Player Synchronization

- **Immediate push events (`player://command`):**
  - `PLAYER_SESSION_AVAILABLE` (from `start_mirroring`)
  - `PLAYER_SESSION_ENDED` (from `stop_mirroring`)
  - `PLAYER_SET_OVERLAY_VISIBILITY` (from Dashboard `handleToggleOverlays`)
  - `PLAYER_SET_OVERLAY_OPACITY` (from Dashboard `handleChangeOverlayOpacity`)
- **Player → Dashboard events (`player://event`):**
  - `PLAYER_READY`, `PLAYER_CLOSED`, `PLAYER_ERROR`, `PLAYER_FPS_REPORT`
- **Deduplication:** Both Rust (`MessageDeduplicator`, 256-entry ring) and TypeScript (`seenMsgIdsRef`) discard duplicate `messageId`s and reject mismatched protocol versions.
