/** @vitest-environment jsdom */
import { describe, expect, it } from "vitest";
import { highlightCodeLine } from "./highlightCodeLine";

describe("highlightCodeLine", () => {
  it("colors typescript keywords", () => {
    expect(highlightCodeLine("const value = 1;", "typescript")).toContain("hljs-keyword");
  });

  it("colors script inside a vue file", () => {
    expect(highlightCodeLine("const count = ref(0);", "html")).toContain("hljs-keyword");
  });
});
