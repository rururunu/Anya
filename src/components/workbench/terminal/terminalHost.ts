import { copyText } from "@/services/clipboard";

type TerminalTheme = Record<string, string>;

/** xterm instance used by the workbench terminal. */
export type WorkbenchTerminal = {
  buffer: {
    active: {
      length: number;
      getLine(index: number): { translateToString(trimRight: boolean): string } | undefined;
    };
  };
  options: {
    fontFamily: string;
    theme: TerminalTheme;
    minimumContrastRatio?: number;
    fontWeight?: number | string;
    fontWeightBold?: number | string;
    fontSize?: number;
  };
  _core: {
    _charSizeService: { measure(): void };
    _renderService: { dimensions: { css: { cell: { width: number; height: number } } } };
    viewport?: { scrollBarWidth: number };
  };
  open(element: HTMLElement): void;
  write(data: string): void;
  paste(data: string): void;
  reset(): void;
  clear(): void;
  focus(): void;
  dispose(): void;
  resize(cols: number, rows: number): void;
  hasSelection(): boolean;
  getSelection(): string;
  clearSelection(): void;
  selectAll(): void;
  onData(handler: (data: string) => void): { dispose(): void };
  attachCustomKeyEventHandler(handler: (event: KeyboardEvent) => boolean): void;
};

type TerminalConstructor = new (options: object) => WorkbenchTerminal;

const NERD_FONT_STACK =
  '"Cascadia Mono PL", "Cascadia Code PL", "MesloLGM Nerd Font", "Symbols Nerd Font Mono"';
const DEFAULT_MONO = '"Cascadia Mono", "Cascadia Code", Consolas, monospace';

/** Minimum WCAG-style contrast boost for pale ANSI colors on the terminal background. */
export const TERMINAL_MIN_CONTRAST_RATIO = 4.5;

function terminalFontFamily(settingsMono: string) {
  const base = settingsMono || DEFAULT_MONO;
  return `${NERD_FONT_STACK}, ${base}`;
}

/** Theme tokens and the user's monospace stack for a terminal surface. */
export function terminalAppearance(element?: HTMLElement) {
  const tokens = getComputedStyle(element ?? document.documentElement);
  const color = (name: string) => tokens.getPropertyValue(`--peek-${name}`).trim();
  const pick = (primary: string, fallback: string) => color(primary) || fallback;
  const fontFamily = terminalFontFamily(tokens.getPropertyValue("--settings-font-mono").trim());
  const background = pick("terminal-bg", pick("code-body-bg", pick("code-bg", color("surface"))));
  const foreground = pick("terminal-fg", pick("code-fg", color("text")));
  const theme: TerminalTheme = {
    background,
    foreground,
    cursor: pick("terminal-cursor", foreground),
    cursorAccent: background,
    selectionBackground: color("code-selection"),
    black: pick("terminal-ansi-black", color("text")),
    red: pick("terminal-ansi-red", color("danger")),
    green: pick("terminal-ansi-green", color("success")),
    yellow: pick("terminal-ansi-yellow", color("warning")),
    blue: pick("terminal-ansi-blue", color("info")),
    magenta: pick("terminal-ansi-magenta", color("syntax-function")),
    cyan: pick("terminal-ansi-cyan", color("chart-6")),
    white: pick("terminal-ansi-white", color("code-muted")),
    brightBlack: pick("terminal-ansi-bright-black", color("muted")),
    brightRed: pick("terminal-ansi-bright-red", color("danger")),
    brightGreen: pick("terminal-ansi-bright-green", color("success")),
    brightYellow: pick("terminal-ansi-bright-yellow", color("warning")),
    brightBlue: pick("terminal-ansi-bright-blue", color("info")),
    brightMagenta: pick("terminal-ansi-bright-magenta", color("syntax-function")),
    brightCyan: pick("terminal-ansi-bright-cyan", color("chart-6")),
    brightWhite: pick("terminal-ansi-bright-white", foreground),
  };
  return {
    fontFamily,
    theme,
    fontSize: 14,
    fontWeight: 500,
    fontWeightBold: 600,
    minimumContrastRatio: TERMINAL_MIN_CONTRAST_RATIO,
  };
}

