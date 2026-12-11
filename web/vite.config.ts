import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import tailwindcss from "@tailwindcss/vite";

// In development the API is a running `kv serve` (cargo kv serve); Vite
// proxies it, so the app always talks to its own origin (D40).
export default defineConfig({
  plugins: [svelte(), tailwindcss()],
  server: {
    proxy: { "/api": process.env.KM_SERVER ?? "http://127.0.0.1:7878" },
    // The logo lives in the repository's assets/logo.
    fs: { allow: [".", "../assets/logo"] },
  },
});
