<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref } from "vue";
import { CalendarDays, ChevronLeft, ChevronRight, X } from "@lucide/vue";
import {
  DialogClose,
  DialogContent,
  DialogOverlay,
  DialogPortal,
  DialogRoot,
  DialogTitle,
} from "reka-ui";
import { invoke } from "@tauri-apps/api/core";
import { listScheduledTasks } from "@/services/ipc/commands";
import type { ScheduledTask } from "@/types/schedule";
import { dateKey, dayCard, type DayCard, type DayStatus } from "./scheduleDays";

const props = defineProps<{ language: string }>();
const emit = defineEmits<{ changed: [] }>();
const label = (en: string, zh: string) => (props.language === "zh-CN" ? zh : en);
const statusLabels = computed<Record<DayStatus, string>>(() => ({
  scheduled: label("Scheduled", "待执行"),
  closed: label("Off", "已关闭"),
  done: label("Completed", "已完成"),
  error: label("Failed", "执行失败"),
  running: label("Running", "执行中"),
  waiting: label("Retry pending", "等待重试"),
}));
const today = ref(dateKey(new Date()));
const month = ref(new Date());
const tasks = ref<ScheduledTask[]>([]);
const loaded = ref(false);
const loadError = ref("");
const saveError = ref("");
const saving = ref(false);
const selected = ref<{ key: string; id: string | null } | null>(null);
const fromDay = ref(false);
const backButton = ref<HTMLButtonElement | null>(null);
const agenda = ref<HTMLElement | null>(null);
let trigger: HTMLElement | null = null;
let version = 0;
let timer: ReturnType<typeof setInterval>;
async function refresh() {
  const request = ++version;
  today.value = dateKey(new Date());
  try {
    const result = await listScheduledTasks();
    if (request !== version) return;
    tasks.value = result;
    loaded.value = true;
    loadError.value = "";
    if (selected.value?.id && !detail.value) {
      if (fromDay.value) selected.value.id = null;
      else selected.value = null;
    }
  } catch (e) {
    if (request === version) loadError.value = String(e);
  }
}
onMounted(() => {
  void refresh();
  timer = setInterval(refresh, 20000);
});
onUnmounted(() => {
  clearInterval(timer);
  version++;
});
const weekdays = computed(() =>
  Array.from({ length: 7 }, (_, i) =>
    new Date(2024, 0, i + 1).toLocaleDateString(props.language, { weekday: "short" }),
  ),
);
const days = computed(() => {
  const year = month.value.getFullYear(),
    m = month.value.getMonth();
  const offset = (new Date(year, m, 1).getDay() + 6) % 7;
  const count = Math.ceil((offset + new Date(year, m + 1, 0).getDate()) / 7) * 7;
  return Array.from({ length: count }, (_, i) => {
    const date = new Date(year, m, 1 - offset + i);
    const cards = tasks.value
      .map((task) => dayCard(task, date, today.value))
      .filter((c): c is DayCard => c !== null)
      .sort(
        (a, b) =>
          (a.at ?? Infinity) - (b.at ?? Infinity) ||
          a.task.title.localeCompare(b.task.title, props.language),
      );
    return { date, cards, key: dateKey(date), outside: date.getMonth() !== m };
  });
});
const pickedDay = computed(() => days.value.find((day) => day.key === selected.value?.key));
const detail = computed(() => pickedDay.value?.cards.find((c) => c.task.id === selected.value?.id));
const clock = (ms: number) =>
  new Date(ms).toLocaleTimeString(props.language, {
    hour: "2-digit",
    minute: "2-digit",
    hourCycle: "h23",
  });
function shift(offset: number) {
  month.value = new Date(month.value.getFullYear(), month.value.getMonth() + offset, 1);
}
function select(key: string, id: string | null, event: MouseEvent) {
  trigger = event.currentTarget as HTMLElement;
  fromDay.value = id === null;
  saveError.value = "";
  selected.value = { key, id };
}
async function openDayTask(id: string) {
  if (!selected.value) return;
  saveError.value = "";
  selected.value.id = id;
  await nextTick();
  backButton.value?.focus();
}
async function backToDay() {
  if (!selected.value) return;
  const id = selected.value.id;
  selected.value.id = null;
  await nextTick();
  Array.from(agenda.value?.querySelectorAll("button") ?? [])
    .find((row) => row.dataset.id === id)
    ?.focus();
}
function restoreFocus(event: Event) {
  event.preventDefault();
  trigger?.focus();
}
async function toggle() {
  if (!detail.value?.editable || !selected.value || saving.value) return;
  const { task } = detail.value;
  const date = selected.value.key;
  const skipped = !task.skippedDates?.includes(date);
  saving.value = true;
  saveError.value = "";
  try {
    await invoke("set_scheduled_day_skipped", {
      sessionId: task.sessionId,
      id: task.id,
      date,
      skipped,
    });
    const dates = new Set(task.skippedDates);
    if (skipped) dates.add(date);
    else dates.delete(date);
    task.skippedDates = [...dates];
    emit("changed");
    await refresh();
  } catch (e) {
    saveError.value = String(e);
  } finally {
    saving.value = false;
  }
}
</script>

