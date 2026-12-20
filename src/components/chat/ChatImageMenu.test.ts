// @vitest-environment happy-dom
import { afterEach, expect, it, vi } from "vitest";
import { enableAutoUnmount, flushPromises, mount } from "@vue/test-utils";
import { createPinia } from "pinia";
import ChatImageMenu from "./ChatImageMenu.vue";
import UserMessageImage from "./UserMessageImage.vue";
import GeneratedImageCard from "./GeneratedImageCard.vue";

enableAutoUnmount(afterEach);
afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

it("copies the last right-clicked chat image as PNG without opening preview", async () => {
  const options = { attachTo: document.body, global: { plugins: [createPinia()] } };
  mount(ChatImageMenu, options);
  const reference = mount(UserMessageImage, {
    ...options,
    props: { source: "data:image/png;base64,YQ==" },
  });
  const url = "https://asset.localhost/generated.png";
  vi.stubGlobal("__TAURI_INTERNALS__", { convertFileSrc: () => url });
  const generated = mount(GeneratedImageCard, {
    ...options,
    props: {
      activity: {
        id: "a",
        kind: "image",
        title: "Image",
        status: "done",
        toolName: "generate_image",
        success: true,
        result: "Saved: C:/generated.png",
      },
    },
  });
  const png = new Blob(["image"], { type: "image/png" });
  const fetchImage = vi.fn(async () => ({ ok: true, blob: async () => png }));
  vi.stubGlobal("fetch", fetchImage);
  vi.stubGlobal(
    "ClipboardItem",
    class {
      constructor(public data: Record<string, Promise<Blob>>) {}
    },
  );
  const write = vi.fn(async (_items: { data: Record<string, Promise<Blob>> }[]) => {});
  vi.stubGlobal("navigator", { clipboard: { write } });
  const menu = () => document.querySelector<HTMLButtonElement>("button.image-copy");
  await reference.get("img").trigger("contextmenu");
  expect(menu()).toBeTruthy();
  await generated.get("img").trigger("contextmenu");
  menu()!.click();
  await flushPromises();
  expect(fetchImage).toHaveBeenCalledWith(url);
  expect(await write.mock.calls[0][0][0].data["image/png"]).toBe(png);
  expect(generated.emitted("previewImage")).toBeUndefined();
  expect(menu()).toBeNull();
  write.mockRejectedValueOnce(new Error("denied"));
  await reference.get("img").trigger("contextmenu");
  menu()!.click();
  await flushPromises();
  expect(fetchImage).toHaveBeenLastCalledWith(reference.props("source"));
  expect(document.querySelector(".feedback")?.textContent).toMatch(/Copy failed|复制失败/);
  expect(reference.emitted("preview")).toBeUndefined();
});
