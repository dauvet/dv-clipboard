import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
// @ts-expect-error type error without @types/node package
import process from "node:process";
// @ts-expect-error type error without @types/node package
import { fileURLToPath } from "node:url";
import { mermaidGrammarModule, splitMermaidGrammar } from "./build/mermaid-grammar.ts";

const host = process.env.TAURI_DEV_HOST;

export default defineConfig(() => ({
  plugins: [react(), tailwindcss(), splitMermaidGrammar()],
  clearScreen: false,
  resolve: {
    alias: {
      "elkjs/lib/elk.bundled.js": fileURLToPath(new URL("./src/lib/mermaidElk.ts", import.meta.url)),
    },
  },
  optimizeDeps: {
    exclude: ["elkjs/lib/elk-worker.min.js?url&no-inline"],
  },
  build: {
    rolldownOptions: {
      output: {
        codeSplitting: {
          groups: [{ name: "mermaid-grammar", test: `\0${mermaidGrammarModule}` }],
        },
      },
    },
  },
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      ignored: ["**/src-tauri/**"],
    },
  },
}));
