import { effectScope, ref } from "vue";
import { expect, it, vi } from "vitest";
import { useSmitherySearch } from "./useSmitherySearch";

it("typing replaces an outstanding catalog request and clears stale pagination", async () => {
  vi.useFakeTimers();
  const scope = effectScope();
  const query = ref("");
  const page = (id: string) => ({
    items: [{ id }],
    pagination: { currentPage: 1, pageSize: 1, totalPages: 2, totalCount: 2 },
    limited: false,
  });
  let resolve!: (value: ReturnType<typeof page>) => void;
  const fetchPage = vi.fn((_page: number, _signal: AbortSignal) =>
    query.value
      ? Promise.resolve(page(query.value))
      : new Promise<ReturnType<typeof page>>((done) => {
          resolve = done;
        }),
  );
  try {
    const search = scope.run(() =>
      useSmitherySearch(
        query,
        () => true,
        fetchPage,
        (items) => items,
      ),
    )!;
    const first = search.search();
    query.value = "not";
    query.value = "notion";
    await vi.advanceTimersByTimeAsync(300);
    expect(fetchPage.mock.calls[0]![1].aborted).toBe(true);
    resolve(page("old"));
    await first;
    expect(search.items.value).toEqual([{ id: "notion" }]);
    expect(search.loading.value).toBe(false);
    expect(fetchPage).toHaveBeenCalledTimes(2);
  } finally {
    scope.stop();
    vi.useRealTimers();
  }
});
