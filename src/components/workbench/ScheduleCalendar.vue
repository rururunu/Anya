<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { CalendarDays, ChevronLeft, ChevronRight, Pencil } from "@lucide/vue";
import { invoke } from "@tauri-apps/api/core";
import type { ScheduledTask } from "@/types/schedule";
import { dateKey, occurrence } from "./scheduleDays";

const props = defineProps<{ task: ScheduledTask; language: string }>();
const emit = defineEmits<{ changed: []; edit: [event: MouseEvent] }>();
const label = (en: string, zh: string) => (props.language === "zh-CN" ? zh : en);
const now = ref(Date.now());
const month = ref(
  new Date(props.task.enabled ? Math.max(now.value, props.task.nextRunMs) : now.value),
);
const busy = ref(false);
const error = ref("");
let timer: ReturnType<typeof setInterval>;
onMounted(() => {
  timer = setInterval(() => {
    now.value = Date.now();
    if (props.task.enabled && props.task.nextRunMs <= now.value) emit("changed");
  }, 30000);
});
onUnmounted(() => clearInterval(timer));
const format = (date: Date, options: Intl.DateTimeFormatOptions) =>
  date.toLocaleString(props.language, options);
const weekdays = computed(() =>
  Array.from({ length: 7 }, (_, i) => format(new Date(2024, 0, i + 1), { weekday: "short" })),
);
const rule = computed(() => {
  const s = props.task.spec;
  switch (s.type) {
    case "once":
      return label("Once", "单次");
    case "interval":
      return label(`Every ${s.everyMinutes} min`, `每隔 ${s.everyMinutes} 分钟`);
    case "daily":
      return label("Daily", "每天") + " · " + s.time;
    case "weekdays":
      return label("Mon–Fri", "周一至周五") + " · " + s.time;
    default:
      return weekdays.value[s.weekday] + " · " + s.time;
  }
});
const selected = ref("");
const nextRun = computed(() =>
  props.task.nextEnabledRunMs === undefined ? props.task.nextRunMs : props.task.nextEnabledRunMs,
);
async function changeDay(skipped: boolean) {
  if (busy.value || !selected.value) return;
  busy.value = true;
  error.value = "";
  try {
    await invoke("set_scheduled_day_skipped", {
      sessionId: props.task.sessionId,
      id: props.task.id,
      date: selected.value,
      skipped,
    });
    emit("changed");
  } catch (e) {
    error.value = String(e);
  } finally {
    busy.value = false;
  }
}
function shiftMonth(offset: number) {
  month.value = new Date(month.value.getFullYear(), month.value.getMonth() + offset, 1);
}
const days = computed(() => {
  const year = month.value.getFullYear(),
    m = month.value.getMonth();
  const offset = (new Date(year, m, 1).getDay() + 6) % 7;
  return Array.from({ length: new Date(year, m + 1, 0).getDate() }, (_, i) => {
    const date = new Date(year, m, i + 1);
    return {
      number: i + 1,
      key: dateKey(date),
      skipped: props.task.skippedDates?.includes(dateKey(date)) ?? false,
      future: dateKey(date) >= dateKey(new Date(now.value)),
      column: i === 0 ? offset + 1 : undefined,
      planned:
        props.task.enabled && occurrence(date, props.task.spec, props.task.nextRunMs) !== null,
      today: date.toDateString() === new Date(now.value).toDateString(),
    };
  });
});
const selectedDay = computed(() =>
  days.value.find((d) => d.key === selected.value && d.future && (d.planned || d.skipped)),
);
async function toggle(event: MouseEvent) {
  if (busy.value) return;
  if (
    !props.task.enabled &&
    props.task.spec.type === "once" &&
    props.task.spec.atMs <= Date.now()
  ) {
    emit("edit", event);
    return;
  }
  busy.value = true;
  error.value = "";
  try {
    await invoke("update_scheduled_task", {
      sessionId: props.task.sessionId,
      id: props.task.id,
      enabled: !props.task.enabled,
    });
    emit("changed");
  } catch (e) {
    error.value = String(e);
  } finally {
    busy.value = false;
  }
}
</script>
<template>
  <section class="calendar peek-scrollbar" :aria-label="label('Task calendar', '任务日历')">
    <article class="card summary">
      <div class="heading">
        <h2>{{ task.title }}</h2>
        <button
          class="edit"
          @click="emit('edit', $event)"
          :aria-label="label('Edit task', '编辑任务')"
          :title="label('Edit task', '编辑任务')"
        >
          <Pencil :size="15" />
        </button>
      </div>
      <div v-if="task.enabled && nextRun != null" class="next">
        <span>{{ label("Next run", "下次执行") }}</span>
        <time :datetime="new Date(nextRun!).toISOString()">
          <b>{{ format(new Date(nextRun!), { hour: "2-digit", minute: "2-digit" }) }}</b>
          {{ format(new Date(nextRun!), { year: "numeric", month: "short", day: "numeric" }) }}
        </time>
      </div>
      <footer>
        <span class="rule">{{ rule }}</span>
        <div class="state">
          {{ task.enabled ? label("Enabled", "已开启") : label("Off", "已关闭") }}
          <button
            class="switch"
            role="switch"
            :aria-label="label('Enable task', '启用任务')"
            :aria-checked="task.enabled"
            :disabled="busy"
            @click="toggle"
          >
            <span />
          </button>
        </div>
      </footer>
      <p v-if="error" role="alert">{{ error }}</p>
    </article>
    <section class="card month" :aria-label="label('Task calendar', '任务日历')">
      <div class="month-bar">
        <CalendarDays :size="17" aria-hidden="true" />
        <h3>{{ format(month, { year: "numeric", month: "long" }) }}</h3>
        <button @click="month = new Date()">{{ label("Today", "今天") }}</button>
        <button :aria-label="label('Previous month', '上个月')" @click="shiftMonth(-1)">
          <ChevronLeft :size="16" />
        </button>
        <button :aria-label="label('Next month', '下个月')" @click="shiftMonth(1)">
          <ChevronRight :size="16" />
        </button>
      </div>
      <div class="grid">
        <span v-for="w in weekdays" :key="w" class="weekday">{{ w }}</span>
        <button
          type="button"
          v-for="d in days"
          :key="d.number"
          class="day"
          :style="{ gridColumn: d.column }"
          :class="{ planned: d.planned && !d.skipped, skipped: d.skipped, today: d.today }"
          :disabled="!d.future || (!d.planned && !d.skipped) || busy"
          :aria-pressed="selected === d.key"
          @click="selected = selected === d.key ? '' : d.key"
          :aria-current="d.today ? 'date' : undefined"
          :aria-label="d.key + (d.skipped ? ' · ' + label('Skipped', '已跳过') : '')"
        >
          <span>{{ d.number }}</span>
        </button>
      </div>
      <div v-if="selectedDay" class="day-action">
        <strong>{{ selectedDay.key }}</strong>
        <div class="state">
          {{ label("Run on this day", "当天执行") }}
          <button
            type="button"
            class="switch"
            role="switch"
            :aria-label="selectedDay.key + ' · ' + label('Run on this day', '当天执行')"
            :aria-checked="!selectedDay.skipped"
            :disabled="busy"
            @click="changeDay(!selectedDay.skipped)"
          >
            <span />
          </button>
        </div>
      </div>
      <div class="legend">
        <i />
        {{ label("Scheduled dates", "计划执行日") }}
      </div>
    </section>
  </section>
