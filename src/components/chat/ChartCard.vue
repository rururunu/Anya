<template>
  <section class="chart-card">
    <header class="chart-card-header">
      <component :is="icon" :size="17" aria-hidden="true" />
      <span class="chart-card-title">{{ spec.title || chartLabel }}</span>
      <span v-if="spec.title || simpleBar" class="chart-card-type" :title="chartLabel">
        <i />
        {{ simpleBar ? spec.series?.[0].data.length + " / " + spec.x?.length : chartLabel }}
      </span>
    </header>
    <div v-if="metric" class="metric">
      <div>
        <div class="caption">{{ metric.label }}</div>
        <div class="value">
          {{ metric.value }}
          <span>{{ spec.unit }}</span>
        </div>
      </div>
      <div v-if="metric.change" class="comparison">
        <span class="change" :class="{ down: metric.change.down }">
          <component :is="metric.change.down ? ArrowDownRight : ArrowUpRight" :size="15" />
          {{ metric.change.text }}
        </span>
        <div class="caption">
          {{ metric.change.end }} {{ zh ? "对比" : "vs." }} {{ metric.change.base }}
        </div>
      </div>
    </div>
    <div class="plot">
      <BarPlot v-if="simpleBar" ref="plot" :spec="spec" />
      <EChartCanvas v-else ref="plot" :spec="spec" />
    </div>
    <footer>
      <button class="source-toggle" type="button" :aria-expanded="open" @click="open = !open">
        <CodeXml :size="15" />
        {{ zh ? "查看图表数据" : "View chart data" }}
        <ChevronDown :size="14" :class="{ flipped: open }" />
      </button>
      <button
        type="button"
        class="chart-copy-button"
        :class="{ copied }"
        :aria-label="copyLabel"
        :title="copyLabel"
        @click="copyData"
      >
        <component :is="copyIcon" :size="13" :stroke-width="2" aria-hidden="true" />
      </button>
      <button
        type="button"
        class="chart-copy-button"
        :aria-label="downloadLabel"
        :disabled="!plot?.downloadImage"
        :title="downloadLabel"
        @click="downloadImage"
      >
        <Download :size="13" :stroke-width="2" aria-hidden="true" />
      </button>
    </footer>
    <pre v-if="open" class="chart-source">{{ JSON.stringify(spec, null, 2) }}</pre>
  </section>
</template>
<script setup lang="ts">
import {
  ChartNoAxesCombined,
  ChartPie,
  ChartNetwork,
  ChartLine,
  Gauge,
  ArrowUpRight,
  ArrowDownRight,
  CodeXml,
  ChevronDown,
  Check,
  Copy,
  Download,
} from "@lucide/vue";
import { h, computed, defineAsyncComponent, ref, onUnmounted } from "vue";
import { copyText } from "@/services/clipboard";
import type { ChartSpec, ChartType } from "@/services/chat/chartSpec";
import BarPlot from "./BarPlot.vue";
import { chartMetric, canDrawBars } from "./chartMetric";
const EChartCanvas = defineAsyncComponent({
  loader: () => import("./EChartCanvas.vue"),
  delay: 0,
  loadingComponent: () =>
    h("div", { class: "chart-canvas loading", style: "height:260px", "aria-busy": true }),
  errorComponent: () => h("div", { role: "alert" }, zh ? "图表加载失败" : "Chart failed to load"),
});
const TYPE_LABELS: Record<ChartType, string> = {
  bar: "Bar",
  line: "Line",
  scatter: "Scatter",
  pie: "Pie",
  funnel: "Funnel",
  gauge: "Gauge",
  radar: "Radar",
  heatmap: "Heatmap",
  candlestick: "Candlestick",
  treemap: "Treemap",
  sankey: "Sankey",
  graph: "Graph",
  parallel: "Parallel",
  bar3d: "3D Bar",
  scatter3d: "3D Scatter",
  surface: "3D Surface",
  line3d: "3D Line",
  custom: "Custom",
};

