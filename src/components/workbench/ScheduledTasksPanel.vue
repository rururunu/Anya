<script setup lang="ts">
import { computed, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import type { ScheduleSpec, ScheduledTask } from "@/types/schedule";

const props = defineProps<{
  sourceSessionId: string;
  language: string;
  task: ScheduledTask | null;
}>();
const emit = defineEmits<{ saved: [task: ScheduledTask]; cancel: [] }>();
const label = (en: string, zh: string) => (props.language === "zh-CN" ? zh : en);
const busy = ref(false);
const error = ref("");
const original = props.task?.spec;
const title = ref(props.task?.title ?? "");
const instruction = ref(props.task?.instruction ?? "");
const enabled = ref(props.task?.enabled ?? true);
const frequency = ref<ScheduleSpec["type"]>(original?.type ?? "daily");
const time = ref(original && "time" in original ? original.time : "09:00");
const weekday = ref(original?.type === "weekly" ? original.weekday : 0);
const minutes = ref(original?.type === "interval" ? original.everyMinutes : 60);
const date = ref(localDate(original?.type === "once" ? original.atMs : Date.now() + 3600000));
const frequencies = computed(() => ({
  once: label("Once", "单次"),
  interval: label("Interval", "按间隔"),
  daily: label("Daily", "每天"),
  weekdays: label("Weekdays (Mon–Fri)", "工作日（周一至周五）"),
  weekly: label("Weekly", "每周"),
}));
const days = computed(() =>
  Array.from({ length: 7 }, (_, i) =>
    new Intl.DateTimeFormat(props.language, { weekday: "long" }).format(new Date(2024, 0, i + 1)),
  ),
);
function localDate(ms: number) {
  const d = new Date(ms);
  return new Date(ms - d.getTimezoneOffset() * 60000).toISOString().slice(0, 16);
}
function specFromForm(): ScheduleSpec {
  switch (frequency.value) {
    case "once":
      return { type: "once", atMs: new Date(date.value).getTime() };
    case "weekdays":
      return { type: "weekdays", time: time.value };
    case "weekly":
      return { type: "weekly", time: time.value, weekday: weekday.value };
    case "interval":
      return { type: "interval", everyMinutes: minutes.value };
    default:
      return { type: "daily", time: time.value };
  }
}

const initialTiming = JSON.stringify(specFromForm());
async function save() {
  if (busy.value) return;
  const task = props.task;
  const timing = specFromForm();
  const changed = !task || initialTiming !== JSON.stringify(timing);
  if (
    timing.type === "once" &&
    (changed || (enabled.value && !task?.enabled)) &&
    !(timing.atMs > Date.now())
  ) {
    error.value = label("Choose a future time", "请选择未来的时间");
    return;
  }
  const args = {
    title: title.value.trim(),
    instruction: instruction.value.trim(),
    spec: changed ? timing : null,
  };
  busy.value = true;
  error.value = "";
  try {
    const saved = task
      ? await invoke<ScheduledTask>("update_scheduled_task", {
          ...args,
          sessionId: task.sessionId,
          id: task.id,
          enabled: enabled.value !== task.enabled ? enabled.value : null,
        })
      : await invoke<ScheduledTask>("create_scheduled_task", {
          ...args,
          sourceSessionId: props.sourceSessionId,
        });
    emit("saved", saved);
  } catch (e) {
    error.value = String(e);
  } finally {
    busy.value = false;
  }
}
</script>
<template>
  <div class="schedules">
    <p v-if="error" role="alert" class="error">{{ error }}</p>
    <form @submit.prevent="save">
      <label>
        {{ label("Task name", "任务名称") }}
        <input v-model="title" required maxlength="80" autofocus />
      </label>
      <label>
        {{ label("Instructions", "执行指令") }}
        <textarea v-model="instruction" required maxlength="8000" rows="4" />
      </label>
      <div class="schedule-settings">
        <div class="timing">
          <label>
            {{ label("Repeat", "执行频率") }}
            <select v-model="frequency">
              <option v-for="(name, key) in frequencies" :key="key" :value="key">{{ name }}</option>
            </select>
          </label>
          <label v-if="frequency === 'once'">
            {{ label("Local date and time", "本地日期和时间") }}
            <input v-model="date" type="datetime-local" required />
          </label>
          <label v-if="frequency === 'interval'">
            {{ label("Minutes", "间隔分钟") }}
            <input v-model.number="minutes" type="number" min="1" max="10080" required />
          </label>
          <label v-if="frequency === 'weekly'">
            {{ label("Weekday", "星期") }}
            <select v-model="weekday">
              <option v-for="(day, index) in days" :key="index" :value="index">{{ day }}</option>
            </select>
          </label>
          <label v-if="frequency === 'daily' || frequency === 'weekdays' || frequency === 'weekly'">
            {{ label("Local time", "本地时间") }}
            <input v-model="time" type="time" required />
          </label>
        </div>

        <label v-if="task" class="enabled">
          <span>
            {{ label("Enable schedule", "启用定时任务") }}
            <small
              v-if="
                enabled &&
                task.enabled &&
                task.nextEnabledRunMs !== null &&
                initialTiming === JSON.stringify(specFromForm())
              "
            >
              {{ label("Next run", "下次执行") }} ·
              {{
                new Date(task.nextEnabledRunMs ?? task.nextRunMs).toLocaleString(language, {
                  dateStyle: "medium",
                  timeStyle: "short",
                })
              }}
            </small>
          </span>
          <input
            v-model="enabled"
            type="checkbox"
            role="switch"
            :aria-label="label('Enable schedule', '启用定时任务')"
          />
        </label>
      </div>
      <div class="actions">
        <button type="button" :disabled="busy" @click="emit('cancel')">
          {{ label("Cancel", "取消") }}
        </button>
        <button class="primary" :disabled="busy || !title.trim() || !instruction.trim()">
          {{ label("Save", "保存") }}
        </button>
      </div>
    </form>
  </div>
</template>
<style scoped>
.schedules {
  color: var(--peek-text);
  font-size: 14px;
}
form {
  display: grid;
  gap: 16px;
  padding: 18px 22px 0;
}
label {
  display: grid;
  gap: 6px;
  min-width: 0;
  font-size: 13px;
  font-weight: 550;
}
input,
select,
textarea,
button {
  font: inherit;
  color: inherit;
}
input:not([type="checkbox"]),
select,
textarea {
  box-sizing: border-box;
  width: 100%;
  min-width: 0;
  border: 1px solid var(--peek-border);
  border-radius: 8px;
  padding: 8px 10px;
  background: var(--peek-surface);
  font-size: 14px;
  font-weight: 400;
}
textarea {
  line-height: 1.55;
  resize: vertical;
  min-height: 5em;
}
:where(input, select, textarea, button):focus-visible {
  outline: 2px solid var(--peek-accent);
  outline-offset: 2px;
}
.schedule-settings {
  border: 1px solid var(--peek-border);
  border-radius: 12px;
}
.timing {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(130px, 100%), 1fr));
  align-items: end;
  gap: 12px;
  padding: 14px;
}
.enabled {
  display: flex;
  justify-content: space-between;
  align-items: center;
  border-top: 1px solid var(--peek-border);
  padding: 12px 14px;
  cursor: pointer;
}
.enabled small {
  display: block;
  margin-top: 3px;
  color: var(--peek-muted);
  font-weight: 400;
}
.enabled input {
  appearance: none;
  display: flex;
  align-items: center;
  flex: none;
  box-sizing: border-box;
  width: 32px;
  height: 18px;
  border: 0;
  padding: 2px;
  border-radius: 12px;
  background: var(--peek-muted);
  cursor: pointer;
}
.enabled input:checked {
  background: var(--peek-accent);
}
.enabled input::before {
  content: "";
  width: 14px;
  height: 14px;
  background: var(--peek-surface);
  border-radius: 50%;
}
.enabled input:checked::before {
  transform: translateX(14px);
  background: var(--peek-primary-foreground);
}
.actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  border-top: 1px solid var(--peek-border);
  margin: 0 -22px;
  padding: 12px 22px;
}
button {
  padding: 7px 17px;
  border-radius: 8px;
  background: transparent;
  border: 1px solid var(--peek-border);
  cursor: pointer;
}
button:hover:enabled {
  border-color: var(--peek-accent);
}
.primary {
  background: var(--peek-accent);
  border-color: var(--peek-accent);
  color: var(--peek-primary-foreground);
  font-weight: 600;
}
button:disabled {
  opacity: 0.5;
  cursor: default;
}
.error {
  margin: 14px 22px 0;
  color: var(--peek-danger);
}
</style>
