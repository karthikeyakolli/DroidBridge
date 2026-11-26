# DroidBridge V1 — Release Checklist

## 1. Pre-Release Integrity Checks

- [x] **No secrets or signing keys tracked**: `.gitignore` excludes `*.keystore`, `*.jks`, `*.p12`, `*.pfx`, `keystore.properties`, and local SQLite `.db` files; signing keystore lives outside version control.
- [x] **No credential logging/persistence**: Audited all `.rs`, `.ts`, `.tsx`, and `.kt` files — pairing codes and Wi-Fi pairing secrets remain RAM-only (`mock-companion-cli.ts` excluded as developer test CLI).
- [x] **SQLite schema versioning & upgrade safety**: `PRAGMA user_version = 2` tested migrating `v0` (`control_profiles` + `known_devices`) to `v2` (`app_settings`) with zero data loss and automatic backup recovery (`*.corrupt-*`) on corrupted DB files.
- [x] **Third-party licenses & notices**: Official `scrcpy v5.0.1` `LICENSE.txt` is bundled inside `resources/scrcpy/LICENSE.txt` and included in both MSI and NSIS packages.

## 2. Build & Verification Gates

- [x] `core/shared-types`: `npm run typecheck` passed.
- [x] `core/bridge-protocol`: `npm test` (`5/5`) and `rust/cargo test` (`3/3`) passed.
- [x] `apps/desktop` frontend: `npm run build` (`tsc --noEmit && vite build`) passed.
- [x] `apps/desktop/src-tauri`: `cargo test` (`31/31` unit) + `cargo test -- --ignored` (`2/2` live emulator) passed.
- [x] `apps/android`: `.\gradlew.bat testDebugUnitTest assembleDebug assembleRelease` passed; `apksigner verify` confirmed RSA-2048 signature on `app-release.apk`.
- [x] `apps/desktop`: `npm run tauri build` produced MSI (`26,238,976 B`) and NSIS (`22,169,220 B`) installers containing `droidbridge-desktop.exe`, `resources/scrcpy/*`, and `resources/android/droidbridge-mobile.apk`.

## 3. Release Artifact SHA256 Checksums

| Artifact | Size (Bytes) | SHA256 |
| --- | ---: | --- |
| `apps/desktop/src-tauri/target/release/bundle/msi/DroidBridge_0.1.0_x64_en-US.msi` | `26238976` | `38E8ADF70D069CA2AAECAFEBB27D073217AAFDF61CF4BED509B2B372F2530ED3` |
| `apps/desktop/src-tauri/target/release/bundle/nsis/DroidBridge_0.1.0_x64-setup.exe` | `22169220` | `6DB1099876183E774EAC974C1C2B74CD4F3A35A448B166B2971DC582EAB8604E` |
| `apps/desktop/src-tauri/target/release/droidbridge-desktop.exe` | `13871616` | `05CB38770EAD49F42DD3B96730A00BF109A67C853E05E90ACD886E4569E696D2` |
| `apps/android/app/build/outputs/apk/release/app-release.apk` | `10683534` | `B82C3D54A75CC39BBE83245B7706F3FECCDBAB414756290702D7EF94589B4A54` |
| `apps/desktop/src-tauri/resources/scrcpy/scrcpy.exe` (`v5.0.1`) | `766717` | `64BCEE493D9243DAB1E84093928014348738E31F3225E67558210E6B6CFB9CD6` |
| `apps/desktop/src-tauri/resources/scrcpy/adb.exe` (`37.0.1-15733141`) | `8273560` | `B4A6B455702684652CCCF7B46258B29E653538904359A58FD4931CF3EF286B3F` |

## 4. Windows Authenticode / Code Signing Status

- `droidbridge-desktop.exe`, `DroidBridge_0.1.0_x64_en-US.msi`, and `DroidBridge_0.1.0_x64-setup.exe` are currently **`NotSigned`** (`Get-AuthenticodeSignature`).
- **Expected behavior on end-user Windows PCs**: Microsoft Defender SmartScreen ("Windows protected your PC") will appear on first download/run unless the release artifacts are signed with a trusted Authenticode / EV code-signing certificate in CI before public distribution.
