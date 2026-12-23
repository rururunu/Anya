// @vitest-environment happy-dom
import { expect, it } from "vitest";
import { shallowMount } from "@vue/test-utils";
import { nextTick } from "vue";
import { createPinia } from "pinia";
import AgentWorkDetails from "./AgentWorkDetails.vue";
import AgentWorkSegment from "./AgentWorkSegment.vue";
import type { ChatMessage, ToolActivity } from "@/types/chat";

it("keeps progress outside until completion and restores notes in history", async () => {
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
  const visibleNotes = () =>
    wrapper
      .findAllComponents(AgentWorkSegment)
      .map((w) => w.props("segment").content)
      .filter(Boolean);
  expect(visibleNotes()).toEqual(["检查导航"]);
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
  expect(visibleNotes()).toEqual(["检查导航", "核对移动端样式"]);
  expect(wrapper.find(".agent-work-fold").exists()).toBe(false);
  const reply: ChatMessage = {
    ...work,
    content: "第一行\n第二行",
    workTimeline: [
      ...work.workTimeline!,
      { type: "content", id: "reply", content: "第一行\n第二行" },
    ],
  };
  await wrapper.setProps({ message: reply });
  expect(visibleNotes()).toEqual(["检查导航", "核对移动端样式", reply.content]);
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

it("shows earlier operations and concise updates without folding the live turn", async () => {
  const note = "已定位入口。" + "正在检查依赖。".repeat(25);
  const message: ChatMessage = {
    id: "a",
    sessionId: "s",
    role: "assistant",
    status: "streaming",
    timestamp: 1,
    content: note,
    workTimeline: [
      { type: "content", id: "p", content: note },
      { type: "tool", id: "t", toolActivityId: "r" },
    ],
    toolActivities: [
      {
        id: "r",
        kind: "read",
        toolName: "read_file",
        status: "done",
        success: true,
        title: "Read src/main.ts",
      },
    ],
  };
  const wrapper = shallowMount(AgentWorkDetails, {
    props: { message, displayMode: "compact", showExecutionProcess: true },
    global: { plugins: [createPinia()] },
  });
  const parts = wrapper.findAllComponents(AgentWorkSegment).map((w) => w.props("segment"));
  expect(parts[0].content).toBe("已定位入口。");
  expect(parts[1].activities[0].title).toBe("Read src/main.ts");
  expect(wrapper.find(".agent-work-fold").exists()).toBe(false);
  expect(message.content).toBe(note);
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
  const visibleText = () => wrapper.findAll(".agent-work-content").map((element) => element.text());
  expect(visibleText()).toEqual([progress, update.trim()]);
  await wrapper.setProps({ message: { ...nextMessage, status: "cancelled" } });
  expect(visibleText()).toEqual([progress, update.trim()]);
  await wrapper.setProps({
    message: {
      ...nextMessage,
      status: "done",
      toolActivities: nextMessage.toolActivities.map((item) => ({ ...item, status: "done" })),
    },
  });
  expect(visibleText()).toEqual([progress, update.trim()]);
  const answer = "\n导航已修复。\n移动端已验证。";
  await wrapper.setProps({
    message: {
      ...nextMessage,
      content: nextMessage.content + answer,
      toolActivities: nextMessage.toolActivities.map((item) => ({ ...item, status: "done" })),
      workTimeline: [...nextTimeline, { type: "content", id: "answer", content: answer }],
    },
  });
  expect(visibleText()).toEqual([progress, update.trim(), answer.trim()]);
  await wrapper.setProps({ message: { ...wrapper.props("message"), status: "done" } });
  expect(visibleText()).toEqual([answer.trim()]);
  wrapper.unmount();
});

it("folds live reasoning with commands between visible updates and keeps the user's expansion", async () => {
  const tool: ToolActivity = {
    id: "cmd",
    kind: "shell",
    toolName: "shell",
    title: "Check",
    status: "running",
    success: false,
  };
  const message: ChatMessage = {
    id: "live",
    sessionId: "s",
    role: "assistant",
    timestamp: 1,
    status: "streaming",
    content: "Checking files",
    reasoning: "Step one",
    toolActivities: [tool],
    workTimeline: [
      { type: "content", id: "note", content: "Checking files" },
      { type: "reasoning", id: "thought", content: "Step one" },
      { type: "tool", id: "marker", toolActivityId: "cmd" },
    ],
  };
  const wrapper = shallowMount(AgentWorkDetails, {
    props: { message, showExecutionProcess: true, showReasoning: true },
    global: { plugins: [createPinia()], stubs: { AgentWorkSegment: false } },
  });
  expect(wrapper.find(".agent-work-content").exists()).toBe(true);
  expect(wrapper.find("reasoning-block-stub").exists()).toBe(false);
  expect(wrapper.get(".agent-work-toggle").attributes("aria-expanded")).toBe("false");
  await wrapper.get(".agent-work-toggle").trigger("click");
  expect(wrapper.find("reasoning-block-stub").exists()).toBe(true);
  await wrapper.setProps({
    message: { ...message, toolActivities: [{ ...tool, status: "done", success: true }] },
  });
  expect(wrapper.get(".agent-work-toggle").attributes("aria-expanded")).toBe("true");
  wrapper.unmount();
});

it("keeps failures, retries and reasoning together until the next progress update", async () => {
  const commands: ToolActivity[] = ["first", "retry", "pending", "cancelled", "last"].map((id) => ({
    id,
    kind: "shell",
    toolName: "run_shell",
    title: id,
    status: id === "first" || id === "cancelled" ? "error" : id === "pending" ? "running" : "done",
    success: id === "retry" || id === "last",
    cancelled: id === "cancelled",
  }));
  const tool = (id: string) => ({ type: "tool" as const, id: "marker-" + id, toolActivityId: id });
  const message: ChatMessage = {
    id: "retry-run",
    sessionId: "s",
    role: "assistant",
    timestamp: 1,
    status: "streaming",
    content: "已重试。",
    reasoning: "retry",
    toolActivities: commands,
    workTimeline: [
      tool("first"),
      { type: "reasoning", id: "think", content: "retry" },
      tool("retry"),
      tool("pending"),
      tool("cancelled"),
      { type: "content", id: "note", content: "已重试。" },
      tool("last"),
    ],
  };
  const wrapper = shallowMount(AgentWorkDetails, {
    props: { message, language: "zh-CN", showExecutionProcess: true, showReasoning: true },
    global: { plugins: [createPinia()] },
  });
  const rows = () => wrapper.findAllComponents(AgentWorkSegment);
  expect(rows().map((row) => row.props("segment").type)).toEqual(["process", "content", "process"]);
  expect(rows()[0].props("headline")).toContain("其中 1 条失败");
  expect(rows()[0].props("processOpen")).toBe(false);
  expect(rows()[2].props("headline")).not.toContain("失败");
  await wrapper.setProps({
    message: {
      ...message,
      toolActivities: commands.map((a) =>
        a.id === "pending" ? { ...a, status: "error" as const } : a,
      ),
    },
  });
  expect(rows()).toHaveLength(3);
  expect(rows()[0].props("headline")).toContain("其中 2 条失败");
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

  const analysis = "## 项目入口\nmain.ts 创建应用并注册路由。";
  const closing = "上面的结论来自实际读取的文件。";
  await wrapper.setProps({
    message: {
      ...wrapper.props("message"),
      content: analysis + closing,
      workTimeline: [
        { type: "content", id: "analysis", content: analysis },
        { type: "tool", id: "tool-marker", toolActivityId: "read-1" },
        { type: "content", id: "final", content: closing },
      ],
    },
  });
  expect(wrapper.findAllComponents(AgentWorkSegment).map((s) => s.props("segment"))).toContainEqual(
    expect.objectContaining({ type: "content", content: analysis }),
  );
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

it.each(["compact", "detailed"] as const)(
  "restores each explanation above its own expandable actions in %s mode",
  async (displayMode) => {
    const tools: ToolActivity[] = ["shell", "edit", "shell", "shell"].map((kind, i) => ({
      id: String(i),
      toolName: kind === "shell" ? "run_shell" : "apply_patch",
      kind,
      title: "step " + i,
      status: "done",
      success: true,
    }));
    const marker = (id: string) => ({ type: "tool" as const, id: "t" + id, toolActivityId: id });
    const message: ChatMessage = {
      id: "history",
      sessionId: "s",
      role: "assistant",
      status: "streaming",
      timestamp: 1,
      content: "接下来验证。完成了。",
      toolActivities: tools,
      workTimeline: [
        { type: "progress", id: "p1", content: "先检查配置。" },
        marker("0"),
        marker("1"),
        { type: "content", id: "p2", content: "接下来验证。" },
        marker("2"),
        marker("3"),
        { type: "content", id: "answer", content: "完成了。" },
      ],
    };
    const wrapper = shallowMount(AgentWorkDetails, {
      props: {
        message,
        displayMode,
        showExecutionProcess: true,
        language: "zh-CN",
        duration: "12 s",
      },
      global: {
        plugins: [createPinia()],
        stubs: {
          AgentWorkSegment: false,
          Markdown: { props: ["content"], template: "<p>{{ content }}</p>" },
          ToolActivityList: {
            props: ["activities"],
            template: '<div class="steps">{{ activities.map(a => a.id).join(",") }}</div>',
          },
        },
      },
    });
    async function openFold() {
      const details = wrapper.get("details.agent-work-fold");
      (details.element as HTMLDetailsElement).open = true;
      await details.trigger("toggle");
    }
    expect(wrapper.find(".agent-work-fold").exists()).toBe(false);
    await wrapper.setProps({ message: JSON.parse(JSON.stringify({ ...message, status: "done" })) });
    expect(wrapper.find(".agent-work-fold-body").exists()).toBe(false);
    expect(wrapper.get("summary").text()).toContain("12 s");
    expect(wrapper.get(".agent-work-fold + .agent-work-content").text()).toBe("完成了。");
    await openFold();
    const body = wrapper.get(".agent-work-fold-body");
    expect(
      body.findAll(".agent-progress, .agent-narration, .agent-work-label").map((el) => el.text()),
    ).toEqual(["先检查配置。", "1 次文件操作，执行了 1 条命令", "接下来验证。", "执行了 2 条命令"]);
    const toggles = body.findAll(".agent-work-toggle");
    await toggles[1].trigger("click");
    expect(body.get(".steps").text()).toBe("2,3");
    await toggles[0].trigger("click");
    expect(body.findAll(".steps").map((el) => el.text())).toEqual(["0,1", "2,3"]);
    expect(body.text()).not.toContain("完成了。");
    wrapper.unmount();
  },
);

it.each(["compact", "detailed"] as const)(
  "folds completed commands and reasoning into one chronological group in %s mode",
  async (displayMode) => {
    const message: ChatMessage = {
      id: "grouped",
      sessionId: "s",
      role: "assistant",
      timestamp: 1,
      status: "streaming",
      content: "",
      toolActivities: ["a", "b"].map((id) => ({
        id,
        title: id,
        toolName: "run_shell",
        kind: "shell",
        status: "done",
        success: true,
      })),
      workTimeline: [
        { type: "progress", id: "p", content: "检查磁盘" },
        { type: "reasoning", id: "r1", content: "first" },
        { type: "tool", id: "t1", toolActivityId: "a" },
        { type: "reasoning", id: "r2", content: "second" },
        { type: "tool", id: "t2", toolActivityId: "b" },
        { type: "reasoning", id: "r3", content: "last" },
      ],
    };
    const wrapper = shallowMount(AgentWorkDetails, {
      props: { message, displayMode, showReasoning: true, showExecutionProcess: true },
      global: {
        plugins: [createPinia()],
        stubs: {
          AgentWorkSegment: false,
          ReasoningBlock: false,
          ToolActivityList: {
            props: ["activities"],
            template: '<div class="steps">{{activities[0].id}}</div>',
          },
        },
      },
    });
    async function openFold() {
      const fold = wrapper.get("details.agent-work-fold");
      (fold.element as HTMLDetailsElement).open = true;
      await fold.trigger("toggle");
    }
    expect(wrapper.find(".agent-work-fold").exists()).toBe(false);
    async function checkFlatReasoning() {
      const blocks = wrapper.findAll("details.reasoning-block");
      expect(blocks).toHaveLength(3);
      expect(new Set(blocks.map((block) => block.element.parentElement)).size).toBe(1);
      for (const block of blocks) {
        (block.element as HTMLDetailsElement).open = true;
        await block.trigger("toggle");
      }
      const rows = wrapper.findAll(".reasoning-body, .steps").map((el) => el.text());
      expect(rows).toEqual(["first", "a", "second", "b", "last"]);
    }
    expect(wrapper.find("details.reasoning-block").exists()).toBe(false);
    const liveGroup = wrapper.get(".agent-work-toggle");
    expect(liveGroup.attributes("aria-expanded")).toBe("false");
    await liveGroup.trigger("click");
    await checkFlatReasoning();
    await liveGroup.trigger("click");
    await wrapper.setProps({ message: { ...message, status: "done", content: "完成" } });
    await openFold();
    const toggles = wrapper.findAll(".agent-work-toggle");
    expect(toggles).toHaveLength(1);
    expect(toggles[0].attributes("aria-expanded")).toBe("false");
    expect(wrapper.find(".reasoning-block").exists()).toBe(false);
    expect(wrapper.find(".steps").exists()).toBe(false);
    await toggles[0].trigger("click");
    await checkFlatReasoning();
    await toggles[0].trigger("click");
    expect(wrapper.find(".agent-work-body").exists()).toBe(false);
    await wrapper.setProps({ showReasoning: false });
    expect(wrapper.find(".reasoning-block").exists()).toBe(false);
    wrapper.unmount();
  },
);
