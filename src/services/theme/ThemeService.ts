import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";

import { isLocalImagePath, resolveChatImageSrc } from "@/services/chat/localImageSrc";
import type { AppLanguage, ColorScheme } from "@/types/setting";
import {
  COLOR_SCHEME_CACHE_KEY,
  CUSTOM_THEMES_CACHE_KEY,
  isDarkTheme,
  normalizeColorScheme,
  readCachedColorScheme,
} from "./catalog";

import {
  THEME_CHANGE_EVENT,
  type CustomThemeConfig,
  type ThemeAppearanceInput,
  type ThemeChangeDetail,
  type ThemeState,
} from "./types";

export { THEME_CHANGE_EVENT };
export type { ThemeAppearanceInput, ThemeChangeDetail, ThemeState, ThemeId } from "./types";

const CUSTOM_STYLE_TAG_ID = "anya-custom-theme-sheet";

function rootElement(): HTMLElement {
  return document.documentElement;
}

/** WebView2 inverts paints when color-scheme is dark; appearance is CSS tokens only. */
export function documentColorScheme(_colorScheme: ColorScheme): "only light" {
  return "only light";
}

function cacheColorScheme(colorScheme: ColorScheme) {
  try {
    localStorage.setItem(COLOR_SCHEME_CACHE_KEY, colorScheme);
  } catch {
    // ignore quota / private mode
  }
}

function cacheCustomThemes(themes?: CustomThemeConfig[]) {
  if (!themes) return;
  try {
    // The boot cache only needs theme metadata. A pending data URI must never
    // duplicate wallpaper bytes in another JSON store before Rust saves it.
    const cached = themes.map((theme) => {
      if (!theme.background?.image?.startsWith("data:")) return theme;
      return { ...theme, background: { ...theme.background, image: undefined } };
    });
    localStorage.setItem(CUSTOM_THEMES_CACHE_KEY, JSON.stringify(cached));
  } catch {
    // ignore quota / private mode
  }
}

