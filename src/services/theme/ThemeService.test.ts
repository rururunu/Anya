/** @vitest-environment jsdom */
import { beforeEach, describe, expect, it, vi } from "vitest";

import { COLOR_SCHEME_CACHE_KEY, CUSTOM_THEMES_CACHE_KEY } from "@/services/theme/catalog";

import {
  applyThemeAppearance,
  harmonizeCustomTheme,
  readCachedCustomThemes,
  readThemeState,
  THEME_CHANGE_EVENT,
} from "./ThemeService";

vi.mock("@/services/overlay/appearance", () => ({
  applyChromeFrostedGlass: vi.fn().mockResolvedValue(undefined),
}));

describe("ThemeService", () => {
  it.each([
    ["light", "#f8f8f9", "#f1f1f2", "#ffffff", "#111111"],
    ["dark", "#151516", "#0f0f10", "#212123", "#f5f5f5"],
  ] as const)(
    "uses the built-in %s palette and inherits bubble styling",
    (mode, bg, sidebar, composer, accent) => {
      const tokens = harmonizeCustomTheme({ id: "custom", name: "Custom", mode, tokens: {} });
      expect(tokens).toMatchObject({
        "--peek-bg": bg,
        "--peek-sidebar": sidebar,
        "--peek-composer-fill": composer,
        "--peek-accent": accent,
        "--peek-send-active-bg": accent,
      });
      expect(tokens["--peek-user-bubble-border"]).toBeUndefined();
      expect(tokens["--peek-user-bubble-shadow"]).toBeUndefined();
    },
  );

  it("carries an accent into focus and send states with readable text", () => {
    const tokens = harmonizeCustomTheme({
      id: "custom",
      name: "Custom",
      mode: "light",
      tokens: { "--peek-accent": "#509c89", "--peek-composer-fill": "#181818" },
    });
    expect(tokens).toMatchObject({
      "--peek-focus": "#509c89",
      "--peek-send-active-bg": "#509c89",
      "--peek-send-active-fg": "#000000",
      "--peek-composer-text": "#ffffff",
    });
  });

  it("keeps explicit colors even when contrast is low or actions differ from the accent", () => {
    const tokens = {
      "--peek-bg": "#ffffff",
      "--peek-text": "#ffffff",
      "--peek-muted": "#eeeeee",
      "--peek-send-active-bg": "#123456",
      "--peek-send-active-fg": "#abcdef",
      "--peek-primary-foreground": "#654321",
    };
    expect(
      harmonizeCustomTheme({ id: "custom", name: "Custom", mode: "light", tokens }),
    ).toMatchObject(tokens);
  });
  it("preserves independently configured region colors", () => {
    const regions = {
      "--peek-bg": "#EDEDF0",
      "--peek-sidebar": "#E6E6EA",
      "--peek-list-bg": "#FFFFFF",
      "--peek-surface": "#F5F5F7",
      "--peek-composer-fill": "#FEFEFE",
      "--peek-interaction-fill": "#F2F2F7",
      "--peek-input-bg": "#FAFAFA",
      "--peek-user-bubble-bg": "#E3EEFF",
      "--peek-user-bubble-text": "#142844",
      "--peek-user-bubble-border": "#A8BDDC",
      "--peek-composer-text": "#243224",
      "--peek-composer-border": "#B9CABA",
    };
    expect(
      harmonizeCustomTheme({ id: "custom-mac", name: "Mac", mode: "light", tokens: regions }),
    ).toMatchObject(regions);
  });
  beforeEach(() => {
    document.documentElement.lang = "zh-CN";
    document.documentElement.dataset.theme = "light";
    document.documentElement.classList.remove("dark", "chrome-frosted-glass");
    document.documentElement.style.removeProperty("color-scheme");
    document.documentElement.style.removeProperty("background");
    document.body.style.removeProperty("color-scheme");
    document.body.style.removeProperty("background");
    localStorage.clear();
    vi.useRealTimers();
  });

  it("applies dark theme to html[data-theme] with only-light color-scheme", () => {
    applyThemeAppearance({
      colorScheme: "dark",
      language: "zh-CN",
      chromeFrostedGlass: false,
    });

    expect(document.documentElement.dataset.theme).toBe("dark");
    expect(document.documentElement.classList.contains("dark")).toBe(false);
    expect(document.documentElement.style.colorScheme).toBe("only light");
    expect(readThemeState().isDark).toBe(true);
  });

  it("caches color scheme for boot splash", () => {
    applyThemeAppearance({
      colorScheme: "dark",
      language: "en-US",
      chromeFrostedGlass: false,
    });

    expect(localStorage.getItem(COLOR_SCHEME_CACHE_KEY)).toBe("dark");
    expect(document.documentElement.lang).toBe("en-US");
  });

  it("keeps embedded wallpaper bytes out of the boot cache", () => {
    const theme = {
      id: "custom-test",
      name: "Test",
      mode: "dark" as const,
      tokens: {},
      background: { image: "data:image/png;base64,YQ==", opacity: 0.2 },
      updatedAt: 1,
    };
    applyThemeAppearance({
      colorScheme: theme.id,
      language: "zh-CN",
      customThemes: [theme],
    });
    expect(localStorage.getItem(CUSTOM_THEMES_CACHE_KEY)).not.toContain("data:image");
    expect(readCachedCustomThemes()[0]?.background?.image).toBeUndefined();

    localStorage.setItem(CUSTOM_THEMES_CACHE_KEY, JSON.stringify([theme]));
    expect(readCachedCustomThemes()[0]).toMatchObject({ id: "custom-test", name: "Test" });
    expect(readCachedCustomThemes()[0]?.background?.image).toBeUndefined();
    expect(localStorage.getItem(CUSTOM_THEMES_CACHE_KEY)).not.toContain("data:image");
  });

  it("keeps an installed custom theme when a later paint omits the theme list", () => {
    const theme = {
      id: "custom-neon",
      name: "Neon",
      mode: "dark" as const,
      tokens: { "--peek-bg": "#0a0a0a", "--peek-accent": "#00ffcc" },
      updatedAt: 1,
    };
    applyThemeAppearance({
      colorScheme: theme.id,
      language: "zh-CN",
      customThemes: [theme],
    });
    localStorage.removeItem(CUSTOM_THEMES_CACHE_KEY);

    applyThemeAppearance({
      colorScheme: theme.id,
      language: "zh-CN",
    });

    const styleEl = document.getElementById("anya-custom-theme-sheet");
    expect(styleEl?.textContent).toContain("--peek-accent: #00ffcc;");
    expect(styleEl?.textContent).toContain("[data-theme-mode]");
  });

  it("does not let one broken token hide themes that follow it", () => {
    applyThemeAppearance({
      colorScheme: "later",
      language: "zh-CN",
      customThemes: [
        {
          id: "broken",
          name: "Broken",
          mode: "light",
          tokens: { "--peek-bg": "red; } html { color: blue" },
          updatedAt: 1,
        },
        {
          id: "later",
          name: "Later",
          mode: "dark",
          tokens: { "--peek-accent": "#123456" },
          updatedAt: 2,
        },
      ],
    });

    const styleEl = document.getElementById("anya-custom-theme-sheet");
    expect(styleEl?.textContent).toContain("--peek-accent: #123456;");
    expect(styleEl?.textContent).not.toContain("html {");
    expect(styleEl?.textContent).toContain("--peek-bg: red;");
  });

  it("dispatches peek-theme-change", () => {
    const handler = vi.fn();
    window.addEventListener(THEME_CHANGE_EVENT, handler);

    applyThemeAppearance({
      colorScheme: "light",
      language: "zh-CN",
      chromeFrostedGlass: false,
    });

    expect(handler).toHaveBeenCalledTimes(1);
    const event = handler.mock.calls[0][0] as CustomEvent;
    expect(event.detail.themeId).toBe("light");
    expect(event.detail.isDark).toBe(false);

    window.removeEventListener(THEME_CHANGE_EVENT, handler);
  });

  it("keeps only-light color-scheme on body when frosted glass is enabled", () => {
    applyThemeAppearance({
      colorScheme: "dark",
      language: "zh-CN",
      chromeFrostedGlass: true,
    });

    expect(document.documentElement.style.colorScheme).toBe("normal");
    expect(document.body.style.colorScheme).toBe("only light");
  });

  it("keeps only-light color-scheme after rapid light-dark-light switches", async () => {
    vi.useFakeTimers();

    const schemes = ["dark", "light", "dark", "light", "dark"] as const;
    for (const scheme of schemes) {
      applyThemeAppearance({
        colorScheme: scheme,
        language: "zh-CN",
        chromeFrostedGlass: false,
      });
      await vi.runAllTimersAsync();
    }

    expect(document.documentElement.dataset.theme).toBe("dark");
    expect(document.documentElement.style.colorScheme).toBe("only light");
    expect(document.body.style.colorScheme).toBe("");
  });

  it("rebinds color-scheme after double rAF on hot switch", async () => {
    vi.useFakeTimers();
    const rafCallbacks: FrameRequestCallback[] = [];
    vi.spyOn(window, "requestAnimationFrame").mockImplementation((cb) => {
      rafCallbacks.push(cb);
      return rafCallbacks.length;
    });

    applyThemeAppearance({
      colorScheme: "dark",
      language: "zh-CN",
      chromeFrostedGlass: false,
    });

    expect(document.documentElement.style.colorScheme).toBe("only light");

    document.documentElement.style.colorScheme = "dark";
    expect(document.documentElement.style.colorScheme).toBe("dark");

    rafCallbacks[0]?.(0);
    rafCallbacks[1]?.(0);

    expect(document.documentElement.style.colorScheme).toBe("only light");
  });

  it("generates --theme-bg-* CSS variables when custom theme has background", () => {
    applyThemeAppearance({
      colorScheme: "custom-neon",
      language: "zh-CN",
      chromeFrostedGlass: false,
      customThemes: [
        {
          id: "custom-neon",
          name: "Neon",
          mode: "dark",
          tokens: {
            "--peek-bg": "#0a0a0a",
            "--peek-accent": "#00ffcc",
          },
          background: {
            image: "path:C:/wallpaper.png",
            opacity: 0.25,
            blur: 4,
            fit: "cover",
          },
          updatedAt: 100,
        },
      ],
    });

    const styleEl = document.getElementById("anya-custom-theme-sheet");
    expect(styleEl).toBeTruthy();
    expect(styleEl?.textContent).not.toContain("--theme-bg-image:");
    expect(styleEl?.textContent).not.toContain("asset:");
    expect(styleEl?.textContent).toContain("--theme-bg-opacity: 0.25;");
    expect(styleEl?.textContent).toContain("--theme-bg-blur: 4px;");
    expect(styleEl?.textContent).toContain("--theme-bg-fit: cover;");
    expect(styleEl?.textContent).toContain("--peek-composer-fill:");
    expect(styleEl?.textContent).toContain("--peek-interaction-fill:");
  });

  it("keeps remote wallpaper URLs on --theme-bg-image", () => {
    applyThemeAppearance({
      colorScheme: "custom-neon",
      language: "zh-CN",
      chromeFrostedGlass: false,
      customThemes: [
        {
          id: "custom-neon",
          name: "Neon",
          mode: "dark",
          tokens: { "--peek-bg": "#0a0a0a" },
          background: { image: "https://example.com/bg.jpg", opacity: 0.2 },
          updatedAt: 100,
        },
      ],
    });

    const styleEl = document.getElementById("anya-custom-theme-sheet");
    expect(styleEl?.textContent).toContain('--theme-bg-image: url("https://example.com/bg.jpg")');
  });
});
