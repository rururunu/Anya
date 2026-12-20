// @vitest-environment happy-dom
import { flushPromises, mount } from "@vue/test-utils";
import { expect, it, vi } from "vitest";
import StagedQueue from "./StagedQueue.vue";

vi.mock("@/stores/setting", () => ({
  useSettingStore: () => ({ language: "zh-CN" }),
}));

it("shows each queued line with steer, delete, and edit", async () => {
  const queue = mount(StagedQueue, {
    props: { messages: ["先看布局", "再改文案"] },
    attachTo: document.body,
  });
  expect(queue.findAll(".staged-item").map((item) => item.get(".staged-item-text").text())).toEqual(
    ["先看布局", "再改文案"],
  );
  expect(queue.get(".staged-btn-steer").text()).toBe("引导");

  await queue.findAll(".staged-btn-steer")[1]!.trigger("click");
  await queue.findAll(".staged-item")[0]!.get("[aria-label='删除']").trigger("click");
  await queue.findAll("[aria-label='更多']")[0]!.trigger("click");
  await flushPromises();
  const edit = document.body.querySelector(".staged-more-item");
  expect(edit?.textContent).toContain("编辑待发送消息");
  edit?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
  await flushPromises();

  expect(queue.emitted("guide")).toEqual([[1]]);
  expect(queue.emitted("remove")).toEqual([[0]]);
  expect(queue.emitted("edit")).toEqual([[0]]);
  queue.unmount();
});

it("keeps the preview and edit action on the same message after dispatch", async () => {
  const queue = mount(StagedQueue, {
    props: { messages: ["first", "second", "third"] },
    attachTo: document.body,
  });
  await queue.findAll(".staged-item-text")[1]!.trigger("click");
  await queue.findAll("[aria-label='更多']")[1]!.trigger("click");
  await flushPromises();
  await queue.setProps({ messages: ["second", "third"] });
  await flushPromises();
  expect(queue.get('.staged-item-text[aria-expanded="true"]').text()).toBe("second");
  document.body.querySelector<HTMLButtonElement>(".staged-more-item")?.click();
  expect(queue.emitted("edit")).toEqual([[0]]);
  queue.unmount();
});

it("closes the menu when identical messages become ambiguous", async () => {
  const queue = mount(StagedQueue, {
    props: { messages: ["same", "same", "next"] },
    attachTo: document.body,
  });
  await queue.findAll("[aria-label='更多']")[0]!.trigger("click");
  await flushPromises();
  expect(document.body.querySelector(".staged-more-item")).toBeTruthy();
  await queue.setProps({ messages: ["same", "next"] });
  await flushPromises();
  expect(document.body.querySelector(".staged-more-item")).toBeNull();
  queue.unmount();
});
