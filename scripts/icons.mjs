// Package the supplied desktop artwork using the project's locked Tauri CLI.
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdtempSync, rmSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));
const icons = join(root, "src-tauri", "icons");
const dir = mkdtempSync(join(tmpdir(), "mymfc-icons-"));
try {
  for (const [source, outputs] of [
    ["mymfc_app_icon", ["icon.png", "icon.icns"]],
    ["mymfc_app_icon_square", ["icon.ico"]],
  ]) {
    const output = join(dir, source);
    execFileSync(
      process.execPath,
      [
        join(root, "node_modules", "@tauri-apps", "cli", "tauri.js"),
        "icon",
        join(icons, "source", source + ".png"),
        "--output",
        output,
      ],
      { stdio: "ignore" },
    );
    for (const name of outputs) {
      const generated = join(output, name);
      const destination = join(icons, name);
      if (process.argv.includes("--check")) {
        if (!readFileSync(generated).equals(readFileSync(destination))) {
          throw Error("Run npm run icons to refresh " + name);
        }
      } else copyFileSync(generated, destination);
    }
  }
} finally {
  rmSync(dir, { recursive: true, force: true });
}
