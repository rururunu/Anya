import { afterEach, expect, it, vi } from "vitest";
import { searchSmitherySkills } from "./skills/smithery";

afterEach(() => vi.unstubAllGlobals());

it("recovers skills from a failed full-text request", async () => {
  const notion = {
    id: "n",
    displayName: "Notion",
    namespace: "tools",
    slug: "notion",
    description: "",
  };
  const fetch = vi.fn(async (url: string) => {
    const params = new URL(url).searchParams;
    if (params.has("q")) return new Response(null, { status: 500 });
    expect(params.get("category")).toBe("Coding");
    const entries =
      params.has("slug") || params.has("namespace")
        ? [notion]
        : [notion, { ...notion, id: "x", displayName: "Other", slug: "other" }];
    return Response.json({ skills: entries });
  });
  vi.stubGlobal("fetch", fetch);
  const result = await searchSmitherySkills("notion", { category: "Coding" });
  expect(result.limited).toBe(true);
  expect(result.skills).toEqual([notion]);
  expect(fetch).toHaveBeenCalledTimes(3);
});

it("preserves real empty results and pagination from a healthy registry", async () => {
  const fetch = vi
    .fn()
    .mockResolvedValue(
      Response.json({ skills: [], pagination: { currentPage: 2, totalPages: 3 } }),
    );
  vi.stubGlobal("fetch", fetch);
  expect(await searchSmitherySkills("notion", { page: 2 })).toMatchObject({
    skills: [],
    limited: false,
    pagination: { currentPage: 2, totalPages: 3 },
  });
  expect(fetch).toHaveBeenCalledTimes(1);
});
