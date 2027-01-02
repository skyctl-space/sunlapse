# Signing and notarizing the Mac app

Status: **built, not yet run with a real Apple account.** Until the secrets below exist, nothing changes: the Mac app and its disk image are signed ad hoc, as before, with a warning in the log (`Apple signing secrets are not set: signing was skipped`). With all of them set, the workflow *Release* signs the Mac app with the Developer ID Application certificate (hardened runtime, secure timestamp), notarizes and staples it, makes the update archive again from the stapled app, and signs, notarizes and staples the disk image. Apple silicon only: there is no Intel Mac build (the owner's decision of 2027-01-02). Notarization itself could not be tried without the account; the rest was tried with a throwaway self-signed certificate (see [Tested and not tested](#tested-and-not-tested)).

The same scaffolding, with the same secret names, is in `skyctl-space/skyctl` and `skyctl-space/skyctl-imager` (their own `docs/releasing-macos-signing.md`). One Apple Developer account serves all three, and later iOS.

## What the owner does

One time, on the Mac, as the account holder.

1. **Join the Apple Developer Program** (developer.apple.com/programs, individual, paid yearly). Wait for the confirmation mail.
2. **Make the certificate.** Open *Keychain Access > Certificate Assistant > Request a Certificate From a Certificate Authority*. Your email, a common name (for example `SkyCtl signing`), *Saved to disk*, then Continue. This also makes the private key in your keychain.
3. At developer.apple.com/account > *Certificates, IDs & Profiles* > Certificates > **+**, choose **Developer ID Application** (not "Developer ID Installer", not "Apple Development"), upload the `.certSigningRequest`, download the `.cer`, double-click it to add it to the keychain. (Only the account holder can create a Developer ID certificate.)
4. **Export it as .p12.** In Keychain Access, *My Certificates*, expand "Developer ID Application: Your Name (TEAMID)" so the private key shows under it, select the certificate row, *File > Export Items*, format *Personal Information Exchange (.p12)*, set a strong password. Keep the file out of the repository.
5. **Make the App Store Connect API key.** appstoreconnect.apple.com > *Users and Access > Integrations > App Store Connect API > Team Keys > +*. Name `SkyCtl notary`, access **Developer** (or *App Manager*). Download the `AuthKey_XXXXXXXXXX.p8` (it can be downloaded once only). Note the **Key ID** (ten characters) and, at the top of the page, the **Issuer ID** (a UUID).
6. **Find the identity name and the team id:** `security find-identity -v -p codesigning` shows `"Developer ID Application: Your Name (ABCDE12345)"`; `ABCDE12345` is the team id.
7. **Set the secrets** in all three repositories (the names are the same in all of them). SunLapse's own update key (`TAURI_SIGNING_PRIVATE_KEY` and its password) is already there and is not touched.

```sh
for R in skyctl-space/skyctl skyctl-space/skyctl-imager skyctl-space/sunlapse; do
  base64 -i cert.p12 | gh secret set APPLE_CERTIFICATE -R "$R"
  gh secret set APPLE_CERTIFICATE_PASSWORD -R "$R"          # paste the .p12 password
  gh secret set APPLE_SIGNING_IDENTITY -R "$R" --body 'Developer ID Application: Your Name (ABCDE12345)'
  gh secret set APPLE_TEAM_ID -R "$R" --body 'ABCDE12345'
  gh secret set APPLE_API_KEY_ID -R "$R" --body 'XXXXXXXXXX'
  gh secret set APPLE_API_ISSUER -R "$R" --body 'xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx'
  gh secret set APPLE_API_KEY_P8 -R "$R" < AuthKey_XXXXXXXXXX.p8
done
```

8. **Try it before a release:** Actions > *Release* > Run workflow, branch `main`, system *Mac* (a hand-started run publishes nothing: it is the dry run). The Mac job signs and notarizes the app (a few minutes to a quarter of an hour at Apple), staples it, makes the update again, signs, notarizes and staples the disk image, starts the app once from both, and checks them with `spctl` (`source=Notarized Developer ID`). The installers are kept as the run's artifacts for a week. If Apple says no, the log prints Apple's own report file by file.
9. Delete `cert.p12` and the `.p8` from the disk when done (the `.p8` can not be downloaded again; keep it in a password manager if you want it). A secret can be rotated by setting it again.
10. After the first notarized release, edit the Mac line of [install.md](install.md) (the "Open Anyway" step goes away) and its sentence about macOS asking again after an update.

Rules: all of the five required secrets (`APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_API_KEY_ID`, `APPLE_API_ISSUER`, `APPLE_API_KEY_P8`) or none; some without the others fails the run naming the missing ones, so a half-set account never ships an unsigned release by accident. `APPLE_SIGNING_IDENTITY` is optional (the first Developer ID Application identity in the certificate is used), `APPLE_TEAM_ID` is optional (if set, the identity must be of that team). The secrets are read by one step (`scripts/macos-ci-signing.sh setup`) in `release.yml`, which keeps them in a temporary keychain and a key file in the runner's temp folder and removes both at the end (`if: always()`); later steps get them as `SKYCTL_*` variables, never as `APPLE_*`, because Tauri would act on `APPLE_CERTIFICATE` and `APPLE_API_*` itself and sign and notarize a second time. Signing is refused on a self-hosted runner (it would change that Mac's keychains).