let terminalCtor: TerminalConstructor | undefined;

/** Load the vendored xterm build once. */
export function loadWorkbenchTerminal(source: string): Promise<TerminalConstructor> {
  const globals = globalThis as typeof globalThis & { Terminal?: TerminalConstructor };
  if (globals.Terminal) return Promise.resolve(globals.Terminal);
  if (terminalCtor) return Promise.resolve(terminalCtor);
  return new Promise((resolve, reject) => {
    const script = document.createElement("script");
    script.src = source;
    script.onload = () => {
      script.remove();
      if (!globals.Terminal) {
        reject(new Error("Terminal renderer unavailable"));
        return;
      }
      terminalCtor = globals.Terminal;
      resolve(globals.Terminal);
    };
    script.onerror = () => {
      script.remove();
      reject(new Error("Unable to load terminal renderer"));
    };
    document.head.append(script);
  });
}

/** Copy, paste, and restart shortcuts for one terminal. */
export function bindTerminalKeys(
  term: WorkbenchTerminal,
  handlers: { exited: () => boolean; restart: () => void },
) {
  term.attachCustomKeyEventHandler((event) => {
    if (event.type !== "keydown") return true;
    if (handlers.exited() && event.key === "Enter") {
      handlers.restart();
      return false;
    }
    const shortcut = event.ctrlKey || event.metaKey;
    const keyName = event.key.toLowerCase();
    if (shortcut && keyName === "c" && term.hasSelection()) {
      void copySelection(term);
      return false;
    }
    if ((shortcut && keyName === "v") || (event.shiftKey && event.key === "Insert")) {
      void pasteInto(term);
      return false;
    }
    if (shortcut && event.shiftKey && keyName === "c") {
      void copySelection(term);
      return false;
    }
    return true;
  });
}

type SnapshotDesk = { id: string; tabs: { key: number; title: string }[] };
type SnapshotRuntime = {
  pty?: string;
  cwd?: string;
  exited: boolean;
  term?: WorkbenchTerminal;
};

/** List or read terminals that belong to one conversation. */
export function terminalSnapshot(
  desks: SnapshotDesk[],
  runtimes: Map<number, SnapshotRuntime>,
  chatId: string,
  id: string | null,
  lines: number,
  title: string,
) {
  const owner = desks.find((item) => item.id === chatId.trim());
  if (!owner) return id ? null : [];
  const keys = new Set(owner.tabs.map((tab) => tab.key));
  if (!id) {
    return [...runtimes.entries()]
      .filter(([key, runtime]) => keys.has(key) && runtime.pty)
      .map(([key, runtime]) => ({
        id: runtime.pty,
        title: owner.tabs.find((tab) => tab.key === key)?.title ?? title,
        cwd: runtime.cwd,
        running: runtime.exited ? "no" : "unknown",
      }));
  }
  for (const [key, runtime] of runtimes) {
    if (!keys.has(key) || runtime.pty !== id || !runtime.term) continue;
    const buffer = runtime.term.buffer.active;
    const text = [];
    for (let index = Math.max(0, buffer.length - lines); index < buffer.length; index++) {
      text.push(buffer.getLine(index)?.translateToString(true) ?? "");
    }
    return { id, text: text.join("\n") };
  }
  return null;
}

/** Copy the current selection. */
export async function copySelection(term: WorkbenchTerminal) {
  const text = term.getSelection();
  if (!text) return;
  await copyText(text);
  term.clearSelection();
}

/** Paste clipboard text into the terminal. */
export async function pasteInto(term: WorkbenchTerminal) {
  try {
    const text = await navigator.clipboard.readText();
    if (text) term.paste(text);
  } catch {
    /* Clipboard read is unavailable in this webview. */
  }
}
