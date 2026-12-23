import type { ChatMessage } from "@/types/chat";

// Keep independent analysis when a short closing note depends on it.
// For repeated reports, prefer the latest version sharing a concrete artifact.
export function replyIndexes(chunks: string[]) {
  const last = chunks.length - 1;
  const visible = new Set([last]);
  const closing = chunks[last]?.trim() ?? "";
  const refs = /上(?:面|述|文)|如上|前述|see above|as (?:shown|noted) above/i.test(closing);
  const artifacts = new Set<string>();
  for (let i = last; i >= 0; i--) {
    const text = chunks[i].trim();
    const report = text.length >= 100 && /^(?:#{1,6} |\|.+\||[-*] |\d+\. )/m.test(text);
    if (report) {
      const paths =
        text.match(/[A-Za-z0-9_./-]+\.(?:json|ts|js|py|rs|vue|md|tsx|go|java|yaml|toml)\b/gi) ?? [];
      const repeated = paths.some((path) => artifacts.has(path));
      if (repeated && !refs) continue;
      paths.forEach((path) => artifacts.add(path));
    }
    if (i === last || !text || closing.includes(text)) continue;
    const structured = /^(?:#{1,6} |\x60\x60\x60|\|.+\||[-*] |\d+\. )/m.test(text);
    if (
      structured ||
      (refs && text.length >= 40) ||
      (text.length >= 180 && text.length > closing.length * 2)
    )
      visible.add(i);
  }
  return visible;
}

export function finalReplyText(message: ChatMessage) {
  const timeline = message.workTimeline;
  if (message.status !== "done" || !timeline?.length) return message.content;
  const last = timeline[timeline.length - 1];
  if (last.type !== "content" || !last.content.trim()) return message.content;
  const chunks: string[] = [];
  let adjacent = false;
  for (const item of timeline) {
    if (item.type === "content") {
      if (adjacent) chunks[chunks.length - 1] += item.content;
      else chunks.push(item.content);
    }
    adjacent = item.type === "content";
  }
  if (chunks.length < 2 || chunks.join("").trim() !== message.content.trim())
    return message.content;
  const visible = replyIndexes(chunks);
  return chunks.filter((_, i) => visible.has(i)).join("\n\n");
}
