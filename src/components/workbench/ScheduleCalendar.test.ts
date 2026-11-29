// @vitest-environment happy-dom
import { mount, flushPromises } from "@vue/test-utils";
import { it, expect, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import ScheduleCalendar from "./ScheduleCalendar.vue";
import type { ScheduledTask } from "@/types/schedule";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
it("shows the selected task's future weekdays and switches only that task", async () => {
  const task: ScheduledTask = {
    id: "a",
    sessionId: "session-task-a",
    title: "Report",
    instruction: "Report",
    spec: { type: "weekdays", time: "09:00" },
    enabled: true,
    nextRunMs: new Date(2099, 0, 5, 9).getTime(),
    lastStatus: "idle",
    lastResult: "",
  };
  const panel = mount(ScheduleCalendar, { props: { task, language: "en-US" } });
  try {
    const planned = panel.findAll(".planned").map((d) => Number(d.text()));
    const expected = Array.from({ length: 27 }, (_, i) => i + 5).filter(
      (d) => ![0, 6].includes(new Date(2099, 0, d).getDay()),
    );
    expect(planned).toEqual(expected);
    const first = panel.get(".planned");
    const date = first.attributes("aria-label")!;
    await first.trigger("click");
    const daySwitch = panel.get('.day-action [role="switch"]');
    expect(daySwitch.attributes("aria-checked")).toBe("true");
    await daySwitch.trigger("click");
    await flushPromises();
    expect(invoke).toHaveBeenCalledWith("set_scheduled_day_skipped", {
      sessionId: task.sessionId,
      id: task.id,
      date,
      skipped: true,
    });
    await panel.setProps({ task: { ...task, skippedDates: [date] } });
    expect(panel.get(".skipped").attributes("aria-pressed")).toBe("true");
    expect(daySwitch.attributes("aria-checked")).toBe("false");
    await daySwitch.trigger("click");
    await flushPromises();
    expect(invoke).toHaveBeenCalledWith("set_scheduled_day_skipped", {
      sessionId: task.sessionId,
      id: task.id,
      date,
      skipped: false,
    });
    await panel.get('[aria-label="Next month"]').trigger("click");
    expect(panel.get("h3").text()).toContain("February");
    await panel.get('[role="switch"]').trigger("click");
    await flushPromises();
    expect(invoke).toHaveBeenCalledWith("update_scheduled_task", {
      id: "a",
      sessionId: task.sessionId,
      enabled: false,
    });
    await panel.setProps({ task: { ...task, enabled: false } });
    expect(panel.findAll(".planned")).toHaveLength(0);
    await panel.get('[role="switch"]').trigger("click");
    expect(invoke).toHaveBeenCalledWith("update_scheduled_task", {
      id: "a",
      sessionId: task.sessionId,
      enabled: true,
    });
  } finally {
    panel.unmount();
  }
});
