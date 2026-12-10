import { resolve } from "node:path";

import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

import { catalogWords } from "./catalog-words.ts";
import { firstLook } from "./first-look.ts";
import { joinedGroup } from "./joined-chunk.ts";
import { readPorts, repoRoot } from "./ports.ts";
import { serverPathPattern } from "./server-paths.ts";

/**
 * The two modules the page editor shares with the search bar and other lazy screens: the toolbar of React Aria and the
 * offsets of the text of the search language. Left alone, the build puts them into one common chunk with about 50 KB of
 * what only those screens need, which the editor would then load too (PERF-04, its own budget). In a small chunk of
 * their own, each screen loads them once and nothing else with them.
 */
const editorShared = {
  name: "editor-shared",
  test: /react-aria-components[\\/]dist[\\/]private[\\/]Toolbar|react-aria[\\/]dist[\\/]private[\\/]toolbar[\\/]|wasm-search[\\/]src[\\/]offsets/u,
  includeDependenciesRecursively: false,
};

const ports = readPorts();
const host = "127.0.0.1";

export default defineConfig({
  plugins: [react(), catalogWords(), ...firstLook()],
  root: resolve(import.meta.dirname, "../app"),
  cacheDir: resolve(repoRoot, "node_modules/.vite"),
  server: {
    host,
    port: ports.web,
    strictPort: true,
    // The browser app reaches the server on its own origin, as it does when the server serves it.
    // The browser's `Host` stays, so the server's origin check sees the same host as in `Origin`.
    // The addresses are the ones the server answers itself, read from its router (server-paths.ts).
    proxy: {
      [serverPathPattern()]: {
        target: `http://${host}:${String(ports.server)}`,
        changeOrigin: false,
      },
    },
  },
  preview: { host, port: ports.webPreview, strictPort: true },
  css: { modules: { localsConvention: "camelCaseOnly" } },
  // The manifest lists what the first page loads; PERF-BUNDLE measures it.
  build: {
    outDir: "dist",
    emptyOutDir: true,
    manifest: true,
    // The features every signed-in first page waits for are one file (`joined-chunk.ts`).
    rolldownOptions: { output: { codeSplitting: { groups: [joinedGroup(), editorShared] } } },
  },
});
