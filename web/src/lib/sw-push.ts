export type ParsedPushPayload = {
  title: string;
  body: string;
  navigate: string;
  tag?: string;
  appBadge: number;
  data: Record<string, unknown>;
};

/** Parse the canonical Declarative Web Push JSON. Missing title/navigate or a
 *  wrong web_push marker returns null so the SW never calls showNotification
 *  on a malformed/silent push. */
export function parsePushPayload(input: unknown): ParsedPushPayload | null {
  if (!input || typeof input !== "object") return null;
  const payload = input as Record<string, unknown>;
  if (payload.web_push !== 8030) return null;
  const notification = payload.notification;
  if (!notification || typeof notification !== "object") return null;
  const n = notification as Record<string, unknown>;
  const title = typeof n.title === "string" ? n.title.trim() : "";
  const navigate = typeof n.navigate === "string" ? n.navigate.trim() : "";
  if (!title || !navigate) return null;
  const body = typeof n.body === "string" ? n.body : "";
  const tag = typeof n.tag === "string" ? n.tag : undefined;
  const appBadge = typeof n.app_badge === "number" && Number.isFinite(n.app_badge) ? Math.max(0, Math.floor(n.app_badge)) : 0;
  const data = n.data && typeof n.data === "object" && !Array.isArray(n.data)
    ? (n.data as Record<string, unknown>)
    : {};
  return { title, body, navigate, tag, appBadge, data };
}
