function codeToPrimary(code: string, key: string): string | null {
  if (code === "Space" || key === " ") return "Space";
  if (code === "Tab") return "Tab";
  if (code === "Enter") return "Enter";
  if (code === "Backspace") return "Backspace";
  if (code === "Delete") return "Delete";
  if (code === "Insert") return "Insert";
  if (code === "Home") return "Home";
  if (code === "End") return "End";
  if (code === "PageUp") return "PageUp";
  if (code === "PageDown") return "PageDown";
  if (code === "ArrowLeft") return "Left";
  if (code === "ArrowRight") return "Right";
  if (code === "ArrowUp") return "Up";
  if (code === "ArrowDown") return "Down";
  if (code === "Semicolon") return ";";
  if (code === "Quote") return "'";
  if (code === "Comma") return ",";
  if (code === "Period") return ".";
  if (code === "Slash") return "/";
  if (code === "Backslash") return "\\";
  if (code === "Minus") return "-";
  if (code === "Equal") return "=";
  if (code === "BracketLeft") return "[";
  if (code === "BracketRight") return "]";
  if (code === "Backquote") return "`";
  if (/^F([1-9]|1[0-2])$/.test(code)) return code;
  if (/^Digit([0-9])$/.test(code)) return code.slice(5);
  if (/^Key([A-Z])$/.test(code)) return code.slice(3);
  if (!code && key.length === 1 && ",/".includes(key)) return key;
  if (key.length === 1 && /[a-zA-Z0-9]/.test(key)) return key.toUpperCase();
  return null;
}

export function eventToHotkey(event: KeyboardEvent): string | null {
  const primary = codeToPrimary(event.code, event.key);
  if (!primary) return null;
  if (!(event.ctrlKey || event.shiftKey || event.altKey || event.metaKey)) {
    return null;
  }
  const parts: string[] = [];
  if (event.ctrlKey) parts.push("Ctrl");
  if (event.shiftKey) parts.push("Shift");
  if (event.altKey) parts.push("Alt");
  if (event.metaKey) parts.push("Meta");
  parts.push(primary);
  return parts.join("+");
}

const mod =
  typeof navigator !== "undefined" && /mac|iphone|ipad|ipod/i.test(navigator.platform)
    ? "Meta"
    : "Ctrl";

export const shortcutDefaults = {
  find: mod + "+F",
  search: mod + "+K",
  searchAlternate: mod + "+Shift+F",
  newChat: mod + "+N",
  navigation: mod + "+B",
  review: mod + "+R",
  settings: mod + "+,",
  focus: mod + "+L",
  help: mod + "+/",
};

export type ShortcutAction = keyof typeof shortcutDefaults;
export const shortcutActions = Object.keys(shortcutDefaults) as ShortcutAction[];
export type ShortcutOverrides = Record<string, string>;

export function binding(action: ShortcutAction, overrides?: ShortcutOverrides) {
  return overrides?.[action] ?? shortcutDefaults[action];
}

export function boundAction(event: KeyboardEvent, overrides?: ShortcutOverrides) {
  const chord = eventToHotkey(event);
  if (chord) return shortcutActions.find((action) => binding(action, overrides) === chord);
}
