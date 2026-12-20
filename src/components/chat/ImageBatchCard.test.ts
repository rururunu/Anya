// @vitest-environment happy-dom
import { expect, it } from "vitest";
import { shallowMount } from "@vue/test-utils";
import { createPinia } from "pinia";
import ImageBatchCard from "./ImageBatchCard.vue";
import GeneratedImageCard from "./GeneratedImageCard.vue";
import { parseGeneratedImageSources } from "@/services/chat/localImageSrc";

it("restores mixed results without shifting prompts across failed pictures", () => {
  const jobs = [
    { status: "done", prompt: "spring", image: { path: "C:/spring.png" } },
    { status: "error", prompt: "summer", error: "provider busy" },
    { status: "cancelled", prompt: "autumn" },
    { status: "done", prompt: "winter", image: { path: "C:/winter.png" } },
  ];
  const result = [
    "Image batch: 2/4 saved.",
    "```anya-images",
    JSON.stringify({ batch: { jobs, message_id: "m" } }),
    "```",
  ].join("\n");
  const wrapper = shallowMount(ImageBatchCard, {
    props: {
      activity: {
        id: "a",
        title: "Images",
        kind: "image",
        toolName: "generate_image",
        status: "done",
        arguments: { prompts: jobs },
        success: true,
        result,
      },
    },
    global: { plugins: [createPinia()] },
  });
  expect(wrapper.get("[role=status]").text()).toBe("2 / 4");
  const tiles = wrapper.findAll("article");
  expect(tiles).toHaveLength(4);
  expect(tiles[1].text()).toContain("provider busy");
  expect(tiles[2].findComponent(GeneratedImageCard).exists()).toBe(false);
  const winter = tiles[3].getComponent(GeneratedImageCard);
  expect(winter.props("activity").arguments?.prompt).toBe("winter");
  expect(parseGeneratedImageSources(winter.props("activity").result)).toEqual([
    "path:C:/winter.png",
  ]);
  winter.vm.$emit("previewImage", "path:C:/winter.png");
  expect(wrapper.emitted("previewImage")).toEqual([["path:C:/winter.png"]]);
  wrapper.unmount();
});