<template>
  <section class="overview">
    <header class="toolbar">
      <h2 aria-live="polite">
        {{ month.toLocaleDateString(language, { year: "numeric", month: "long" }) }}
      </h2>
      <div class="controls">
        <button class="today-button" @click="month = new Date()">
          {{ label("Today", "今天") }}
        </button>
        <button :aria-label="label('Previous month', '上个月')" @click="shift(-1)">
          <ChevronLeft :size="16" />
        </button>
        <button :aria-label="label('Next month', '下个月')" @click="shift(1)">
          <ChevronRight :size="16" />
        </button>
      </div>
    </header>
    <p v-if="loadError" class="notice" role="alert">
      {{ loadError }}
      <button @click="refresh">{{ label("Retry", "重试") }}</button>
    </p>
    <p v-else-if="!loaded" class="notice" role="status">
      {{ label("Loading tasks…", "正在加载任务…") }}
    </p>
    <p v-else-if="!days.some((d) => !d.outside && d.cards.length)" class="notice">
      {{ label("No tasks this month", "本月暂无定时任务") }}
    </p>
    <div class="scroll peek-scrollbar">
      <div class="month-grid">
        <div v-for="w in weekdays" :key="w" class="weekday">{{ w }}</div>
        <div
          v-for="day in days"
          :key="day.key"
          class="day"
          :class="{ outside: day.outside, weekend: [0, 6].includes(day.date.getDay()) }"
        >
          <button
            type="button"
            class="day-number"
            aria-haspopup="dialog"
            :aria-label="day.key + ' · ' + label('View tasks', '查看当天任务')"
            :aria-current="day.key === today ? 'date' : undefined"
            @click="select(day.key, null, $event)"
          >
            <time :datetime="day.key">{{ day.date.getDate() }}</time>
          </button>
          <button
            v-for="card in day.cards"
            :key="card.task.id"
            class="task-card"
            :data-state="card.status"
            :title="card.task.title"
            :aria-label="
              [
                day.key,
                card.task.title,
                card.at !== null ? clock(card.at) : '',
                statusLabels[card.status],
              ]
                .filter(Boolean)
                .join(' · ')
            "
            aria-haspopup="dialog"
            @click="select(day.key, card.task.id, $event)"
          >
            <strong>{{ card.task.title }}</strong>
            <span class="meta">
              <time v-if="card.at !== null">{{ clock(card.at) }}</time>
              <span class="status">{{ statusLabels[card.status] }}</span>
            </span>
          </button>
        </div>
      </div>
    </div>
    <DialogRoot
      :open="!!pickedDay"
      @update:open="
        (open) => {
          if (!open) selected = null;
        }
      "
    >
      <DialogPortal>
        <DialogOverlay class="detail-overlay" />
        <DialogContent
          v-if="pickedDay"
          class="detail"
          :data-state-kind="detail?.status"
          :aria-describedby="undefined"
          @close-auto-focus="restoreFocus"
        >
          <header class="detail-bar">
            <button
              v-if="fromDay && detail"
              ref="backButton"
              class="back"
              type="button"
              :aria-label="label('Back to day', '返回当天任务')"
              @click="backToDay"
            >
              <ChevronLeft :size="16" />
            </button>
            <CalendarDays v-else :size="15" />
            <time :datetime="pickedDay.key">
              {{
                pickedDay.date.toLocaleDateString(language, {
                  year: "numeric",
                  month: "long",
                  day: "numeric",
                  weekday: "short",
                })
              }}
            </time>
            <DialogClose class="close" :aria-label="label('Close', '关闭')">
              <X :size="16" />
            </DialogClose>
          </header>
          <DialogTitle class="detail-title">
            {{ detail?.task.title ?? label("Tasks for the day", "当天任务") }}
          </DialogTitle>
          <template v-if="!detail">
            <p v-if="loadError" class="notice" role="alert">
              {{ loadError }}
              <button @click="refresh">{{ label("Retry", "重试") }}</button>
            </p>
            <p v-else-if="!loaded" class="notice" role="status">
              {{ label("Loading tasks…", "正在加载任务…") }}
            </p>
            <p v-else-if="!pickedDay.cards.length" class="notice">
              {{ label("No tasks scheduled for this day", "当天没有定时任务") }}
            </p>
            <ul ref="agenda" class="agenda">
              <li v-for="card in pickedDay.cards" :key="card.task.id">
                <button
                  class="task-card agenda-row"
                  :data-state="card.status"
                  :data-id="card.task.id"
                  @click="openDayTask(card.task.id)"
                >
                  <strong>{{ card.task.title }}</strong>
                  <span class="meta">
                    <time v-if="card.at !== null">{{ clock(card.at) }}</time>
                    <span class="status">{{ statusLabels[card.status] }}</span>
                  </span>
                </button>
              </li>
            </ul>
          </template>
          <template v-else>
            <div class="detail-meta">
              <span class="status">{{ statusLabels[detail.status] }}</span>
              <time v-if="detail.at !== null">{{ clock(detail.at) }}</time>
            </div>
            <p class="instruction peek-scrollbar">{{ detail.task.instruction }}</p>
            <footer v-if="detail.editable">
              <span>{{ label("Run on this day", "当天执行") }}</span>
              <button
                role="switch"
                class="day-switch"
                :aria-checked="!detail.task.skippedDates?.includes(pickedDay.key)"
                :aria-label="label('Run on this day', '当天执行')"
                :disabled="saving"
                @click="toggle"
              >
                <span />
              </button>
            </footer>
            <p
              v-else-if="
                pickedDay.key >= today && detail.status === 'closed' && !detail.task.enabled
              "
              class="pause-note"
            >
              {{
                label(
                  "This task is paused. Resume it in the task conversation to manage individual dates.",
                  "任务已暂停。在任务会话中重新开启后，即可单独调整执行日期。",
                )
              }}
            </p>
            <p v-if="saveError" class="notice" role="alert">{{ saveError }}</p>
          </template>
        </DialogContent>
      </DialogPortal>
    </DialogRoot>
  </section>
