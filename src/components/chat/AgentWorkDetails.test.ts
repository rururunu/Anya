// @vitest-environment happy-dom
import { expect, it } from "vitest";
import { shallowMount } from "@vue/test-utils";
import { nextTick } from "vue";
import { createPinia } from "pinia";
import AgentWorkDetails from "./AgentWorkDetails.vue";
import AgentWorkSegment from "./AgentWorkSegment.vue";
import type { ChatMessage, ToolActivity } from "@/types/chat";

it("replaces explicit progress, keeps fast tool status visible and restores notes in history", async () => {
  const message: ChatMessage = {
    id: "a",
    sessionId: "s",
    role: "assistant",
    status: "streaming",
    timestamp: 1,
    content: "",
    workTimeline: [{ type: "progress", id: "p1", content: "检查导航" }],
  };
  const wrapper = shallowMount(AgentWorkDetails, {
    props: { message, displayMode: "compact", showExecutionProcess: true },
    global: { plugins: [createPinia()] },
  });
  expect(wrapper.get("[role=status]").text()).toBe("检查导航");
  const work: ChatMessage = {
    ...message,
    workTimeline: [
      ...message.workTimeline!,
      { type: "progress", id: "p2", content: "核对移动端样式" },
      { type: "tool", id: "t", toolActivityId: "css" },
    ],
    toolActivities: [
      {
        id: "css",
        kind: "read",
        toolName: "read_file",
        title: "Read nav.css",
        status: "done",
        success: true,
      },
    ],
  };
  await wrapper.setProps({ message: work });
  expect(wrapper.findAll(".live-progress-line").map((p) => p.text())).toEqual(["核对移动端样式"]);
  expect(wrapper.get("summary").text()).toContain("nav.css");
  const reply: ChatMessage = {
    ...work,
    content: "第一行\n第二行",
    workTimeline: [
      ...work.workTimeline!,
      { type: "content", id: "reply", content: "第一行\n第二行" },
    ],
  };
  await wrapper.setProps({ message: reply });
  expect(wrapper.find(".live-progress-line").exists()).toBe(false);
  expect(wrapper.getComponent(AgentWorkSegment).props("segment")).toMatchObject({
    type: "content",
    content: reply.content,
  });
  await wrapper.setProps({ message: JSON.parse(JSON.stringify({ ...reply, status: "done" })) });
  (wrapper.get("details").element as HTMLDetailsElement).open = true;
  await wrapper.get("details").trigger("toggle");
  expect(wrapper.findAllComponents(AgentWorkSegment).map((p) => p.props("segment").type)).toEqual([
    "progress",
    "progress",
    "process",
    "content",
  ]);
  wrapper.unmount();
});

it("tracks the current work in a closed compact header as tools and reply chunks arrive", async () => {
  const message: ChatMessage = {
    id: "assistant",
    sessionId: "session",
    role: "assistant",
    status: "streaming",
    content: "",
    timestamp: 1,
    reasoning: "Plan",
    workTimeline: [{ type: "reasoning", id: "r", content: "Plan" }],
  };
  const wrapper = shallowMount(AgentWorkDetails, {
    props: { message, displayMode: "compact", showExecutionProcess: true },
    global: { plugins: [createPinia()] },
  });
  const label = () => wrapper.get(".agent-work-fold-label").text();
  const read: ToolActivity = {
    id: "read",
    kind: "read",
    toolName: "read_file",
    arguments: { path: "src/plugin.json" },
    title: "Read file",
    status: "running",
    success: false,
  };
  const other: ToolActivity = {
    id: "plugin",
    kind: "tool",
    toolName: "describe_contract",
    title: "describe_contract",
    status: "running",
    success: false,
  };
  const timeline = [
    ...message.workTimeline!,
    ...[read, other].map((tool) => ({
      id: tool.id,
      type: "tool" as const,
      toolActivityId: tool.id,
    })),
  ];
  await wrapper.setProps({
    message: { ...message, workTimeline: timeline, toolActivities: [read, other] },
  });
  expect(label()).toBe("工具 · describe_contract");
  const done: ToolActivity = { ...other, status: "done", success: true };
  await wrapper.setProps({
    message: { ...message, workTimeline: timeline, toolActivities: [read, done] },
  });
  expect(label()).toBe("读取 · plugin.json");
  const finished = {
    ...message,
    workTimeline: timeline,
    toolActivities: [{ ...read, status: "done" as const }, done],
  };
  await wrapper.setProps({ message: finished });
  expect(label()).toBe("已完成 · 工具 · describe_contract");
  await wrapper.setProps({
    message: {
      ...finished,
      workTimeline: [...timeline, { type: "reasoning", id: "next", content: "Check" }],
    },
  });
  expect(label()).toBe("正在思考");
  await wrapper.setProps({
    message: {
      ...finished,
      content: "Answer",
      workTimeline: [...timeline, { type: "content", id: "reply", content: "Answer" }],
    },
  });
  expect(label()).toBe("回答中");
  expect(wrapper.find(".agent-work-fold-body").exists()).toBe(false);
  wrapper.unmount();
});

