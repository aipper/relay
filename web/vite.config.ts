import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { VitePWA } from "vite-plugin-pwa";
import { e2eMockPlugin } from "./vite-plugin-e2e-mock";

const disablePwa = process.env.RELAY_DISABLE_PWA === "1";
const useMock = process.env.RELAY_E2E_MOCK === "1";

// Dev-only: proxy API/WS to the relay backend so the browser can call same-origin
// and avoid CORS (the Rust server doesn't emit CORS headers in dev). Override
// the target via RELAY_DEV_PROXY_TARGET if the backend runs elsewhere.
const apiTarget = process.env.RELAY_DEV_PROXY_TARGET || "http://localhost:8787";

export default defineConfig({
  build: {
    // Prefer modern JS output to avoid downlevel private-field helpers that can be brittle in some environments.
    target: "es2022",
    // Include sourcemaps for debugging production deployments (personal-use friendly).
    sourcemap: true,
    // Work around occasional minifier issues in some environments; personal-use deploys can afford larger assets.
    minify: false,
  },
  plugins: [
    svelte(),
    useMock ? e2eMockPlugin() : null,
    VitePWA({
      disable: disablePwa,
      registerType: "autoUpdate",
      strategies: "injectManifest",
      srcDir: "src",
      filename: "sw.ts",
      manifest: {
        name: "relay",
        short_name: "relay",
        description: "远程 AI 编码工作台",
        start_url: "/",
        scope: "/",
        display: "standalone",
        background_color: "#0d1512",
        theme_color: "#0d1512",
        icons: [
          { src: "/icons/icon-192.png", sizes: "192x192", type: "image/png", purpose: "any" },
          { src: "/icons/icon-512.png", sizes: "512x512", type: "image/png", purpose: "any" },
          { src: "/icons/icon-maskable-512.png", sizes: "512x512", type: "image/png", purpose: "maskable" },
        ],
      },
      injectManifest: {
        globPatterns: ["**/*.{js,css,html,svg,png,ico,webmanifest}"],
      },
    }),
  ],
  server: {
    proxy: {
      "/health": apiTarget,
      "/auth": apiTarget,
      "/pair": apiTarget,
      "/push": apiTarget,
      "/hosts": apiTarget,
      "/sessions": apiTarget,
      "/server": apiTarget,
      "/ws": { target: apiTarget, ws: true },
    },
  },
});
