import { isTauri } from "./tauriEvents";
import { log } from "./log";
import { hasPrimaryModifier, isMacOS } from "./platform";

/**
 * Webview zoom on ⌘+/⌘−/⌘0 (Ctrl on Windows) for every Parley window,
 * persisted. Neither WKWebView nor WebView2 gives us a built-in page-zoom
 * shortcut, so we drive Tauri's setZoom ourselves.
 */

const KEY = "parley:zoom";
const MIN = 0.6;
const MAX = 1.8;
const STEP = 0.1;

function clamp(z: number): number {
  return Math.min(MAX, Math.max(MIN, Math.round(z * 10) / 10));
}

async function apply(zoom: number): Promise<void> {
  const { getCurrentWebview } = await import("@tauri-apps/api/webview");
  await getCurrentWebview().setZoom(zoom);
}

/** Install the shortcut listener and re-apply the saved zoom. Idempotent-ish
 *  (call once per window, from main.tsx). No-op in the browser. */
export function initZoomShortcuts(): void {
  if (!isTauri()) return;

  let zoom = clamp(Number.parseFloat(localStorage.getItem(KEY) ?? "1") || 1);
  if (zoom !== 1) {
    apply(zoom).catch((e) => log.warn("zoom: restore failed", { error: String(e) }));
  }

  window.addEventListener("keydown", (e) => {
    // Require the platform's primary modifier and reject the other one, so
    // ⌘/Ctrl+Alt+= and friends stay available to the app underneath.
    if (!hasPrimaryModifier(e) || e.altKey) return;
    if (isMacOS() ? e.ctrlKey : e.metaKey) return;
    if (e.key === "=" || e.key === "+") zoom = clamp(zoom + STEP);
    else if (e.key === "-") zoom = clamp(zoom - STEP);
    else if (e.key === "0") zoom = 1;
    else return;
    e.preventDefault();
    localStorage.setItem(KEY, String(zoom));
    apply(zoom).catch((e) => log.warn("zoom: apply failed", { error: String(e) }));
  });
}
