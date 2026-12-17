import DOMPurify from "dompurify";
import hljs from "highlight.js/lib/common";

const HLJS_LANGUAGE: Record<string, string> = {
  html: "xml",
  vue: "xml",
  shell: "bash",
};

/** Color one source line with the theme's highlight.js classes. */
export function highlightCodeLine(text: string, languageId = ""): string {
  if (!text) return "";
  const requested = languageId.trim();
  const grammar = HLJS_LANGUAGE[requested] ?? requested;
  try {
    const highlighted = markupLanguage(requested)
      ? hljs.highlightAuto(text, ["xml", "typescript", "javascript", "css"]).value
      : grammar && hljs.getLanguage(grammar)
        ? hljs.highlight(text, { language: grammar, ignoreIllegals: true }).value
        : hljs.highlightAuto(text).value;
    return DOMPurify.sanitize(highlighted);
  } catch {
    return escapeHtml(text);
  }
}

function markupLanguage(languageId: string) {
  return languageId === "html" || languageId === "vue" || languageId === "xml";
}

function escapeHtml(text: string) {
  return text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}
