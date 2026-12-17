/** @vitest-environment jsdom */
import { describe, expect, it, beforeEach } from "vitest";
import { TERMINAL_MIN_CONTRAST_RATIO, terminalAppearance } from "./terminalHost";

describe("terminalAppearance", () => {
  beforeEach(() => {
    document.documentElement.removeAttribute("data-theme");
    document.documentElement.style.cssText = "";
  });

  it("uses a readable bright yellow on light terminal backgrounds", () => {
    document.documentElement.style.setProperty("--peek-terminal-fg", "#1f2328");
    document.documentElement.style.setProperty("--peek-terminal-bg", "#f6f8fa");
    document.documentElement.style.setProperty("--peek-terminal-ansi-bright-yellow", "#5c4600");
    document.documentElement.style.setProperty("--peek-code-selection", "#add6ff");
    const { theme, minimumContrastRatio } = terminalAppearance();
    expect(minimumContrastRatio).toBe(TERMINAL_MIN_CONTRAST_RATIO);
    expect(theme.brightYellow).toBe("#5c4600");
    expect(theme.foreground).toBe("#1f2328");
  });

  it("prefers nerd-font-capable faces in the font stack", () => {
    const { fontFamily } = terminalAppearance();
    expect(fontFamily).toContain("Cascadia Mono PL");
    expect(fontFamily).toContain("Cascadia Code");
  });
});
