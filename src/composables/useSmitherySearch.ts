import { computed, onScopeDispose, ref, shallowRef, watch, type Ref } from "vue";
import type { RegistryPagination } from "@/services/smitherySearch";

export function useSmitherySearch<T extends { id: string }>(
  query: Ref<string>,
  active: () => boolean,
  fetchPage: (
    page: number,
    signal: AbortSignal,
  ) => Promise<{ items: T[]; pagination: RegistryPagination; limited: boolean }>,
  sort: (items: T[]) => T[],
) {
  const items = shallowRef<T[]>([]);
  const loading = ref(false);
  const loaded = ref(false);
  const error = ref("");
  const limited = ref(false);
  const page = ref(0);
  const totalPages = ref(0);
  const hasMore = computed(() => loaded.value && !error.value && page.value < totalPages.value);
  let request: AbortController | undefined;
  let timer: ReturnType<typeof setTimeout> | undefined;
  function cancel() {
    clearTimeout(timer);
    request?.abort();
    loading.value = false;
  }
  function reset() {
    cancel();
    items.value = [];
    error.value = "";
    loaded.value = false;
    limited.value = false;
    page.value = 0;
    totalPages.value = 0;
  }
  async function load(next: number) {
    const controller = new AbortController();
    request = controller;
    loading.value = true;
    error.value = "";
    try {
      const result = await fetchPage(next, controller.signal);
      if (controller.signal.aborted) return;
      const unique = new Map([...items.value, ...result.items].map((item) => [item.id, item]));
      items.value = sort([...unique.values()]);
      page.value = next;
      totalPages.value = result.pagination.totalPages;
      limited.value = result.limited;
      loaded.value = true;
    } catch (e) {
      if (!controller.signal.aborted) error.value = e instanceof Error ? e.message : String(e);
    } finally {
      if (!controller.signal.aborted) loading.value = false;
    }
  }
  function search() {
    reset();
    return load(1);
  }
  function more() {
    if (hasMore.value && !loading.value) return load(page.value + 1);
  }
  watch(
    query,
    () => {
      reset();
      if (active()) timer = setTimeout(() => void search(), 300);
    },
    { flush: "sync" },
  );
  watch(active, (open) => {
    if (!open) cancel();
  });
  onScopeDispose(cancel);
  return { items, loading, loaded, error, limited, hasMore, search, more };
}