</template>
<style scoped>
.overview {
  height: 100%;
  display: flex;
  flex-direction: column;
  padding: 0 clamp(12px, 2vw, 26px) 20px;
  box-sizing: border-box;
}
.toolbar,
.controls,
.meta,
.detail-bar,
.detail-meta,
footer {
  display: flex;
  align-items: center;
}
.toolbar {
  justify-content: space-between;
  gap: 12px;
  padding: 18px 0;
}
.toolbar h2 {
  margin: 0;
  font-size: clamp(18px, 2vw, 24px);
  font-weight: 650;
  line-height: 1.25;
}
.controls {
  gap: 3px;
}
button {
  font: inherit;
  color: inherit;
  cursor: pointer;
}
.controls button,
.close {
  display: grid;
  place-items: center;
  height: 30px;
  min-width: 30px;
  padding: 0;
  border: 0;
  border-radius: 8px;
  background: transparent;
  color: var(--peek-muted);
}
.controls button:hover,
.close:hover {
  background: var(--peek-list-active);
  color: var(--peek-text);
}
.controls .today-button {
  padding: 0 12px;
  margin-right: 5px;
  border: 1px solid var(--peek-border);
  font-size: 13px;
}
button:focus-visible {
  outline: 2px solid var(--peek-focus);
  outline-offset: 1px;
}
.scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
  border: 1px solid var(--peek-border);
  border-radius: 12px;
  overscroll-behavior: contain;
}
.month-grid {
  display: grid;
  grid-template-columns: repeat(7, minmax(0, 1fr));
  grid-template-rows: 32px;
  grid-auto-rows: minmax(92px, auto);
  gap: 1px;
  background: var(--peek-border);
  min-height: 100%;
  min-width: 630px;
}
.weekday {
  position: sticky;
  top: 0;
  z-index: 1;
  background: var(--peek-bg);
  color: var(--peek-muted);
  padding: 7px 10px;
  font-size: 12px;
  font-weight: 550;
}
.day {
  position: relative;
  min-width: 0;
  padding: 6px;
  background: var(--peek-surface);
}
.weekend,
.outside {
  background: color-mix(in srgb, var(--peek-bg) 68%, var(--peek-surface));
}
.day-number {
  border: 0;
  background: transparent;
  padding: 0;
  display: grid;
  place-items: center;
  margin: 0 0 4px auto;
  width: 23px;
  height: 23px;
  border-radius: 50%;
  font-size: 12px;
  font-weight: 550;
  font-variant-numeric: tabular-nums;
}
.day-number::after {
  content: "";
  position: absolute;
  inset: 0;
}
.day-number:hover:not([aria-current="date"]) {
  background: var(--peek-list-active);
}
.day > .task-card {
  position: relative;
}
.agenda {
  list-style: none;
  display: grid;
  gap: 6px;
  padding: 0;
  margin: 0;
}
.agenda-row {
  padding: 10px 12px;
}
.agenda-row strong {
  white-space: normal;
  overflow-wrap: anywhere;
}
.back {
  display: grid;
  place-items: center;
  border: 0;
  border-radius: 6px;
  width: 26px;
  height: 26px;
  background: transparent;
}
.back:hover {
  background: var(--peek-list-active);
}
.outside .day-number {
  color: var(--peek-faint);
}
.day-number[aria-current="date"] {
  background: var(--peek-accent);
  color: var(--peek-accent-fg);
}
.task-card,
.detail {
  --tone: var(--peek-accent);
}
[data-state="done"],
[data-state-kind="done"] {
  --tone: var(--peek-success);
}
[data-state="closed"],
[data-state-kind="closed"] {
  --tone: var(--peek-faint);
}
[data-state="error"],
[data-state-kind="error"] {
  --tone: var(--peek-danger);
}
[data-state="running"],
[data-state-kind="running"] {
  --tone: var(--peek-info);
}
[data-state="waiting"],
[data-state-kind="waiting"] {
  --tone: var(--peek-warning);
}
.task-card {
  display: block;
  width: 100%;
  text-align: start;
  border-radius: 7px;
  border: 0;
  padding: 6px 8px;
  background: color-mix(in srgb, var(--tone) 8%, var(--peek-surface));
}
.task-card + .task-card {
  margin-top: 4px;
}
.task-card:hover {
  background: color-mix(in srgb, var(--tone) 15%, var(--peek-surface));
}
.task-card strong {
  display: block;
  font-size: 13px;
  font-weight: 600;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}
