// @vitest-environment happy-dom
import { mount } from "@vue/test-utils";
import { expect, it } from "vitest";
import ReviewTabs from "./ReviewTabs.vue";

it("opens tools from the guide, keeps the other tab and closes to its neighbour", async () => {
  const wrapper = mount(ReviewTabs, {
    props: {
      session: "one",
      visible: true,
      current: "diff",
      language: "zh-CN",
      views: [
        { id: "diff", icon: "i", label: "变更" },
        { id: "terminal", icon: "i", label: "终端" },
      ],
      plugins: [],
    },
  });
  expect(wrapper.findAll(".entry")).toHaveLength(1);
  await wrapper.get(".plus").trigger("click");
  expect(wrapper.emitted("select")?.pop()).toEqual(["new"]);
  await wrapper.setProps({ current: "new" });
  expect(wrapper.find("input").exists()).toBe(false);
  await wrapper.get(".choices button:last-child").trigger("click");
  expect(wrapper.emitted("select")?.pop()).toEqual(["terminal"]);
  await wrapper.setProps({ current: "terminal" });
  expect(wrapper.findAll(".entry")).toHaveLength(2);
  const first = { key: 1, title: "bash", exited: false };
  const second = { ...first, key: 2 };
  await wrapper.setProps({ terminals: [first], activeTerminal: 1 });
  await wrapper.get(".plus").trigger("click");
  await wrapper.setProps({ current: "new" });
  await wrapper.get(".choices button:last-child").trigger("click");
  expect(wrapper.emitted("addTerminal")).toHaveLength(1);
  await wrapper.setProps({ current: "terminal", terminals: [first, second], activeTerminal: 2 });
  expect(wrapper.findAll(".entry")).toHaveLength(3);
  await wrapper.findAll(".pick")[1].trigger("click");
  expect(wrapper.emitted("selectTerminal")?.pop()).toEqual([1]);
  await wrapper.setProps({ activeTerminal: 1 });
  await wrapper.findAll(".close")[2].trigger("click");
  expect(wrapper.emitted("closeTerminal")?.pop()).toEqual([2]);
  await wrapper.setProps({ terminals: [first] });
  await wrapper.get(".selected .close").trigger("click");
  expect(wrapper.emitted("select")?.pop()).toEqual(["diff"]);
  await wrapper.setProps({ current: "diff", terminals: [] });
  await wrapper.get(".close").trigger("click");
  expect(wrapper.emitted("hide")).toHaveLength(1);
  await wrapper.setProps({ session: "two", current: "new" });
  expect(wrapper.find(".guide").exists()).toBe(true);
  expect(wrapper.findAll(".entry")).toHaveLength(1);
  wrapper.unmount();
});

it("keeps same-named files in separate tabs and closes back to changes", async () => {
  const wrapper = mount(ReviewTabs, {
    props: {
      session: "one",
      visible: true,
      current: "diff",
      language: "zh-CN",
      views: [{ id: "diff", icon: "i", label: "变更" }],
      plugins: [],
    },
  });
  const files = ["a/index.ts", "b/index.ts"].map((path) => ({ id: "diff-file:" + path, path }));
  await wrapper.setProps({ files, current: files[1].id });
  expect(wrapper.findAll(".entry")).toHaveLength(3);
  expect(wrapper.get(".selected .pick").attributes("title")).toBe(files[1].path);
  await wrapper.get(".selected .close").trigger("click");
  expect(wrapper.emitted("closeFile")?.pop()).toEqual([files[1].id]);
  await wrapper.setProps({ files: [files[0]], current: files[0].id });
  await wrapper.get(".selected .close").trigger("click");
  expect(wrapper.emitted("select")?.pop()).toEqual(["diff"]);
  wrapper.unmount();
});
