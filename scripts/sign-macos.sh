#!/usr/bin/env bash
# Build, sign, notarize and staple the macOS app locally.
#
#   scripts/sign-macos.sh [--skip-build] [--skip-notarize]
#
# Needs, on this Mac only (nothing of it goes into the repo or CI):
#   - the "Developer ID Application" identity in the login keychain
#   - a notarytool keychain profile:
#       xcrun notarytool store-credentials exodium-notary --apple-id <id> --team-id <team>
#
# Override with SIGNING_IDENTITY and NOTARY_PROFILE. Tauri signs the app and
# the bundled DOSBox Staging with the hardened runtime; notarization is done
# here because Tauri's own needs the Apple ID password in the environment,
# whereas the profile keeps it in the keychain.
#
# This builds the app and the DMG only. A release's updater tarball comes from
# CI (it needs the minisign key), and is signed but not stapled: stapling
# would change the bytes that signature covers.

set -euo pipefail

IDENTITY="${SIGNING_IDENTITY:-Developer ID Application: Thomas Vollstädt (83K59WU8WG)}"
PROFILE="${NOTARY_PROFILE:-exodium-notary}"
BUILD=1
NOTARIZE=1
for arg in "$@"; do
  case "$arg" in
    --skip-build) BUILD=0 ;;
    --skip-notarize) NOTARIZE=0 ;;
    *) echo "unknown option: $arg"; exit 2 ;;
  esac
done

[[ "$(uname -s)" == "Darwin" ]] || { echo "macOS only"; exit 1; }
cd "$(dirname "$0")/.."

security find-identity -v -p codesigning | grep -qF "$IDENTITY" \
  || { echo "signing identity not in the keychain: $IDENTITY"; exit 1; }
if [[ "$NOTARIZE" -eq 1 ]]; then
  xcrun notarytool history --keychain-profile "$PROFILE" >/dev/null 2>&1 \
    || { echo "notarytool profile '$PROFILE' missing or invalid (see the header of this script)"; exit 1; }
fi

if [[ "$BUILD" -eq 1 ]]; then
  # Without these, Tauri would try to notarize with its own variables.
  unset APPLE_ID APPLE_PASSWORD APPLE_TEAM_ID APPLE_API_KEY APPLE_API_ISSUER APPLE_API_KEY_PATH
  # No updater artifacts: their minisign key is a CI secret, and the updater
  # tarball for a release comes from CI.
  APPLE_SIGNING_IDENTITY="$IDENTITY" pnpm tauri build --bundles app,dmg \
    --config '{"bundle":{"createUpdaterArtifacts":false}}'
fi

BUNDLE=src-tauri/target/release/bundle
APP="$(ls -d "$BUNDLE"/macos/*.app | head -1)"
DMG="$(ls "$BUNDLE"/dmg/*.dmg | head -1)"

echo "== signature"
codesign --verify --deep --strict --verbose=2 "$APP"
details="$(codesign -dv --verbose=2 "$APP" 2>&1)"
grep -E "Authority=Developer ID Application|TeamIdentifier|flags=" <<<"$details"
grep -q "flags=.*runtime" <<<"$details" || { echo "hardened runtime is not set"; exit 1; }

# Without allow-jit the hardened runtime refuses the dynamic core its code
# cache and DOSBox aborts mid-game; neither notarization nor spctl notices.
echo "== DOSBox JIT"
SIDECAR="$PWD/$APP/Contents/MacOS/dosbox-staging"
entitlements="$(codesign -d --entitlements - --xml "$SIDECAR" 2>/dev/null)"
grep -q "com.apple.security.cs.allow-jit" <<<"$entitlements" \
  || { echo "dosbox-staging lacks the allow-jit entitlement"; exit 1; }
PROBE="$(mktemp -d)"
( cd "$PROBE" && SDL_VIDEODRIVER=dummy SDL_AUDIODRIVER=dummy "$SIDECAR" \
    --noprimaryconf --nolocalconf --set core=dynamic --set output=texture -c exit >log 2>&1 ) \
  || { tail -3 "$PROBE/log"; echo "dosbox-staging does not start with core=dynamic"; exit 1; }
rm -rf "$PROBE"
echo "core=dynamic starts"

if [[ "$NOTARIZE" -eq 1 ]]; then
  echo "== notarize $(basename "$DMG")"
  codesign --force --timestamp --sign "$IDENTITY" "$DMG"
  xcrun notarytool submit "$DMG" --keychain-profile "$PROFILE" --wait
  xcrun stapler staple "$DMG"
  # The ticket covers the app inside the DMG; attach it to the loose app too.
  xcrun stapler staple "$APP"
fi

echo "== Gatekeeper"
spctl --assess --type execute --verbose=2 "$APP"
if [[ "$NOTARIZE" -eq 1 ]]; then
  spctl --assess --type open --context context:primary-signature --verbose=2 "$DMG"
fi
echo "done: $DMG"
