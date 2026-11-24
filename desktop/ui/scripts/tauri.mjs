// Runs the Tauri CLI from desktop/src-tauri (where tauri.conf.json lives) so
// `npm run tauri dev|build` works from desktop/ui.
import { spawnSync } from "node:child_process";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
const require = createRequire(import.meta.url);
const cli = require.resolve("@tauri-apps/cli/tauri.js");
const cwd = fileURLToPath(new URL("../../src-tauri", import.meta.url));
const r = spawnSync(process.execPath, [cli, ...process.argv.slice(2)], { cwd, stdio: "inherit" });
if (r.error) { console.error(r.error.message); process.exit(1); }
if (r.signal) process.kill(process.pid, r.signal);
process.exit(r.status ?? 1);
