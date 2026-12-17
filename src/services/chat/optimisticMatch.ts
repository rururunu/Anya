/** True when a `local-user-*` bubble should be replaced by this ChatStarted user message. */
export function optimisticUserMatchesServer(localContent: string, serverContent: string): boolean {
  if (localContent === serverContent) return true;
  // Server may append model-only context while keeping the typed prefix.
  return serverContent.startsWith(localContent);
}