.task-card[data-state="closed"] strong {
  color: var(--peek-muted);
}
.meta,
.detail-meta {
  flex-wrap: wrap;
  gap: 2px 8px;
  font-size: 11px;
  color: var(--peek-muted);
  font-variant-numeric: tabular-nums;
}
.meta {
  margin-top: 3px;
}
.status {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  color: color-mix(in srgb, var(--tone) 70%, var(--peek-text));
}
.status::before {
  content: "";
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: var(--tone);
}
.notice {
  margin: 0 0 12px;
  font-size: 13px;
  color: var(--peek-muted);
  overflow-wrap: anywhere;
}
.notice[role="alert"] {
  color: var(--peek-danger);
}
.pause-note {
  margin: 16px 0 0;
  color: var(--peek-muted);
  font-size: 12px;
  line-height: 1.6;
}
.detail-overlay {
  position: fixed;
  inset: 0;
  z-index: 46;
  background: rgb(15 16 20 / 27%);
}
.detail {
  position: fixed;
  z-index: 47;
  top: 50%;
  left: 50%;
  transform: translate(-50%, -50%);
  width: min(410px, calc(100vw - 48px));
  max-height: calc(100dvh - 48px);
  overflow: auto;
  box-sizing: border-box;
  padding: 19px 22px 20px;
  border: 1px solid var(--peek-border);
  border-radius: 16px;
  color: var(--peek-text);
  background: var(--peek-surface);
  box-shadow: 0 16px 56px var(--peek-shadow);
}
.detail-bar {
  gap: 7px;
  color: var(--peek-muted);
  font-size: 12px;
}
.close {
  margin-inline-start: auto;
}
.detail-title {
  margin: 12px 0 7px;
  font-size: 21px;
  line-height: 1.35;
  font-weight: 650;
  overflow-wrap: anywhere;
}
.detail-meta {
  gap: 9px;
  font-size: 12px;
}
.detail-meta .status {
  padding: 2px 7px;
  border-radius: 5px;
  background: color-mix(in srgb, var(--tone) 11%, transparent);
}
.instruction {
  margin: 18px 0 0;
  font-size: 14px;
  line-height: 1.65;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}
footer {
  justify-content: space-between;
  gap: 12px;
  margin-top: 20px;
  border-top: 1px solid var(--peek-border);
  padding-top: 15px;
  font-size: 13px;
}
.day-switch {
  width: 34px;
  height: 20px;
  border: 0;
  padding: 3px;
  border-radius: 12px;
  background: var(--peek-faint);
}
.day-switch span {
  display: block;
  width: 14px;
  height: 14px;
  border-radius: 50%;
  background: var(--peek-surface);
}
.day-switch[aria-checked="true"] {
  background: var(--peek-accent);
}
.day-switch[aria-checked="true"] span {
  transform: translateX(14px);
  background: var(--peek-accent-fg);
}
.day-switch:disabled {
  opacity: 0.6;
}
@media (max-width: 680px) {
  .overview {
    padding: 0 10px 12px;
  }
  .toolbar {
    padding: 12px 0;
  }
}
</style>
