// @vitest-environment happy-dom
import { mount } from "@vue/test-utils";
import { expect, it } from "vitest";
import type { MascotActivity, MascotState } from "@/types/mascot";
import WorkbenchSessionActivity from "./WorkbenchSessionActivity.vue";
import WorkbenchSessionList from "./WorkbenchSessionList.vue";

it("shows each active session's mascot, including background sessions awaiting input", async () => {
  const wrapper = mount(WorkbenchSessionList, {
    props: {
      sessions: ["foreground", "background", "background-sub-reader", "idle"].map((sessionId) => ({
        sessionId,
        preview: sessionId,
        updatedAt: 0,
        messageCount: 0,
        turnCount: 0,
        estimatedTokens: 0,
      })),
      activeSessionId: "foreground",
      language: "en-US",
      untitledLabel: "Untitled",
      archiveLabel: "Archive",
      archivedLabel: "Archived",
      renameLabel: "Rename",
      regenerateTitleLabel: "Regenerate title",
      deleteLabel: "Delete",
      generatingTitleLabel: "Generating title",
      sessionMenuLabel: "Session menu",
      runningSessionStates: new Map<string, MascotState>([
        ["foreground", "thinking"],
        ["background", "working"],
        ["background-sub-reader", "working"],
      ]),
      runningSessionActivities: new Map<string, MascotActivity>([
        ["background", "editing"],
        ["background-sub-reader", "reading"],
      ]),
      attentionSessionIds: [],
      unreadSessionIds: [],
    },
    global: { stubs: { WelcomePortrait: true } },
  });

  try {
    const [foreground, background, child, idle] = wrapper.findAll(".session-row");
    expect(foreground.get('[role="status"]').text()).toBe("Thinking");
    expect(background.get('[role="status"]').text()).toBe("Editing files");
    expect(child.get('[role="status"]').text()).toBe("Reading or searching");
    expect(child.getComponent(WorkbenchSessionActivity).props("activity")).toBe("reading");
    expect(idle.find(".session-portrait").exists()).toBe(false);
    await child.trigger("keydown.enter");
    expect(wrapper.emitted("select")).toEqual([["background-sub-reader"]]);

    await wrapper.setProps({
      runningSessionStates: new Map([
        ["foreground", "talking"],
        ["background", "working"],
      ]),
      attentionSessionIds: ["background"],
      pendingInteractions: {
        background: {
          kind: "tool_approval",
          value: { requestId: "check", toolName: "edit", title: "Edit file" },
        },
        "background-sub-reader": {
          kind: "ask_user",
          value: { requestId: "question", questions: [] },
        },
      },
    });
    expect(foreground.get('[role="status"]').text()).toBe("Replying");
    expect(background.getComponent(WorkbenchSessionActivity).props("state")).toBe("waiting");
    expect(background.get('[role="status"]').text()).toBe("Waiting for approval");
    expect(child.get('[role="status"]').text()).toBe("Waiting for answer");

    await wrapper.setProps({ archiveVisualState: { background: "shown" } });
    expect(background.find(".session-portrait").exists()).toBe(false);
    expect(background.get(".session-archived-mark").text()).toBe("Archived");

    await wrapper.setProps({
      runningSessionStates: new Map(),
      attentionSessionIds: [],
      pendingInteractions: {},
      unreadSessionIds: ["foreground"],
    });
    expect(wrapper.findAll(".session-row.is-running")).toHaveLength(0);
    expect(wrapper.findAll(".session-portrait")).toHaveLength(0);
    expect(foreground.get(".unread-dot").exists()).toBe(true);
    await wrapper.setProps({ scheduleUnread: new Map([["background", { count: 3 }]]) });
    expect(background.get('[aria-label="3 unread messages"]').text()).toBe("");
    expect(foreground.find(".unread-dot").exists()).toBe(false);
  } finally {
    wrapper.unmount();
  }
});
