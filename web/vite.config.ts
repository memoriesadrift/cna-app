import { svelte } from "@sveltejs/vite-plugin-svelte";
import { fileURLToPath } from "node:url";
import { VitePWA } from "vite-plugin-pwa";
import { defineConfig } from "vitest/config";

const mapData = fileURLToPath(new URL("../vendor/engine/vendor/cna/data/map", import.meta.url));

export default defineConfig({
  plugins: [
    svelte(),
    // Offline play: the service worker precaches the whole production build,
    // WASM included, as one versioned set, so JS and WASM cannot be mismatched.
    // A new build waits until the player accepts it (`src/pwa.ts`) or every
    // tab of the app has closed. `npm run dev` has no service worker.
    VitePWA({
      registerType: "prompt",
      // Registration is in `src/pwa.ts`: only the tab whose player accepts an update reloads.
      injectRegister: false,
      includeManifestIcons: false,
      manifest: {
        name: "Campaign for North Africa",
        short_name: "CNA",
        description: "The Campaign for North Africa, played against the computer or two at one screen.",
        lang: "en-GB",
        id: "/",
        start_url: "/",
        scope: "/",
        display: "standalone",
        theme_color: "#1f2a33",
        background_color: "#fbf8f0",
        icons: [
          { src: "icon-192.png", sizes: "192x192", type: "image/png" },
          { src: "icon-512.png", sizes: "512x512", type: "image/png" },
          { src: "icon-maskable-512.png", sizes: "512x512", type: "image/png", purpose: "maskable" },
        ],
      },
      workbox: {
        globPatterns: ["**/*.{html,js,css,wasm,png,svg}"],
        // The WASM is about 8.6 MB; Workbox's default limit is 2 MiB.
        maximumFileSizeToCacheInBytes: 16 * 1024 * 1024,
        cleanupOutdatedCaches: true,
        // The online-play server's paths must reach the network, not the app shell.
        navigateFallbackDenylist: [/^\/api\//, /^\/auth\//],
      },
    }),
  ],
  build: {
    // The 7 073-hex map JSON is in the main chunk by design (spec, Map drawing data).
    chunkSizeWarningLimit: 1500,
  },
  server: {
    // The map JSON is read straight from the submodule (spec, Decisions).
    fs: { allow: [".", mapData] },
  },
  test: {
    include: ["src/**/*.test.ts"],
  },
});
