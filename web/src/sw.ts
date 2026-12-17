/// <reference lib="webworker" />

import { parsePushPayload } from "./lib/sw-push";

declare const self: ServiceWorkerGlobalScope & {
  __WB_MANIFEST: Array<{ url: string; revision?: string | null } | string>;
};

const PRECACHE_NAME = "relay-precache-v1";

self.addEventListener("install", (event) => {
  event.waitUntil((async () => {
    const cache = await caches.open(PRECACHE_NAME);
    const urls = self.__WB_MANIFEST.map((entry) => (typeof entry === "string" ? entry : entry.url));
    await Promise.all(urls.map(async (url) => {
      try {
        const response = await fetch(url, { cache: "reload" });
        if (response.ok) await cache.put(url, response);
      } catch {
        // Offline install is best effort; the app still runs online.
      }
    }));
    await self.skipWaiting();
  })());
});

self.addEventListener("activate", (event) => {
  event.waitUntil((async () => {
    const keys = await caches.keys();
    await Promise.all(keys.filter((k) => k !== PRECACHE_NAME).map((k) => caches.delete(k)));
    await self.clients.claim();
  })());
});

self.addEventListener("fetch", (event) => {
  const request = event.request;
  if (request.method !== "GET") return;
  const url = new URL(request.url);
  if (url.origin !== self.location.origin) return;
  event.respondWith((async () => {
    const cached = await caches.match(request);
    if (cached) return cached;
    try {
      return await fetch(request);
    } catch {
      if (request.mode === "navigate") {
        const shell = await caches.match("/index.html");
        if (shell) return shell;
      }
      throw new Error("offline");
    }
  })());
});

self.addEventListener("push", (event) => {
  let payload: unknown = null;
  try {
    payload = event.data ? event.data.json() : null;
  } catch {
    return;
  }
  const parsed = parsePushPayload(payload);
  if (!parsed) return;
  event.waitUntil((async () => {
    await self.registration.showNotification(parsed.title, {
      body: parsed.body,
      tag: parsed.tag,
      data: { navigate: parsed.navigate, ...parsed.data },
      icon: "/icons/icon-192.png",
      badge: "/icons/icon-192.png",
    });
    const nav = self.navigator as Navigator & { setAppBadge?: (count: number) => Promise<void> };
    if (typeof nav.setAppBadge === "function") {
      try {
        await nav.setAppBadge(parsed.appBadge);
      } catch {
        // Badging API is optional.
      }
    }
  })());
});

self.addEventListener("notificationclick", (event) => {
  event.notification.close();
  const rawData = event.notification.data as Record<string, unknown> | null | undefined;
  const navigate = typeof rawData?.navigate === "string" && rawData.navigate ? rawData.navigate : "/";
  event.waitUntil((async () => {
    const windows = await self.clients.matchAll({ type: "window", includeUncontrolled: true });
    for (const client of windows) {
      try {
        if (new URL(client.url).origin !== self.location.origin) continue;
      } catch {
        continue;
      }
      const windowClient = client as WindowClient;
      await windowClient.focus();
      try {
        await windowClient.navigate(navigate);
      } catch {
        windowClient.postMessage({ type: "relay.navigate", url: navigate });
      }
      return;
    }
    await self.clients.openWindow(navigate);
  })());
});

self.addEventListener("pushsubscriptionchange", (event) => {
  const change = event as Event & { waitUntil: (p: Promise<unknown>) => void };
  change.waitUntil((async () => {
    try {
      const cfgResponse = await fetch("/push/config", { credentials: "same-origin" });
      if (!cfgResponse.ok) return;
      const cfg = await cfgResponse.json() as { enabled?: boolean; public_key?: string | null };
      if (!cfg.enabled || !cfg.public_key) return;
      const subscription = await self.registration.pushManager.subscribe({
        userVisibleOnly: true,
        applicationServerKey: base64UrlToUint8Array(cfg.public_key) as unknown as BufferSource,
      });
      const json = subscription.toJSON();
      await fetch("/push/subscribe", {
        method: "POST",
        credentials: "same-origin",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ endpoint: json.endpoint, keys: json.keys }),
      });
    } catch {
      // Startup getSubscription() also re-posts; this handler is best effort.
    }
  })());
});

function base64UrlToUint8Array(value: string): Uint8Array {
  const normalized = value.replace(/-/g, "+").replace(/_/g, "/");
  const padded = normalized + "=".repeat((4 - (normalized.length % 4)) % 4);
  const binary = atob(padded);
  const out = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) out[i] = binary.charCodeAt(i);
  return out;
}
