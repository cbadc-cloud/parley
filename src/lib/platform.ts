/**
 * Which desktop Parley is running on, for the handful of places where the UI
 * has to say something platform-specific: the primary modifier key (⌘ vs Ctrl),
 * the key-cap symbols in the voice-typing picker, and the permission copy.
 *
 * Read from the user-agent rather than `@tauri-apps/plugin-os` deliberately —
 * this is needed synchronously during render and at keydown time, and the OS
 * plugin's `platform()` is async (and would be another dependency for one
 * string). The webview's UA is authoritative for the host OS in both WKWebView
 * and WebView2.
 */

function ua(): string {
  return typeof navigator === "undefined" ? "" : navigator.userAgent;
}

export function isWindows(): boolean {
  return /Windows|Win32|Win64/i.test(ua());
}

export function isMacOS(): boolean {
  // Guard on "not Windows" too: WebView2 UA strings mention "Mac OS X" in the
  // legacy compatibility token on some builds.
  return !isWindows() && /Mac OS X|Macintosh/i.test(ua());
}

/**
 * Whether a keyboard event carries the platform's primary shortcut modifier —
 * ⌘ on macOS, Ctrl everywhere else.
 */
export function hasPrimaryModifier(e: KeyboardEvent): boolean {
  return isMacOS() ? e.metaKey : e.ctrlKey;
}

/** Display label for the primary modifier, for inline help text. */
export function primaryModifierLabel(): string {
  return isMacOS() ? "⌘" : "Ctrl";
}

/**
 * Key-cap symbols for the shortcut recorder. macOS uses the glyphs everyone
 * recognises there; Windows spells the modifiers out, since ⌥/⌃ mean nothing to
 * a Windows user and Alt/Ctrl/Win are what the keyboard is actually labelled.
 */
export function modifierSymbols(): Record<string, string> {
  return isMacOS()
    ? { super: "⌘", control: "⌃", alt: "⌥", shift: "⇧" }
    : { super: "Win", control: "Ctrl", alt: "Alt", shift: "Shift" };
}

/** The out-of-the-box push-to-talk trigger, rendered for this platform. */
export function altSpaceLabel(): string {
  return isMacOS() ? "⌥ Space" : "Alt Space";
}
