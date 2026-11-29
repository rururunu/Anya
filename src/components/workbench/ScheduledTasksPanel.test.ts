// @vitest-environment happy-dom
import { flushPromises, mount } from "@vue/test-utils";
import { expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import ScheduledTasksPanel from "./ScheduledTasksPanel.vue";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const task = {
  id: "a",
  sessionId: "session-task-a",
  title: "Report",
  instruction: "Review logs",
  spec: { type: "once" as const, atMs: 1700000000123 },
  enabled: false,
  nextRunMs: 1700000000123,
  lastStatus: "done",
  lastResult: "",
};

it("edits the selected task and can reschedule a completed occurrence", async () => {
  vi.mocked(invoke).mockResolvedValue(task);
  const panel = mount(ScheduledTasksPanel, {
    props: { sourceSessionId: "unrelated", language: "en-US", task },
  });
  try {
    await panel.get("textarea").setValue("Check disk space");
    await panel.get("form").trigger("submit");
    await flushPromises();
    expect(invoke).toHaveBeenCalledWith("update_scheduled_task", {
      id: "a",
      sessionId: task.sessionId,
      title: "Report",
      instruction: "Check disk space",
      spec: null,
      enabled: null,
    });
    await panel.get("select").setValue("interval");
    await panel.get('input[type="number"]').setValue(15);
    await panel.get('input[type="checkbox"]').setValue(true);
    await panel.get("form").trigger("submit");
    await flushPromises();
    expect(invoke).toHaveBeenCalledWith(
      "update_scheduled_task",
      expect.objectContaining({
        id: "a",
        enabled: true,
        spec: { type: "interval", everyMinutes: 15 },
      }),
    );
  } finally {
    panel.unmount();
  }
});

it("returns the newly created conversation to the sidebar", async () => {
  vi.mocked(invoke).mockResolvedValue(task);
  const panel = mount(ScheduledTasksPanel, {
    props: { sourceSessionId: "source", language: "en-US", task: null },
  });
  try {
    await panel.get("input").setValue(task.title);
    await panel.get("textarea").setValue(task.instruction);
    await panel.get("select").setValue("weekdays");
    await panel.get("form").trigger("submit");
    await flushPromises();
    expect(invoke).toHaveBeenCalledWith("create_scheduled_task", {
      sourceSessionId: "source",
      title: task.title,
      instruction: task.instruction,
      spec: { type: "weekdays", time: "09:00" },
    });
    expect(panel.emitted("saved")).toEqual([[task]]);
  } finally {
    panel.unmount();
  }
});