const props = defineProps<{ spec: ChartSpec }>();
const zh = document.documentElement.lang.startsWith("zh");
const open = ref(false);
const plot = ref<{ downloadImage: () => Promise<void> }>();
const copied = ref(false);
let resetTimer: number | undefined;
const simpleBar = computed(() => canDrawBars(props.spec));
const metric = computed(() => chartMetric(props.spec, zh));
const icon = computed(() => {
  switch (props.spec.type) {
    case "pie":
      return ChartPie;
    case "gauge":
      return Gauge;
    case "graph":
      return ChartNetwork;
    case "line":
      return ChartLine;
    default:
      return ChartNoAxesCombined;
  }
});
const chartLabel = computed(() => TYPE_LABELS[props.spec.type]);
const copyIcon = computed(() => (copied.value ? Check : Copy));
const copyLabel = computed(() =>
  copied.value ? (zh ? "已复制" : "Copied") : zh ? "复制数据" : "Copy data",
);
const downloadLabel = zh ? "下载图片" : "Download image";
function downloadImage() {
  void plot.value?.downloadImage?.();
}
async function copyData() {
  try {
    await copyText(JSON.stringify(props.spec, null, 2));
    copied.value = true;
  } catch (error) {
    console.error("failed to copy chart data:", error);
  }
  window.clearTimeout(resetTimer);
  resetTimer = window.setTimeout(() => {
    copied.value = false;
  }, 1600);
}

onUnmounted(() => window.clearTimeout(resetTimer));
</script>
<style scoped>
.chart-card {
  container-type: inline-size;
  --rule: color-mix(in srgb, var(--peek-chart-1) 19%, var(--peek-surface));
  margin: 1em 0;
  overflow: hidden;
  border: 1px solid var(--rule);
  border-radius: 18px;
  background: var(--peek-surface);
  box-shadow: 0 3px 16px rgb(20 36 55 / 3%);
  color: var(--peek-text);
  font-variant-numeric: tabular-nums;
  line-height: 1.4;
}
.chart-card-header,
.metric,
footer,
.source-toggle,
.change,
.chart-card-type {
  display: flex;
  align-items: center;
  gap: 9px;
}
.chart-card-header,
.metric,
.plot {
  padding-inline: clamp(14px, 3cqw, 26px);
}
.chart-card-header {
  padding-block: 18px 16px;
}
.chart-card-header svg {
  flex: none;
}
.chart-card-title {
  font-size: 14px;
  font-weight: 550;
  overflow-wrap: anywhere;
}
.chart-card-type {
  margin-left: auto;
  border: 1px solid var(--rule);
  padding: 4px 9px;
  border-radius: 7px;
  font-size: 11px;
  color: var(--peek-muted);
  gap: 6px;
  white-space: nowrap;
}
.chart-card-type i {
  width: 6px;
  height: 6px;
  background: var(--peek-chart-1);
  border-radius: 50%;
}
.metric {
  justify-content: space-between;
  margin: 4px 0 12px;
  flex-wrap: wrap;
  overflow-wrap: anywhere;
}
.caption {
  font-size: 12px;
  color: var(--peek-muted);
}
.value {
  font-size: clamp(26px, 5cqw, 38px);
  font-weight: 600;
  letter-spacing: -0.035em;
  line-height: 1.2;
  margin-top: 6px;
}
.value span {
  font-size: 0.64em;
  color: var(--peek-muted);
  margin-left: 5px;
  letter-spacing: 0;
  font-weight: 400;
}
.comparison {
  text-align: right;
}
.change {
  display: inline-flex;
  font-size: 13px;
  gap: 3px;
  padding: 5px 8px;
  color: var(--peek-success);
  background: color-mix(in srgb, currentColor 9%, transparent);
  border-radius: 7px;
  margin-bottom: 6px;
}
.down {
  color: var(--peek-danger);
}
.plot {
  padding-bottom: 14px;
}
footer {
  border-top: 1px solid var(--rule);
  padding: 6px 12px;
  gap: 2px;
}
.source-toggle {
  flex: 1;
  font-size: 12px;
  color: var(--peek-muted);
  cursor: pointer;
  min-height: 28px;
  background: none;
  border: 0;
  padding: 0 6px;
}
.source-toggle:hover {
  color: var(--peek-text);
}
.source-toggle svg:last-child {
  margin-left: auto;
}
.flipped {
  transform: rotate(180deg);
}
.chart-card .chart-source {
  margin: 0;
  max-height: 300px;
  overflow: auto;
  padding: 16px 20px;
  background: var(--peek-bg);
  font-size: 12px;
  white-space: pre;
  user-select: text;
}
.chart-copy-button {
  box-sizing: border-box;
  flex: none;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 24px;
  padding: 0;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--peek-code-icon, var(--peek-code-fg, var(--peek-text)));
  cursor: pointer;
}

.chart-copy-button svg {
  display: block;
  width: 13px;
  height: 13px;
}

.chart-copy-button:hover {
  background: var(--peek-code-hover-bg, color-mix(in srgb, var(--peek-text) 8%, transparent));
  color: var(--peek-code-fg, var(--peek-text));
}

.chart-copy-button:focus-visible {
  outline: 2px solid color-mix(in srgb, var(--peek-accent) 55%, transparent);
  outline-offset: 1px;
}

.chart-copy-button.copied {
  color: #36a269;
}
</style>