it("keeps streamed prose on screen across a tool call and the next reasoning step in compact mode", async () => {
  const progress = "我会先检查首页的导航和移动端布局。";
  const message: ChatMessage = {
    id: "compact-progress",
    sessionId: "session",
    role: "assistant",
    status: "streaming",
    timestamp: 1,
    content: progress,
    workTimeline: [{ id: "progress", type: "content", content: progress }],
  };
  const wrapper = shallowMount(AgentWorkDetails, {
    props: { message, displayMode: "compact", showExecutionProcess: true, showReasoning: true },
    global: {
      plugins: [createPinia()],
      stubs: {
        AgentWorkSegment: false,
        Markdown: { props: ["content"], template: "<p>{{ content }}</p>" },
      },
    },
  });
  const paragraph = wrapper.get(".agent-work-content").element;
  const tool: ToolActivity = {
    id: "read",
    toolName: "read_file",
    title: "Read home.vue",
    kind: "read",
    status: "running",
    success: false,
  };
  const timeline: NonNullable<ChatMessage["workTimeline"]> = [
    ...message.workTimeline!,
    { type: "tool", id: "marker", toolActivityId: tool.id },
  ];
  await wrapper.setProps({
    message: { ...message, toolActivities: [tool], workTimeline: timeline },
  });
  expect(wrapper.get(".agent-work-content").element).toBe(paragraph);
  await wrapper.setProps({
    message: {
      ...message,
      reasoning: "Next step",
      toolActivities: [{ ...tool, status: "done", success: true }],
      workTimeline: [...timeline, { type: "reasoning", id: "next", content: "Next step" }],
    },
  });
  expect(wrapper.get(".agent-work-content").element).toBe(paragraph);
  expect(wrapper.get(".agent-work-content").text()).toBe(progress);
  expect(wrapper.find(".agent-work-fold-body").exists()).toBe(false);
  expect(wrapper.get(".live-progress-line").text()).toBe(progress);

  const update = "\n已读取导航组件。\n正在检查移动端断点。";
  const nextTool = { ...tool, id: "next-read" };
  const nextTimeline: NonNullable<ChatMessage["workTimeline"]> = [
    ...timeline,
    { type: "content", id: "update", content: update },
    { type: "tool", id: "second-marker", toolActivityId: nextTool.id },
  ];
  const nextMessage = {
    ...message,
    content: progress + update,
    workTimeline: nextTimeline,
    toolActivities: [{ ...tool, status: "done" as const }, nextTool],
  };
  await wrapper.setProps({ message: nextMessage });
  expect(wrapper.findAll(".agent-work-content")).toHaveLength(1);
  expect(wrapper.get(".live-progress-line").text()).toBe("正在检查移动端断点。");
  expect(wrapper.text()).not.toContain(progress);

  const answer = "\n导航已修复。\n移动端已验证。";
  await wrapper.setProps({
    message: {
      ...nextMessage,
      content: nextMessage.content + answer,
      toolActivities: nextMessage.toolActivities.map((item) => ({ ...item, status: "done" })),
      workTimeline: [...nextTimeline, { type: "content", id: "answer", content: answer }],
    },
  });
  expect(wrapper.find(".live-progress-line").exists()).toBe(false);
  expect(wrapper.findAll(".agent-work-content")).toHaveLength(1);
  expect(wrapper.get(".agent-work-fold + .agent-work-content").text()).toBe(answer.trim());
  wrapper.unmount();
});

