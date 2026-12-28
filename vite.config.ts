import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwind from "@tailwindcss/vite";
export default defineConfig(({ isPreview }) => {
  const linux = process.platform === "linux";
  if (linux && !isPreview && !process.env.VITEST) {
    execFileSync(process.execPath, ["scripts/notices.mjs"], {
      stdio: "inherit",
    });
  }
  return {
    resolve: {
      alias: linux
        ? [
            {
              find: /^\.\.\/docs\/licenses\/dependencies\.txt(?=\?url$)/,
              replacement: fileURLToPath(
                new URL(
                  "./docs/licenses/dependencies-linux.txt",
                  import.meta.url,
                ),
              ),
            },
          ]
        : [],
    },
    plugins: [react(), tailwind()],
    clearScreen: false,
    server: { watch: { ignored: ["**/src-tauri/**"] } },
  };
});
