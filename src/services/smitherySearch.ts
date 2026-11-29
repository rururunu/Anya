type RegistryItem = {
  id: string;
  namespace?: string;
  slug?: string;
  qualifiedName?: string;
  displayName: string;
  description: string;
};

export type RegistryPagination = {
  currentPage: number;
  pageSize: number;
  totalPages: number;
  totalCount: number;
};

export async function searchRegistry<T extends RegistryItem>(
  kind: "skills" | "servers",
  params: URLSearchParams,
  signal?: AbortSignal,
) {
  async function read(filters: URLSearchParams) {
    const timeout = AbortSignal.timeout(8000);
    const response = await fetch(`https://registry.smithery.ai/${kind}?${filters}`, {
      signal: signal ? AbortSignal.any([signal, timeout]) : timeout,
    });
    if (!response.ok) throw new Error(`Smithery HTTP ${response.status}`);
    const data = await response.json();
    if (!Array.isArray(data[kind])) throw new Error("Invalid Smithery registry response");
    const items = data[kind] as T[];
    const pagination: RegistryPagination = data.pagination ?? {
      currentPage: Number(filters.get("page") ?? 1),
      pageSize: Number(filters.get("pageSize") ?? 20),
      totalCount: items.length,
      totalPages: 1,
    };
    return { items, pagination };
  }

  const query = params.get("q")?.trim().toLowerCase();
  try {
    return { ...(await read(params)), limited: false };
  } catch (error) {
    if (!query && !signal?.aborted && params.has("remote")) {
      const unfiltered = new URLSearchParams(params);
      unfiltered.delete("remote");
      return { ...(await read(unfiltered)), limited: false };
    }
    if (!query || signal?.aborted || params.get("page") !== "1") throw error;
  }

  // Full-text search can fail while directory listings and exact filters still work.
  const browse = new URLSearchParams(params);
  browse.delete("q");
  browse.set("pageSize", "100");
  const exact = new URLSearchParams(browse);
  const [owner, slug] = query.replace(/^@/, "").split("/");
  if (kind === "servers" || slug) exact.set("namespace", owner!);
  if (kind === "skills") exact.set("slug", slug || owner!);
  const batches = await Promise.allSettled([read(exact), read(browse)]);
  signal?.throwIfAborted();
  const matches = new Map<string, T>();
  const terms = query.replace(/^@/, "").split(/\s+/);
  for (const batch of batches) {
    if (batch.status !== "fulfilled") continue;
    for (const item of batch.value.items) {
      const name = item.qualifiedName || [item.namespace, item.slug].filter(Boolean).join("/");
      const text = [name, item.displayName, item.description].join(" ").toLowerCase();
      if (terms.every((term) => text.includes(term))) matches.set(item.id, item);
    }
  }
  if (!matches.size) {
    const failure = batches.find((batch) => batch.status === "rejected");
    if (failure?.status === "rejected") throw failure.reason;
  }
  return {
    items: [...matches.values()],
    limited: true,
    pagination: { currentPage: 1, pageSize: matches.size, totalPages: 1, totalCount: matches.size },
  };
}