export function readCachedCustomThemes(): CustomThemeConfig[] {
  try {
    const raw = localStorage.getItem(CUSTOM_THEMES_CACHE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    const themes = parsed.filter(
      (theme): theme is CustomThemeConfig =>
        Boolean(theme) && typeof theme === "object" && typeof theme.id === "string",
    );
    if (!raw.includes("data:")) return themes;
    // An older cache may still embed wallpaper bytes. Keep the palette and
    // drop only the image, instead of forgetting every saved theme.
    const stripped = themes.map((theme) => {
      if (!theme.background?.image?.startsWith("data:")) return theme;
      return { ...theme, background: { ...theme.background, image: undefined } };
    });
    cacheCustomThemes(stripped);
    return stripped;
  } catch {
    return [];
  }
}

/** Parse hex or rgb color string to { r, g, b } in [0, 255] */
function parseRgbColor(color: string): { r: number; g: number; b: number } | null {
  const trimmed = color.trim();
  if (trimmed.startsWith("#")) {
    const hex = trimmed.slice(1);
    if (hex.length === 3) {
      return {
        r: parseInt(hex[0] + hex[0], 16),
        g: parseInt(hex[1] + hex[1], 16),
        b: parseInt(hex[2] + hex[2], 16),
      };
    }
    if (hex.length >= 6) {
      return {
        r: parseInt(hex.slice(0, 2), 16),
        g: parseInt(hex.slice(2, 4), 16),
        b: parseInt(hex.slice(4, 6), 16),
      };
    }
  }
  const rgbMatch = trimmed.match(/^rgba?\((\d+),\s*(\d+),\s*(\d+)/i);
  if (rgbMatch) {
    return {
      r: Math.max(0, Math.min(255, Number(rgbMatch[1]))),
      g: Math.max(0, Math.min(255, Number(rgbMatch[2]))),
      b: Math.max(0, Math.min(255, Number(rgbMatch[3]))),
    };
  }
  return null;
}

/** Compute WCAG relative luminance: 0 (black) to 1 (white). */
function getRelativeLuminance(r: number, g: number, b: number): number {
  const [rs, gs, bs] = [r / 255, g / 255, b / 255].map((c) =>
    c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4),
  );
  return 0.2126 * rs + 0.7152 * gs + 0.0722 * bs;
}

/** Compute contrast ratio between two colors (1 to 21). */
function getContrastRatio(
  fg: { r: number; g: number; b: number },
  bg: { r: number; g: number; b: number },
): number {
  const l1 = getRelativeLuminance(fg.r, fg.g, fg.b);
  const l2 = getRelativeLuminance(bg.r, bg.g, bg.b);
  const lighter = Math.max(l1, l2);
  const darker = Math.min(l1, l2);
  return (lighter + 0.05) / (darker + 0.05);
}

/** Mix two rgb colors with a weight for c1 (0..1). */
function mixColors(
  c1: { r: number; g: number; b: number },
  c2: { r: number; g: number; b: number },
  weight: number,
): string {
  const r = Math.round(c1.r * weight + c2.r * (1 - weight));
  const g = Math.round(c1.g * weight + c2.g * (1 - weight));
  const b = Math.round(c1.b * weight + c2.b * (1 - weight));
  return `#${r.toString(16).padStart(2, "0")}${g.toString(16).padStart(2, "0")}${b.toString(16).padStart(2, "0")}`;
}

/** Harmonize custom theme tokens with contrast protection and full-UI coverage. */
export function harmonizeCustomTheme(theme: CustomThemeConfig): Record<string, string> {
  const isDark = theme.mode === "dark";
  const tokens: Record<string, string> = { ...theme.tokens };

  // Leave typography, geometry, shadows and state colors to themes.css.
  const base = isDark ? "#151516" : "#f8f8f9";
  tokens["--peek-bg"] ||= base;
  const bg = parseRgbColor(tokens["--peek-bg"]) ?? parseRgbColor(base)!;
  const white = { r: 255, g: 255, b: 255 };
  const black = { r: 0, g: 0, b: 0 };
  tokens["--peek-sidebar"] ||= theme.tokens?.["--peek-bg"]
    ? mixColors(bg, black, isDark ? 0.72 : 0.972)
    : isDark
      ? "#0f0f10"
      : "#f1f1f2";
  tokens["--peek-surface"] ||= theme.tokens?.["--peek-bg"]
    ? mixColors(bg, white, isDark ? 0.965 : 0.35)
    : isDark
      ? "#1d1d1f"
      : "#ffffff";
  tokens["--peek-list-bg"] ||= tokens["--peek-surface"];
  const list = parseRgbColor(tokens["--peek-list-bg"]) ?? bg;
  tokens["--peek-composer-fill"] ||= isDark
    ? mixColors(list, white, 0.982)
    : tokens["--peek-list-bg"];
  tokens["--peek-interaction-fill"] ||= tokens["--peek-composer-fill"];
  tokens["--peek-input-bg"] ||= isDark
    ? mixColors(list, white, 0.964)
    : tokens["--peek-composer-fill"];
  tokens["--peek-user-bubble-bg"] ||= isDark
    ? mixColors(list, white, 0.937)
    : mixColors(list, black, 0.934);

  // Only choose a contrasting foreground when the author omitted it.
  function foreground(background: string, preferred: string) {
    const color = parseRgbColor(background);
    const text = parseRgbColor(preferred);
    if (!color || !text || getContrastRatio(text, color) >= 4.5) return preferred;
    return getContrastRatio(black, color) > getContrastRatio(white, color) ? "#000000" : "#ffffff";
  }
  tokens["--peek-text"] ||= foreground(tokens["--peek-list-bg"], isDark ? "#e8e8e8" : "#242424");
  tokens["--peek-icon"] ||= theme.tokens?.["--peek-text"] || (isDark ? "#e0e0e0" : "#242424");
  tokens["--peek-composer-text"] ||= foreground(
    tokens["--peek-composer-fill"],
    tokens["--peek-text"],
  );
  tokens["--peek-user-bubble-text"] ||= foreground(
    tokens["--peek-user-bubble-bg"],
    theme.tokens?.["--peek-text"] || (isDark ? "#f0f0f0" : "#1a1a1a"),
  );
  tokens["--peek-accent"] ||= isDark ? "#f5f5f5" : "#111111";
  tokens["--peek-accent-fg"] ||= foreground(
    tokens["--peek-accent"],
    isDark ? "#151516" : "#ffffff",
  );
  tokens["--peek-focus"] ||= tokens["--peek-accent"];
  tokens["--peek-send-active-bg"] ||= tokens["--peek-accent"];
  tokens["--peek-send-active-fg"] ||= foreground(
    tokens["--peek-send-active-bg"],
    tokens["--peek-accent-fg"],
  );
  tokens["--peek-primary-foreground"] ||= tokens["--peek-accent-fg"];

  const hasAssistantCard =
    (tokens["--peek-assistant-bg"] && tokens["--peek-assistant-bg"] !== "transparent") ||
    (tokens["--peek-assistant-border"] && tokens["--peek-assistant-border"] !== "transparent") ||
    (tokens["--peek-assistant-padding"] &&
      tokens["--peek-assistant-padding"] !== "0" &&
      tokens["--peek-assistant-padding"] !== "0px");
  if (hasAssistantCard && !tokens["--chat-reply-inset"]) {
    tokens["--chat-reply-inset"] = "0px";
  }
  return tokens;
}

const CUSTOM_PROP = /^--[a-zA-Z0-9-]+$/;

function cssAttributeValue(value: string): string {
  return value.replace(/\\/g, "\\\\").replace(/"/g, '\\"');
}

/** Keep one bad token from closing the rule and hiding every theme after it. */
function cssDeclarationValue(value: string): string {
  const first = value.split(";")[0] ?? "";
  const printable = Array.from(first, (ch) => (ch.charCodeAt(0) < 0x20 ? " " : ch)).join("");
  return printable
    .replace(/[{}]|<\/|\*\//g, " ")
    .replace(/\s+/g, " ")
    .trim();
}

function customThemeDeclarations(theme: CustomThemeConfig): string[] {
  const harmonized = harmonizeCustomTheme(theme);
  const declarations = Object.entries(harmonized).flatMap(([prop, val]) => {
    if (!CUSTOM_PROP.test(prop)) return [];
    const safe = cssDeclarationValue(String(val));
    return safe ? [`  ${prop}: ${safe};`] : [];
  });
  if (theme.background?.image && !isLocalImagePath(theme.background.image)) {
    const resolvedUrl = cssDeclarationValue(resolveChatImageSrc(theme.background.image));
    if (resolvedUrl) {
      declarations.push(`  --theme-bg-image: url(${JSON.stringify(resolvedUrl)});`);
    }
  }
  if (typeof theme.background?.opacity === "number" && Number.isFinite(theme.background.opacity)) {
    declarations.push(`  --theme-bg-opacity: ${theme.background.opacity};`);
  }
  if (typeof theme.background?.blur === "number" && Number.isFinite(theme.background.blur)) {
    declarations.push(`  --theme-bg-blur: ${theme.background.blur}px;`);
  }
  if (theme.background?.fit) {
    const fit = cssDeclarationValue(theme.background.fit);
    if (fit) declarations.push(`  --theme-bg-fit: ${fit};`);
  }
  return declarations;
}

export function ensureCustomThemeStyleSheet(themes: CustomThemeConfig[] = []): void {
  if (typeof document === "undefined") return;
  let styleEl = document.getElementById(CUSTOM_STYLE_TAG_ID) as HTMLStyleElement | null;
  if (!styleEl) {
    styleEl = document.createElement("style");
    styleEl.id = CUSTOM_STYLE_TAG_ID;
    document.head.appendChild(styleEl);
  }

  if (themes.length === 0) {
    styleEl.textContent = "";
    return;
  }

  // `[data-theme-mode]` beats the builtin light/dark palette, which uses the
  // same specificity as `html[data-theme="…"]` and otherwise covers custom themes.
  styleEl.textContent = themes
    .map((theme) => {
      const declarations = customThemeDeclarations(theme);
      if (!theme.id || declarations.length === 0) return "";
      const selector = `html[data-theme="${cssAttributeValue(theme.id)}"][data-theme-mode]`;
      return `${selector} {\n${declarations.join("\n")}\n}`;
    })
    .filter(Boolean)
    .join("\n\n");
}

function applyDocumentColorScheme(colorScheme: ColorScheme, glass: boolean) {
  const root = rootElement();
  const body = document.body;
  const scheme = documentColorScheme(colorScheme);

  if (root.classList.contains("peek-window") || glass) {
    root.style.colorScheme = "normal";
    root.style.background = "transparent";
    if (body) {
      body.style.colorScheme = scheme;
      body.style.background = "transparent";
    }
    return;
  }

  root.style.colorScheme = scheme;
  root.style.removeProperty("background");
  if (body) {
    body.style.removeProperty("color-scheme");
    body.style.removeProperty("background");
  }
}

function colorSchemeInlineMatches(colorScheme: ColorScheme, glass: boolean): boolean {
  const root = rootElement();
  const scheme = documentColorScheme(colorScheme);
  if (root.classList.contains("peek-window") || glass) {
    return root.style.colorScheme === "normal" && document.body?.style.colorScheme === scheme;
  }
  return root.style.colorScheme === scheme && !document.body?.style.colorScheme;
}

function scheduleColorSchemeRebind(colorScheme: ColorScheme, glass: boolean) {
  const rebind = () => applyDocumentColorScheme(colorScheme, glass);
  requestAnimationFrame(() => {
    requestAnimationFrame(() => {
      rebind();
      void rootElement().offsetHeight;
    });
  });
  window.setTimeout(rebind, 50);
}

/** Read resolved CSS custom property from the document root. */
export function readThemeToken(name: string, fallback = ""): string {
  const value = getComputedStyle(rootElement()).getPropertyValue(name).trim();
  return value || fallback;
}

export function readThemeState(): ThemeState {
  const root = rootElement();
  const themeId = normalizeColorScheme(root.dataset.theme);
  const customThemes = readCachedCustomThemes();
  return {
    themeId,
    language: (root.lang as AppLanguage) || "zh-CN",
    chromeFrostedGlass: root.classList.contains("chrome-frosted-glass"),
    isDark: isDarkTheme(themeId, customThemes),
  };
}

function dispatchThemeChange(detail: ThemeChangeDetail) {
  window.dispatchEvent(new CustomEvent(THEME_CHANGE_EVENT, { detail }));
}

/** Apply theme by setting html[data-theme]. Does not use a `.dark` class. */
export function applyThemeAppearance(input: ThemeAppearanceInput): ThemeState {
  const explicitThemes = input.customThemes;
  let customThemes: CustomThemeConfig[];
  if (explicitThemes) {
    customThemes = explicitThemes;
    cacheCustomThemes(explicitThemes);
    ensureCustomThemeStyleSheet(explicitThemes);
  } else {
    customThemes = readCachedCustomThemes();
    const sheet = document.getElementById(CUSTOM_STYLE_TAG_ID) as HTMLStyleElement | null;
    // A boot paint may omit the theme list. Do not wipe a sheet that settings
    // already installed when that cache is missing or still holds wallpaper bytes.
    if (!sheet?.textContent && customThemes.length > 0) {
      ensureCustomThemeStyleSheet(customThemes);
    }
  }

  const themeId = normalizeColorScheme(input.colorScheme);
  const language = input.language;
  const glass =
    input.chromeFrostedGlass ?? rootElement().classList.contains("chrome-frosted-glass");

  cacheColorScheme(themeId);

  const root = rootElement();
  const unchanged =
    root.dataset.theme === themeId &&
    root.lang === language &&
    root.classList.contains("chrome-frosted-glass") === glass &&
    colorSchemeInlineMatches(themeId, glass);

  applyDocumentColorScheme(themeId, glass);

  const isDark = isDarkTheme(themeId, customThemes);

  if (!unchanged) {
    root.lang = language;
    root.dataset.theme = themeId;
    root.dataset.themeMode = isDark ? "dark" : "light";
    root.classList.remove("dark");
  }

  applyDocumentColorScheme(themeId, glass);
  scheduleColorSchemeRebind(themeId, glass);

  const state: ThemeState = {
    themeId,
    language,
    chromeFrostedGlass: glass,
    isDark,
  };
  dispatchThemeChange(state);
  return state;
}

/** Boot hint before settings IPC returns (matches index.html splash). */
export function bootstrapThemeAppearance(language: AppLanguage = "zh-CN"): ThemeAppearanceInput {
  return {
    colorScheme: readCachedColorScheme(),
    language,
    chromeFrostedGlass: false,
  };
}

export function isWorkbenchWindow(): boolean {
  try {
    return getCurrentWebviewWindow().label === "workbench";
  } catch {
    return false;
  }
}