</template>
<style scoped>
.calendar {
  --ink: var(--peek-accent);
  --ink-soft: color-mix(in srgb, var(--peek-accent) 12%, var(--paper));
  --ink-muted: color-mix(in srgb, var(--peek-accent) 20%, transparent);
  --paper: var(--peek-surface, var(--peek-bg, white));
  flex: 1;
  min-height: 0;
  overflow: auto;
  display: flex;
  flex-direction: column;
  gap: 14px;
  padding: clamp(12px, 4cqw, 24px);
  color: var(--peek-text);
  font-size: 13px;
}
.card {
  flex: none;
  border: 1px solid var(--peek-border);
  border-radius: 17px;
  background: var(--paper);
  padding: clamp(14px, 4cqw, 23px);
  box-shadow: 0 2px 7px rgb(0 0 0 / 4%);
}
.summary {
  background: linear-gradient(120deg, var(--ink-soft), var(--paper) 85%);
}
.heading,
.month-bar,
footer,
.state,
.legend,
time {
  display: flex;
  align-items: center;
  gap: 8px;
}
h2,
h3 {
  margin: 0;
  flex: 1;
  min-width: 0;
  overflow-wrap: anywhere;
}
h2 {
  font-size: 17px;
  line-height: 1.45;
  font-weight: 650;
}
h3 {
  font-size: 15px;
}
button {
  display: inline-grid;
  place-items: center;
  flex: none;
  min-width: 27px;
  min-height: 27px;
  border: 0;
  border-radius: 8px;
  padding: 4px;
  color: inherit;
  background: transparent;
  font: inherit;
  cursor: pointer;
}
button:hover {
  background: var(--peek-hover-bg);
}
button:focus-visible {
  outline: 2px solid var(--ink);
  outline-offset: 2px;
}
.edit {
  border: 1px solid var(--peek-border);
  background: var(--paper);
}
.next {
  margin: 18px 0;
  color: var(--peek-muted);
  font-size: 12px;
}
time {
  flex-wrap: wrap;
  align-items: baseline;
  gap: 10px;
  font-variant-numeric: tabular-nums;
}
time b {
  color: var(--peek-text);
  font-size: 32px;
  line-height: 1.3;
  letter-spacing: -0.04em;
  font-weight: 600;
}
footer {
  margin-top: 14px;
  padding-top: 13px;
  border-top: 1px solid var(--peek-border);
  justify-content: space-between;
  flex-wrap: wrap;
}
.rule {
  font-weight: 550;
}
.state,
.legend,
.weekday {
  font-size: 12px;
  color: var(--peek-muted);
}
.switch {
  display: flex;
  align-items: center;
  width: 32px;
  min-height: 18px;
  padding: 2px;
  background: var(--peek-muted);
  border-radius: 20px;
}
.switch[aria-checked="true"] {
  background: var(--ink);
}
.switch span {
  width: 14px;
  height: 14px;
  background: var(--peek-primary-foreground, var(--peek-surface, white));
  border-radius: 50%;
}
.switch[aria-checked="true"] span {
  transform: translateX(14px);
}
.month-bar {
  margin-bottom: 14px;
  gap: 4px;
}
.month-bar > svg {
  margin-right: 4px;
  color: var(--ink);
}
.month-bar button:first-of-type {
  border: 1px solid var(--peek-border);
  padding-inline: 8px;
  font-size: 12px;
}
.grid {
  display: grid;
  grid-template-columns: repeat(7, minmax(0, 1fr));
  gap: 4px 0;
  text-align: center;
}
.weekday {
  padding: 5px 0 8px;
}
.day {
  display: grid;
  place-items: center;
  font-variant-numeric: tabular-nums;
  justify-self: center;
  width: min(100%, 32px);
  min-width: 0;
  aspect-ratio: 1;
  border-radius: 50%;
  padding: 0;
}
.day:disabled {
  cursor: default;
  background: transparent;
}
.day[aria-pressed="true"] span {
  outline: 2px solid var(--ink);
}
.skipped span {
  text-decoration: line-through;
  border: 1px dashed var(--peek-muted);
  color: var(--peek-muted);
}
.day-action {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  margin-top: 12px;
}
.day span {
  width: min(100%, 32px);
  aspect-ratio: 1;
  display: grid;
  place-items: center;
  border-radius: 50%;
}
.planned span {
  color: var(--ink);
  background: color-mix(in srgb, var(--peek-accent) 18%, var(--paper));
  font-weight: 650;
}
.today span {
  outline: 1px solid currentColor;
  outline-offset: -1px;
}
.legend {
  margin-top: 14px;
  gap: 6px;
}
.legend i {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--ink);
}
</style>
