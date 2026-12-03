// Builds a release Lodestone and copies the standalone exe to the project root.
import { spawnSync } from "node:child_process";
import { copyFileSync, statSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { join } from "node:path";

const root = fileURLToPath(new URL("..", import.meta.url));
const build = spawnSync("npx", ["tauri", "build", "--no-bundle"], { cwd: root, stdio: "inherit", shell: true });
if (build.status !== 0) process.exit(build.status ?? 1);

const source = join(root, "src-tauri", "target", "release", "lodestone.exe");
const target = join(root, "Lodestone.exe");
try {
  copyFileSync(source, target);
} catch (e) {
  if (e.code === "EBUSY" || e.code === "EPERM") {
    console.error("\nCouldn't replace Lodestone.exe — close Lodestone and run the build again.");
    process.exit(1);
  }
  throw e;
}
console.log(`\nBuilt ${target} (${(statSync(target).size / 1048576).toFixed(1)} MB)`);
