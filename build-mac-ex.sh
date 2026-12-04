#!/usr/bin/env bash
set -euo pipefail

cd -- "$(dirname -- "${BASH_SOURCE[0]}")"

if [[ "$(uname -s)" != Darwin ]]; then
  echo "[ERROR] Run this script on macOS." >&2
  exit 1
fi

APP_NAME="DV-Clipboard"
BUNDLE_ID="com.dvclipboard.app"
OUTPUT_APP="$PWD/mac/$APP_NAME.app"
INSTALL_DIR="$HOME/Applications"
INSTALL_APP="$INSTALL_DIR/$APP_NAME.app"
LSREGISTER="/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister"

NO_LAUNCH=0
for arg in "$@"; do
  case "$arg" in
    --no-launch) NO_LAUNCH=1 ;;
    *)
      echo "[ERROR] Unknown argument: $arg" >&2
      echo "Usage: $0 [--no-launch]" >&2
      exit 1
      ;;
  esac
done

is_app_running() {
  pgrep -f "$APP_NAME\\.app/Contents/MacOS/" >/dev/null 2>&1 \
    || pgrep -x "$APP_NAME" >/dev/null 2>&1 \
    || pgrep -x "dv-clipboard" >/dev/null 2>&1
}

echo "[1/5] Stopping running $APP_NAME (if any)..."
if is_app_running; then
  osascript -e "tell application id \"$BUNDLE_ID\" to quit" >/dev/null 2>&1 || true
  for _ in {1..20}; do
    if ! is_app_running; then
      break
    fi
    sleep 0.1
  done
  if is_app_running; then
    pkill -TERM -f "$APP_NAME\\.app/Contents/MacOS/" >/dev/null 2>&1 || true
    pkill -TERM -x "$APP_NAME" >/dev/null 2>&1 || true
    pkill -TERM -x "dv-clipboard" >/dev/null 2>&1 || true
    sleep 0.5
  fi
  if is_app_running; then
    pkill -KILL -f "$APP_NAME\\.app/Contents/MacOS/" >/dev/null 2>&1 || true
    pkill -KILL -x "$APP_NAME" >/dev/null 2>&1 || true
    pkill -KILL -x "dv-clipboard" >/dev/null 2>&1 || true
  fi
  echo "  -> Stopped running instance."
else
  echo "  -> Not running."
fi

echo "[2/5] Building $APP_NAME.app into $OUTPUT_APP..."
bash ./build-mac.sh
if [[ ! -d "$OUTPUT_APP" ]]; then
  echo "[ERROR] Expected bundle not found at $OUTPUT_APP" >&2
  exit 1
fi

echo "[3/5] Installing $APP_NAME.app into $INSTALL_DIR..."
mkdir -p "$INSTALL_DIR"
install_staging="$(mktemp -d "$INSTALL_DIR/.dv-clipboard.XXXXXX")"
trap 'rm -rf -- "$install_staging"' EXIT
staged_install="$install_staging/$APP_NAME.app"
ditto "$OUTPUT_APP" "$staged_install"
xattr -dr com.apple.quarantine "$staged_install" >/dev/null 2>&1 || true
codesign --verify --deep --strict "$staged_install"
rm -rf -- "$INSTALL_APP"
mv -- "$staged_install" "$INSTALL_APP"
rm -rf -- "$install_staging"
trap - EXIT

echo "[4/5] Resetting previous permissions and re-registering bundle..."
# Clear stale TCC entries from previous builds (ad-hoc signature changes on rebuild)
if tccutil reset Accessibility "$BUNDLE_ID" >/dev/null 2>&1; then
  echo "  -> Reset Accessibility permission for $BUNDLE_ID"
else
  echo "  -> Skipped Accessibility reset (not granted or restricted)"
fi
if tccutil reset ScreenCapture "$BUNDLE_ID" >/dev/null 2>&1; then
  echo "  -> Reset Screen Recording permission for $BUNDLE_ID"
else
  echo "  -> Skipped Screen Recording reset (not granted or restricted)"
fi

# Point LaunchServices to ~/Applications/DV-Clipboard.app instead of the repo copy
if [[ -x "$LSREGISTER" ]]; then
  "$LSREGISTER" -u "$OUTPUT_APP" >/dev/null 2>&1 || true
  "$LSREGISTER" -f "$INSTALL_APP" >/dev/null 2>&1 || true
fi

echo "[5/5] Done!"
printf '[SUCCESS] Built:     %s\n' "$OUTPUT_APP"
printf '[SUCCESS] Installed: %s\n' "$INSTALL_APP"
echo "[INFO] Previous Accessibility & Screen Recording permissions for $BUNDLE_ID were reset."
echo "[INFO] Grant them again when macOS prompts or in System Settings -> Privacy & Security."

if [[ "$NO_LAUNCH" -eq 0 ]]; then
  open "$INSTALL_APP"
fi
