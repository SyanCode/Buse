import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 5173, strictPort: true },
  // WebView2 on Windows 11, and the WebKit versions of current macOS and Linux.
  build: { target: ["chrome120", "safari17"], chunkSizeWarningLimit: 900 },
  worker: { format: "es" },
  test: { include: ["src/**/*.test.ts"] },
});
