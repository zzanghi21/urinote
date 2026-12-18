# Releasing Urinote (Windows, Android)

How to cut a release, and what still has to be in place before the first public one.

## Readiness checklist

| Area | Item | Status |
|---|---|---|
| Stability | Rendering errors show a reload screen instead of a blank window (`ErrorBoundary`) | done |
| Stability | Rust panics are written to `urinote.log` before the app exits | done |
| Stability | DB copied to `backups/` before each version's first run (`db_backup.rs`) | done |
| Stability | CI: unit tests, Rust tests, desktop builds (Windows/macOS/Ubuntu), E2E on Ubuntu | E2E still non-blocking |
| Data | Windows: JSON backup/restore in Settings | done |
| Data | Android: Google system backup of notes (device key, logs and DB snapshots excluded) | done |
| Data | Android: JSON backup/restore through the system file picker | to do |
| Android | Release signing from `keystore.properties`, `npm run android:release` builds AAB + APK | done |
| Android | Exact reminders via `SCHEDULE_EXACT_ALARM` (Play does not allow `USE_EXACT_ALARM` for a notes app) | done |
| Android | Test on real phones: reminders, sharing with a PC on the same Wi-Fi, backup restore | owner |
| Windows | Code signing (SmartScreen warns on unsigned installers) | owner: decide |
| Both | Confirm the app icon as final; store graphics (Play feature graphic 1024×500, screenshots) | owner |
| Both | Privacy policy: [PRIVACY.md](../PRIVACY.md) | done |
| Play | Developer account, store listing, data safety form, content rating | owner |

## Version numbers

Set the same version in `uri-memo/package.json`, `uri-memo/src-tauri/Cargo.toml` and `uri-memo/src-tauri/tauri.conf.json`.
Android's `versionCode` is derived from it by Tauri (`major × 1000000 + minor × 1000 + patch`), so every Play upload needs a higher version.

## Windows

1. Push a tag: `git tag v1.0.0 && git push origin v1.0.0`.
2. The Release workflow builds the installers (NSIS `.exe`, `.msi`), signs the update files with the updater key (GitHub secrets `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`) and creates a **draft** release.
3. Install the draft's installer on a clean PC, check an update from the previous version, then publish the release. Publishing makes `latest.json` live: installed apps offer the update.

The updater key (`~/.tauri/urinote-updater.key` + `.password`) must be backed up offline. If it is lost, installed apps can never verify another update.

**Code signing.** Unsigned installers trigger a SmartScreen warning ("Windows protected your PC") until the download builds reputation. Options:
- An OV or EV code-signing certificate from a CA. The key has to live on a hardware token or a cloud HSM, so CI signing needs the CA's cloud signing service. Add the signing step to the workflow (Tauri `bundle.windows.signCommand`).
- Microsoft Store distribution, which takes care of trust for Store installs.

## Android

### One-time: the upload key

```powershell
keytool -genkeypair -v -keystore $HOME\urinote-upload.jks -alias upload -keyalg RSA -keysize 2048 -validity 10000
```

Keep the `.jks` file and its passwords outside the repository and back them up. With Play App Signing, Google holds the app signing key and this upload key can be reset through Play support if lost. A key used outside Play (APK downloads) can't be replaced: the next APK would not install over the old one.

Create `uri-memo/src-tauri/gen/android/keystore.properties` (gitignored):

```properties
storeFile=C:/Users/<you>/urinote-upload.jks
storePassword=...
keyAlias=upload
keyPassword=...
```

### Each release

```powershell
cd uri-memo
npm run android:release
```

This builds `app-universal-release.aab` (upload to Play) and a universal signed APK (direct installs) for arm64, armv7 and x86_64. Install the APK on a phone over the previous version before uploading, to catch signing or data-migration problems.

### Google Play

- A personal developer account created after November 2023 must run a closed test (at least 12 testers for 14 days) before it can publish to production.
- **Data safety**: the app collects and shares no user data; data is encrypted in transit (friend sharing over QUIC/TLS).
- **Permissions**: exact alarms are used for user-set reminders.
- **Privacy policy URL**: `https://github.com/zzanghi21/urinote/blob/main/PRIVACY.md`.
- Play requires a recent `targetSdk` each year; the Gradle project targets 37.

## After a release

- Ask users who report a problem for `urinote.log` (Windows: `%LOCALAPPDATA%\kr.urinote.app\logs`; the log never contains note contents).
- A broken DB migration can be rolled back from `backups/<previous version>-<time>/` next to `urinote.db`.
