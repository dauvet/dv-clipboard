#!/usr/bin/env bash
set -euo pipefail

cd -- "$(dirname -- "${BASH_SOURCE[0]}")"

if [[ "$(uname -s)" != Darwin ]]; then
  echo "[ERROR] Run this script on macOS." >&2
  exit 1
fi

case "$(uname -m)" in
  arm64) target=aarch64-apple-darwin ;;
  x86_64) target=x86_64-apple-darwin ;;
  *) echo "[ERROR] Unsupported macOS architecture." >&2; exit 1 ;;
esac

built_app="src-tauri/target/$target/release/bundle/macos/DV-Clipboard.app"
output="$PWD/mac/DV-Clipboard.app"

echo "[1/3] Checking build dependencies..."
for tool in node npm cargo; do
  if ! command -v "$tool" >/dev/null; then
    echo "[ERROR] Install $tool before building." >&2
    exit 1
  fi
done

# A working Tauri CLI can survive a pull that introduces new frontend packages.
stamp="node_modules/.dv-clipboard-mac-build-lock"
fingerprint="$(node -e '
  const fs = require("node:fs");
  const hash = require("node:crypto").createHash("sha256");
  hash.update(process.arch);
  hash.update(fs.readFileSync("package.json"));
  hash.update(fs.readFileSync("package-lock.json"));
  console.log(hash.digest("hex"));
')"
if [[ ! -x node_modules/.bin/tauri || ! -f "$stamp" || "$(<"$stamp")" != "$fingerprint" ]] ||
   ! npm ls --depth=0 --include=dev >/dev/null 2>&1; then
  echo "  -> Installing build dependencies from package-lock.json..."
  npm ci --include=dev
  printf '%s\n' "$fingerprint" > "$stamp"
fi

echo "[2/3] Building DV-Clipboard for $target..."
npm run tauri -- build --target "$target" --bundles app

echo "[3/3] Exporting and verifying the app bundle..."
mkdir -p mac
staging="$(mktemp -d "$PWD/mac/.dv-clipboard.XXXXXX")"
trap 'rm -rf -- "$staging"' EXIT
staged_app="$staging/DV-Clipboard.app"
ditto "$built_app" "$staged_app"
xattr -cr "$staged_app" >/dev/null 2>&1 || true
if ! codesign --verify --deep --strict "$staged_app" >/dev/null 2>&1; then
  codesign --force --deep --sign - "$staged_app"
fi
codesign --verify --deep --strict "$staged_app"
rm -rf -- "$output"
mv -- "$staged_app" "$output"
printf '[SUCCESS] %s\n' "$output"
