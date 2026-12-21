<template>
  <div ref="host" class="chart-canvas">
    <svg
      ref="svg"
      xmlns="http://www.w3.org/2000/svg"
      :viewBox="'0 0 ' + width + ' ' + height"
      :width="width"
      :height="height"
      role="img"
      :aria-label="spec.title || 'Bar chart'"
      font-size="12"
      font-family="sans-serif"
      :fill="colors.text"
    >
      <g v-for="tick in ticks" :key="tick">
        <line
          :x1="inset"
          :x2="width - 4"
          :y1="y(tick)"
          :y2="y(tick)"
          :stroke="colors.primary"
          :stroke-opacity="tick === 0 ? 0.35 : 0.17"
          :stroke-dasharray="tick === 0 ? 'none' : '4 4'"
        />
        <text :x="inset - 9" :y="y(tick) + 4" text-anchor="end">{{ format(tick) }}</text>
      </g>
      <g v-for="(bar, i) in bars" :key="i" text-anchor="middle">
        <title>{{ bar.label }} · {{ bar.text }} {{ spec.unit }}</title>
        <path :d="bar.path" :fill="colors.primary" />
        <text
          v-if="bar.show"
          :x="bar.center"
          :y="bar.textY"
          :fill="bar.inside ? colors.onBar : colors.text"
        >
          {{ bar.text }}
        </text>
        <text v-if="i % interval === 0" :x="bar.center" :y="height - 8">{{ bar.label }}</text>
      </g>
    </svg>
    <div v-if="error" role="alert">{{ error }}</div>
  </div>
</template>
<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { scaleBand, scaleLinear } from "d3-scale";
import { readThemeToken } from "@/services/theme";
import { useTheme } from "@/composables/useTheme";
import type { ChartSpec } from "@/services/chat/chartSpec";
import { exportChartPng } from "./chartExport";
const props = defineProps<{ spec: ChartSpec }>();
const { isDark } = useTheme();
const colors = computed(() => ({
  primary: readThemeToken("--peek-chart-1", "#526780"),
  text: readThemeToken("--peek-muted", "#5a5a5a"),
  onBar: isDark.value ? "#141a20" : "#fff",
}));
const host = ref<HTMLDivElement>();
const svg = ref<SVGSVGElement>();
const error = ref("");
const width = ref(600);
const height = computed(() => Math.max(190, Math.min(280, Math.round(width.value * 0.32))));
let observer: ResizeObserver | undefined;
onMounted(() => {
  if (!host.value || typeof ResizeObserver === "undefined") return;
  observer = new ResizeObserver(([entry]) => {
    if (entry?.contentRect.width) width.value = Math.round(entry.contentRect.width);
  });
  observer.observe(host.value);
});
onUnmounted(() => observer?.disconnect());
const values = computed(() => props.spec.series![0].data as number[]);
const y = computed(() => {
  const low = Math.min(0, ...values.value),
    high = Math.max(0, ...values.value);
  return scaleLinear()
    .domain([low, high || (low ? 0 : 1)])
    .nice(5)
    .range([height.value - 32, 18]);
});
const ticks = computed(() => y.value.ticks(5));
function format(n: number) {
  return n.toLocaleString("en-US", {
    maximumSignificantDigits: 6,
    notation: Math.abs(n) >= 100000 ? "compact" : "standard",
  });
}
const inset = computed(() => Math.max(...ticks.value.map((n) => format(n).length)) * 7 + 14);
const x = computed(() =>
  scaleBand<number>()
    .domain(values.value.map((_, i) => i))
    .range([inset.value, width.value - 4])
    .paddingInner(0.35)
    .paddingOuter(0.28),
);
const interval = computed(() =>
  Math.max(
    1,
    Math.ceil(
      Math.max(
        ...props.spec.x!.map((l) =>
          [...l].reduce((w, c) => w + (c.charCodeAt(0) > 255 ? 12 : 7), 8),
        ),
      ) / x.value.step(),
    ),
  ),
);
const bars = computed(() =>
  values.value.map((v, i) => {
    const center = x.value(i)! + x.value.bandwidth() / 2;
    const w = Math.min(96, x.value.bandwidth());
    const start = center - w / 2,
      end = center + w / 2;
    const base = y.value(0),
      tip = y.value(v),
      h = Math.abs(tip - base);
    const sign = v < 0 ? -1 : 1,
      r = Math.min(6, w / 2, h / 2),
      corner = tip + r * sign;
    const text = v.toLocaleString("en-US", { maximumSignificantDigits: 12 });
    const inside = h >= 24;
    return {
      center,
      label: props.spec.x![i],
      text,
      inside,
      show: text.length * 7 + 6 < w,
      textY: (inside ? (base + tip) / 2 : tip - sign * 10) + 4,
      path:
        "M" +
        start +
        "," +
        base +
        "V" +
        corner +
        "Q" +
        start +
        "," +
        tip +
        " " +
        (start + r) +
        "," +
        tip +
        "H" +
        (end - r) +
        "Q" +
        end +
        "," +
        tip +
        " " +
        end +
        "," +
        corner +
        "V" +
        base +
        "Z",
    };
  }),
);
async function downloadImage() {
  if (!svg.value) return;
  const url = URL.createObjectURL(
    new Blob([new XMLSerializer().serializeToString(svg.value)], { type: "image/svg+xml" }),
  );
  try {
    const image = new Image();
    image.src = url;
    await image.decode();
    const canvas = document.createElement("canvas");
    canvas.width = width.value * 2;
    canvas.height = height.value * 2;
    const ctx = canvas.getContext("2d")!;
    ctx.fillStyle = readThemeToken("--peek-surface", "#ffffff");
    ctx.fillRect(0, 0, canvas.width, canvas.height);
    ctx.drawImage(image, 0, 0, canvas.width, canvas.height);
    if (
      !(await exportChartPng({ getDataURL: () => canvas.toDataURL() }, props.spec.title || "Bar"))
    )
      throw new Error("PNG export failed");
    error.value = "";
  } catch {
    error.value = "Failed to export image.";
  } finally {
    URL.revokeObjectURL(url);
  }
}
defineExpose({ downloadImage });
</script>
<style scoped>
svg {
  display: block;
  width: 100%;
  height: auto;
  overflow: visible;
}
g:hover path {
  opacity: 0.82;
}
</style>