it("does not retain completed work segment views while their fold is closed", async () => {
  const wrapper = shallowMount(AgentWorkDetails, {
    props: {
      showReasoning: true,
      showExecutionProcess: true,
      message: {
        id: "assistant-1",
        sessionId: "session-1",
        role: "assistant",
        status: "done",
        content: "Final answer",
        reasoning: "A completed reasoning segment",
        timestamp: 1,
      },
    },
    global: { plugins: [createPinia()] },
  });
  expect(wrapper.find(".agent-work-fold").exists()).toBe(true);
  expect(wrapper.find(".agent-work-fold-body").exists()).toBe(false);
  const details = wrapper.get(".agent-work-fold").element as HTMLDetailsElement;
  details.open = true;
  details.dispatchEvent(new Event("toggle"));
  await nextTick();
  expect(wrapper.find(".agent-work-fold-body").exists()).toBe(true);
  details.open = false;
  details.dispatchEvent(new Event("toggle"));
  await nextTick();
  expect(wrapper.find(".agent-work-fold-body").exists()).toBe(false);
  wrapper.unmount();
});

it("keeps overlay guidance out of the assistant timeline without copying the message", () => {
  const message = {
    id: "assistant-2",
    sessionId: "session-1",
    role: "assistant" as const,
    status: "streaming" as const,
    content: "",
    timestamp: 2,
    workTimeline: [{ type: "inject" as const, id: "guidance-1", content: "Follow-up" }],
  };
  const wrapper = shallowMount(AgentWorkDetails, {
    props: { message, hideTimelineInject: true },
    global: { plugins: [createPinia()] },
  });
  expect(wrapper.find(".agent-work").exists()).toBe(false);
  wrapper.unmount();
});

it("keeps live progress visible while showing only the final reply after completion", async () => {
  const wrapper = shallowMount(AgentWorkDetails, {
    props: {
      showReasoning: false,
      showExecutionProcess: false,
      message: {
        id: "assistant-progress",
        sessionId: "session-1",
        role: "assistant" as const,
        status: "streaming" as const,
        content: "I found the relevant file.\n\nFinal answer",
        timestamp: 3,
        workTimeline: [
          { type: "content" as const, id: "progress", content: "I found the relevant file." },
          { type: "tool" as const, id: "tool-marker", toolActivityId: "read-1" },
          { type: "content" as const, id: "final", content: "\n\nFinal answer" },
        ],
        toolActivities: [
          {
            id: "read-1",
            toolName: "read_file",
            title: "Read src/main.ts",
            kind: "read",
            success: true,
            status: "done" as const,
          },
        ],
      },
    },
    global: { plugins: [createPinia()] },
  });

  const liveContentSegments = wrapper
    .findAllComponents(AgentWorkSegment)
    .filter((segment) => segment.props("segment").type === "content");
  expect(liveContentSegments).toHaveLength(2);

  await wrapper.setProps({
    message: {
      ...wrapper.props("message"),
      status: "done",
    },
  });
  const completedContentSegments = wrapper
    .findAllComponents(AgentWorkSegment)
    .filter((segment) => segment.props("segment").type === "content");
  expect(completedContentSegments).toHaveLength(1);
  expect(completedContentSegments[0]?.props("segment").content).toBe("\n\nFinal answer");
  wrapper.unmount();
});

it.each([true, false])(
  "starts compact reasoning folded with execution process %s",
  async (showExecutionProcess) => {
    const message = {
      id: "compact-turn",
      sessionId: "session-1",
      role: "assistant" as const,
      status: "streaming" as const,
      reasoning: "Working through the task",
      content: "",
      timestamp: 1,
    };
    const wrapper = shallowMount(AgentWorkDetails, {
      props: { message, displayMode: "compact", showReasoning: true, showExecutionProcess },
      global: {
        plugins: [createPinia()],
        stubs: { AgentWorkSegment: false, ReasoningBlock: false },
      },
    });
    expect(wrapper.get("summary").text()).toBe("正在思考");
    expect(wrapper.find("agent-work-segment-stub").exists()).toBe(false);
    const details = wrapper.get("details").element as HTMLDetailsElement;
    details.open = true;
    await wrapper.get("details").trigger("toggle");
    expect(wrapper.find(".reasoning-body").exists()).toBe(false);
    expect(wrapper.text()).not.toContain(message.reasoning);
    const reasoning = wrapper.get("details.reasoning-block");
    (reasoning.element as HTMLDetailsElement).open = true;
    await reasoning.trigger("toggle");
    expect(wrapper.get(".reasoning-body").text()).toContain(message.reasoning);
    await wrapper.setProps({ message: { ...message, status: "done", content: "Final answer" } });
    expect(wrapper.get("details").element).toBe(details);
    expect(wrapper.find(".agent-work-fold-body").exists()).toBe(true);
    wrapper.unmount();
  },
);