## What is signed, and how

The Mac job of `release.yml` (Apple silicon, `macos-26`) does, with the secrets set:

1. `cargo tauri build` makes `SunLapse.app` and, for the updater, `SunLapse.app.tar.gz` and its signature, as it always did (ad hoc inside, the Tauri key on the archive).
2. `scripts/macos-sign.sh sign` finds **every Mach-O in the app by its magic number**, signs them deepest first (`--options runtime --timestamp`), then the app. No `--deep`. In `SunLapse.app` these are `Contents/MacOS/sunlapse-app` (the app's executable) and `Contents/MacOS/ffmpeg` (the bundled sidecar). `verify --signed` then checks each alone and the bundle.
3. `scripts/macos-notarize.sh` zips the app with `ditto`, `xcrun notarytool submit --wait` with the API key, prints Apple's log when the answer is not *Accepted*, then `stapler staple` and `validate`.
4. **The update archive is made again** from the stapled app (`tar -czf SunLapse.app.tar.gz SunLapse.app`, as the updater unpacks it) and signed again with the Tauri update key (`cargo tauri signer sign`, the same `TAURI_SIGNING_PRIVATE_KEY` as the build). The archive Tauri made before holds the ad hoc app and its signature no longer fits the new file, so both are replaced. The later job *Signatures of the updates* (`scripts/check-signatures.sh`) checks the new signature against the key in the app, as the app does, and `latest.json` is made from it.
5. `scripts/make-dmg.sh` puts the stapled app on the disk image. The image is signed (`codesign --timestamp`), notarized and stapled.
6. *Start it once* (`scripts/try-app.sh`) runs the app from the image and from the update archive; a last step asks Gatekeeper (`spctl`, `stapler validate`) about the image and the app taken out of it, and demands `source=Notarized Developer ID`.

Without the secrets none of steps 2 to 5 runs and the build is the ad hoc one as before. The temporary keychain and the key file are made by `scripts/macos-ci-signing.sh setup` and deleted by `cleanup` (`if: always()`). The app's own installer of updates (`crates/app/src/place.rs`) still removes the quarantine mark it finds; with a notarized app that is harmless.

## Entitlements

`crates/app/entitlements.plist` is **empty**, and is used for the app and the bundled ffmpeg. What was checked:

- `com.apple.security.get-task-allow`: never (a debugging entitlement; notarization refuses it; `verify` fails on it).
- `com.apple.security.cs.disable-library-validation`: **not added.** SunLapse loads no library of its own from outside the app: there are no plug-ins, no vendor camera or mount libraries (it works on files), and ffmpeg is a static program that is started as a separate process, not loaded. Library validation only restricts what a process loads into itself, and the web view runs in Apple's own process.
- `allow-jit`, `allow-unsigned-executable-memory`: no JIT in the Rust program.
- Apple Events, USB, Bluetooth, camera: not used; those entitlements belong to the App Sandbox, and the app is not sandboxed. Reading files on removable volumes is a TCC question (the dialog the install guide mentions); notarization does not change it, but a Developer ID signature keeps the answer across updates, which an ad hoc one (a new identity at every build) does not.

## What could still fail on the first real notarization

- The ffmpeg sidecar comes from a Python wheel and is not ours: if Apple's log names it (for example a missing secure timestamp or a deployment target), that is where to look; we sign it again with our identity, with the runtime and a timestamp.
- Tauri's `Info.plist` merge or the icon set: a missing key would show in Apple's log file by file.
- `timestamp.apple.com` not answering (four tries are made), notarization taking long (`--timeout 90m`), a secret pasted wrong (a `.p12` without its private key, a changed `.p8`), the keychain partition list on a changed runner image ("User interaction is not allowed" from `codesign`).
- The disk image built by `dmgbuild` being refused by `stapler` until the ticket has propagated (it is tried five times).
- An Apple silicon runner that is busy: the job may wait and be cancelled after 15 minutes without a runner; run it again.

## Tested and not tested

Tested (macOS, no Apple account): `scripts/test-macos-sign.sh` (a fake app and a bare program, ad hoc, then a throwaway self-signed certificate with the hardened runtime and a real Apple timestamp), which the *CI* workflow runs on the Mac job. **Not tested, because it needs the account:** the certificate import with a real `.p12`, the workflow steps that sign, notarize and staple the real `SunLapse.app` and the disk image, the new update archive and its signature from the stapled app (the command and the archive layout are from the Tauri documentation and the existing `try-app.sh`, and `check-signatures.sh` will catch a wrong one), and `spctl` saying "Notarized Developer ID".

## iOS

The same Apple Developer account serves iOS later; the Developer ID certificate above is for Mac apps outside the App Store only (iOS needs "Apple Distribution" and a provisioning profile).
