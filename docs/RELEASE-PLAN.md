# Exodium v1.0 Release Plan

*Written 2026-07-12 from a 7-agent audit at v0.6.9, trimmed 2026-10-02 at v0.15.1. The original phase-by-phase checklist is in the git history of this file; what follows is what is still true.*

## Done since the audit

All five phases of the audit have shipped between 0.7 and 0.15:

- **Correctness blockers:** torrent-file matching anchored on a path boundary, a catalogue upgrade path (`CATALOG_VERSION` + `refresh_catalog`), cross-collection placeholder cleanup, fastresume hydration, the uninstall / re-download loop, startup errors as dialogs.
- **Audio:** MT-32 / SoundCanvas assets fetched from the user's own torrent, ECE config keys translated for Staging; field-verified.
- **UX and hardening:** stall feedback, empty states, single instance, disk-space preflight, asset scope and CSP, GPL staging, in-app eXoDOS attribution.
- **Seeding:** opt-in during setup and changeable in Settings, never silent.
- **CI and tests:** `ci.yml` on push and pull request (vitest, `cargo test`, typecheck, clippy), release workflow with all three installers, a Linux and a Windows lab VM for end-to-end runs.
- **eXo approval** for the redistribution surface was received on 2026-07-13.

## Still open before v1.0

1. **Code signing and notarization.** macOS: CI signs and notarizes (`build.yml`, step "Enable macOS signing and notarization"; the secrets `APPLE_CERTIFICATE` and `APPLE_CERTIFICATE_PASSWORD` for a dedicated Developer ID Application certificate, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD` (app-specific), `APPLE_TEAM_ID`). Tauri notarizes and staples the app before it makes the DMG and the updater tarball, so the tarball is notarized too. This has not run on CI yet: after the first draft release check it before publishing:

   ```bash
   gh release download <tag> -p '*.dmg' && hdiutil attach Exodium_*.dmg
   spctl --assess --type execute -vv /Volumes/Exodium/Exodium.app   # expect: Notarized Developer ID
   ```

   If the step could not sign (secrets missing or an error), build the DMG on the maintainer's Mac with `scripts/sign-macos.sh` and replace it: `gh release upload <tag> <dmg> --clobber`, once under its own name and once as `Exodium-macos-aarch64.dmg`. The certificate expires 2027-12-29; the p12 for CI was built with `openssl pkcs12 -export -keypbe PBE-SHA1-3DES -certpbe PBE-SHA1-3DES -macalg sha1` because macOS rejects OpenSSL 3's default MAC. Windows is not signed and shows a SmartScreen warning.
2. **eXoWin9x on Windows** has not been run end to end (extracted-tree resolution, npcap, the Wi-Fi probe, parent-VHD case aliases).
3. **Linux items that need an unlocked desktop session:** resolver order in the running app (pack vs system DOSBox-X), the network row in Settings, the Flatpak fallback, auto-queue plus the activity badge.
4. **Catalogue updates for new eXo releases** need the merge import (match old rows to new by shortcode, carry user state across) before any "new release available" notice makes sense. Tracked in #18.
5. **Native x86_64 Linux run of the ScummVM AppImages**, tracked in #29.

## Deferred past v1.0

From the audit's post-release list, not re-checked since: keyboard navigation for game cards and a focus trap in the detail panel.
