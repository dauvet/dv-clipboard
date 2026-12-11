import { execSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const rootDir = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const target = "x86_64-pc-windows-msvc";
const targetDir = path.resolve(rootDir, process.env.CARGO_TARGET_DIR || "src-tauri/target");
const releaseDir = path.join(targetDir, target, "release");
const outDir = path.join(rootDir, "win");
const dataDir = path.join(outDir, "data");

console.log("Building DV-Clipboard (Windows x64 portable)...");
execSync(`npm run tauri -- build --target ${target} --no-bundle`, {
  cwd: rootDir,
  env: { ...process.env, CARGO_TARGET_DIR: targetDir },
  stdio: "inherit",
});

const exeSrc = path.join(releaseDir, "dv-clipboard.exe");
if (!fs.existsSync(exeSrc)) {
  throw new Error(`Expected release executable not found at ${exeSrc}`);
}

fs.mkdirSync(outDir, { recursive: true });
fs.mkdirSync(dataDir, { recursive: true });

const exeDest = path.join(outDir, "dv-clipboard.exe");
fs.copyFileSync(exeSrc, exeDest);

// Copy any side-by-side runtime DLLs emitted next to the release binary (if present).
for (const entry of fs.readdirSync(releaseDir, { withFileTypes: true })) {
  if (entry.isFile() && entry.name.toLowerCase().endsWith(".dll")) {
    fs.copyFileSync(path.join(releaseDir, entry.name), path.join(outDir, entry.name));
  }
}

const sizeMb = (fs.statSync(exeDest).size / (1024 * 1024)).toFixed(2);
console.log(`\nPortable Windows build ready in: ${outDir}`);
console.log(`  - dv-clipboard.exe (${sizeMb} MB)`);
console.log(`  - data/ (database, settings, images, and WebView2 profile stored beside the exe)`);
