import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

export default defineConfig({
  plugins: [svelte()],
  server: {
    // During dev, proxy /api to the locally running Rust server.
    proxy: {
      "/api": "http://127.0.0.1:7300",
    },
  },
  build: {
    outDir: "dist",
    emptyOutDir: true,
  },
});
