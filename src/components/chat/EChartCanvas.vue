<template>
  <div
    ref="chartEl"
    class="chart-canvas"
    :class="{ tall: tallChart, loading: !chartReady && !errorMessage }"
    :aria-busy="!chartReady && !errorMessage"
  />
  <div v-if="errorMessage" class="chart-error" role="alert">{{ errorMessage }}</div>
</template>
<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import { useTheme } from "@/composables/useTheme";
import { readThemeToken } from "@/services/theme";
import { exportChartPng } from "./chartExport";
import { echarts, ensureChartModules, GL_TYPES } from "./chartEcharts";
import { treemapSeriesData } from "@/services/chat/chartView";
import type { ChartSpec } from "@/services/chat/chartSpec";
// Everyday series register in chartEcharts.ts; rarer 2D series + echarts-gl
// load on demand so the ChartCard async chunk stays under the Vite size warn.

type EChartsInstance = ReturnType<typeof echarts.init>;
type EChartsCoreOption = Parameters<EChartsInstance["setOption"]>[0];

interface ChartTheme {
  palette: string[];
  axisText: string;
  labelText: string;
  splitLine: string;
  cardBg: string;
  success: string;
  danger: string;
}

const FALLBACK_PALETTE = [
  "#526780",
  "#57958b",
  "#cd916a",
  "#b66e7c",
  "#887aa8",
  "#729eb7",
  "#c7ad65",
  "#93a27a",
];

const props = defineProps<{ spec: ChartSpec }>();

const chartEl = ref<HTMLDivElement | null>(null);
const { isDark } = useTheme();

const chartReady = ref(false);
const tallChart = computed(
  () =>
    GL_TYPES.has(props.spec.type) ||
    ["graph", "radar", "parallel", "custom"].includes(props.spec.type) ||
    (props.spec.type === "pie" && (props.spec.items?.length ?? 0) > 5),
);
const errorMessage = ref("");
let chart: EChartsInstance | null = null;
let chartModuleKey = "";
let renderRevision = 0;
function cssVar(name: string, fallback: string): string {
  return readThemeToken(name, fallback);
}

function readTheme(): ChartTheme {
  return {
    palette: Array.from({ length: 8 }, (_, i) =>
      cssVar(`--peek-chart-${i + 1}`, FALLBACK_PALETTE[i] ?? FALLBACK_PALETTE[0]),
    ),
    axisText: cssVar("--peek-muted", "#5a5a5a"),
    labelText: cssVar("--peek-text", "#242424"),
    splitLine: cssVar("--peek-border", "rgba(0,0,0,0.16)"),
    cardBg: cssVar("--peek-bg", "#f8f8f8"),
    success: cssVar("--peek-success", "#18794e"),
    danger: cssVar("--peek-danger", "#c42b1c"),
  };
}

function parseHex(color: string): [number, number, number] | null {
  const match = /^#([0-9a-f]{6})$/i.exec(color.trim());
  if (!match) return null;
  const n = Number.parseInt(match[1], 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

/** Linear mix of two hex colors (`t` = 0 → a, 1 → b). Falls back to `a`
 *  when either side is not a hex color. */
function mixHex(a: string, b: string, t: number): string {
  const ca = parseHex(a);
  const cb = parseHex(b);
  if (!ca || !cb) return a;
  const mix = (x: number, y: number) => Math.round(x + (y - x) * t);
  return `rgb(${mix(ca[0], cb[0])},${mix(ca[1], cb[1])},${mix(ca[2], cb[2])})`;
}

function formatValue(value: unknown, unit?: string): string {
  return unit ? `${String(value)}${/^[%％°℃‰]/.test(unit) ? "" : " "}${unit}` : String(value);
}

function axisTextStyle(theme: ChartTheme) {
  return { color: theme.axisText, fontSize: 11 };
}

function legendConfig(theme: ChartTheme, position: "top" | "bottom") {
  return {
    [position]: 4,
    icon: "circle",
    itemWidth: 9,
    itemHeight: 9,
    textStyle: { color: theme.axisText, fontSize: 11 },
  };
}

function buildCartesian(spec: ChartSpec, theme: ChartTheme, type: "bar" | "line") {
  const series = spec.series ?? [];
  const hasLegend = series.length > 1 || Boolean(series[0]?.name);
  return {
    animationDuration: 300,
    color: theme.palette,
    tooltip: {
      trigger: "axis",
      valueFormatter: (value: unknown) => formatValue(value, spec.unit),
    },
    grid: { left: 8, right: 16, top: hasLegend ? 36 : 16, bottom: 6, containLabel: true },
    xAxis: {
      type: "category",
      data: spec.x ?? [],
      axisLine: { lineStyle: { color: theme.splitLine } },
      axisTick: { show: false },
      axisLabel: axisTextStyle(theme),
    },
    yAxis: {
      type: "value",
      splitLine: { lineStyle: { color: theme.splitLine, type: "dashed" } },
      axisLabel: axisTextStyle(theme),
    },
    legend: hasLegend ? legendConfig(theme, "top") : undefined,
    series: series.map((entry) => ({
      name: entry.name,
      type,
      data: entry.data as number[],
      smooth: type === "line",
      barMaxWidth: 48,
      itemStyle: type === "bar" ? { borderRadius: [5, 5, 0, 0] } : undefined,
    })),
  };
}

function buildScatter(spec: ChartSpec, theme: ChartTheme) {
  const series = spec.series ?? [];
  const hasLegend = series.length > 1 || Boolean(series[0]?.name);
  return {
    animationDuration: 300,
    color: theme.palette,
    tooltip: {
      trigger: "item",
      valueFormatter: (value: unknown) => formatValue(value, spec.unit),
    },
    grid: { left: 8, right: 16, top: hasLegend ? 36 : 16, bottom: 6, containLabel: true },
    xAxis: {
      type: "value",
      axisLine: { lineStyle: { color: theme.splitLine } },
      splitLine: { show: false },
      axisLabel: axisTextStyle(theme),
    },
    yAxis: {
      type: "value",
      splitLine: { lineStyle: { color: theme.splitLine, type: "dashed" } },
      axisLabel: axisTextStyle(theme),
    },
    legend: hasLegend ? legendConfig(theme, "top") : undefined,
    series: series.map((entry) => ({
      name: entry.name,
      type: "scatter",
      data: entry.data as number[][],
      symbolSize: 10,
      itemStyle: { opacity: 0.85 },
    })),
  };
}

function contrastText(color: string) {
  const rgb = parseHex(color);
  if (!rgb) return "#fff";
  const [r, g, b] = rgb.map((channel) => {
    const v = channel / 255;
    return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.18 ? "#101316" : "#fff";
}

function buildSlices(spec: ChartSpec, theme: ChartTheme, type: "pie" | "funnel") {
  const isPie = type === "pie";
  return {
    animationDuration: 300,
    color: theme.palette,
    tooltip: {
      trigger: "item",
      valueFormatter: (value: unknown) => formatValue(value, spec.unit),
    },
    legend: legendConfig(theme, "bottom"),
    series: [
      {
        type,
        radius: isPie ? ["38%", "65%"] : undefined,
        labelLayout: isPie ? { moveOverlap: "shiftY" } : undefined,
        center: isPie ? ["50%", "45%"] : undefined,
        left: isPie ? undefined : "12%",
        width: isPie ? undefined : "76%",
        top: isPie ? undefined : 16,
        bottom: isPie ? undefined : 34,
        minSize: isPie ? undefined : "16%",
        itemStyle: {
          borderRadius: isPie ? 4 : 0,
          borderWidth: isPie ? 2 : 1,
          borderColor: theme.cardBg,
        },
        label: {
          color: theme.labelText,
          fontSize: 11,
          position: isPie ? "outside" : "inside",
        },
        labelLine: { lineStyle: { color: theme.splitLine } },
        data: isPie
          ? spec.items
          : spec.items?.map((item, i) => {
              const color = theme.palette[i % theme.palette.length];
              return { ...item, itemStyle: { color }, label: { color: contrastText(color) } };
            }),
      },
    ],
  };
}

function buildGauge(spec: ChartSpec, theme: ChartTheme) {
  const min = spec.min ?? 0;
  const max = spec.max ?? 100;
  return {
    animationDuration: 300,
    color: theme.palette,
    tooltip: { trigger: "item", valueFormatter: (value: unknown) => formatValue(value, spec.unit) },
    series: [
      {
        type: "gauge",
        progress: { show: true, width: 10, roundCap: true },
        min,
        max,
        radius: "81%",
        center: ["50%", "58%"],
        axisLine: { lineStyle: { width: 10, color: [[1, theme.splitLine]] } },
        pointer: { itemStyle: { color: theme.palette[0] } },
        axisTick: { distance: -14, lineStyle: { color: theme.splitLine } },
        splitLine: { distance: -14, length: 8, lineStyle: { color: theme.axisText, width: 1 } },
        axisLabel: { color: theme.axisText, distance: -24, fontSize: 10 },
        title: { color: theme.axisText, fontSize: 11, offsetCenter: [0, "78%"] },
        detail: {
          formatter: (value: number) => formatValue(value, spec.unit),
          color: theme.labelText,
          fontSize: 20,
          offsetCenter: [0, "52%"],
        },
        data: (spec.items ?? []).map((item) => ({ name: item.name, value: item.value })),
      },
    ],
  };
}

function buildRadar(spec: ChartSpec, theme: ChartTheme) {
  const series = spec.series ?? [];
  return {
    animationDuration: 300,
    color: theme.palette,
    tooltip: {
      trigger: "item",
      valueFormatter: (value: unknown) => formatValue(value, spec.unit),
    },
    legend: series.length > 1 ? legendConfig(theme, "bottom") : undefined,
    radar: {
      indicator: spec.indicators ?? [],
      radius: series.length > 1 ? "68%" : "74%",
      center: ["50%", series.length > 1 ? "46%" : "50%"],
      splitArea: { show: false },
      axisName: { color: theme.axisText, fontSize: 11 },
      axisLine: { lineStyle: { color: theme.splitLine } },
      splitLine: { lineStyle: { color: theme.splitLine, type: "dashed" } },
    },
    series: series.map((entry) => ({
      name: entry.name,
      type: "radar",
      data: [{ value: entry.data as number[], name: entry.name }],
    })),
  };
}

function buildHeatmap(spec: ChartSpec, theme: ChartTheme) {
  const series = spec.series ?? [];
  const cells = series.flatMap((entry) => entry.data as number[][]);
  const min = Math.min(...cells.map((cell) => cell[2]));
  let max = Math.max(...cells.map((cell) => cell[2]));
  if (min === max) max = min + 1;
  return {
    animationDuration: 300,
    color: theme.palette,
    tooltip: {
      position: "top",
      trigger: "item",
      valueFormatter: (value: unknown) => formatValue(value, spec.unit),
    },
    grid: { left: 8, right: 44, top: 16, bottom: 6, containLabel: true },
    xAxis: {
      type: "category",
      data: spec.x ?? [],
      axisLine: { lineStyle: { color: theme.splitLine } },
      axisTick: { show: false },
      axisLabel: axisTextStyle(theme),
    },
    yAxis: {
      type: "category",
      inverse: true,
      data: spec.y ?? [],
      axisLine: { lineStyle: { color: theme.splitLine } },
      axisTick: { show: false },
      axisLabel: axisTextStyle(theme),
    },
    visualMap: {
      min,
      max,
      orient: "vertical",
      right: 4,
      top: "center",
      textStyle: { color: theme.axisText, fontSize: 10 },
      inRange: {
        color: [mixHex(theme.cardBg, theme.palette[0], 0.12), theme.palette[1], theme.palette[0]],
      },
    },
    series: series.map((entry) => ({
      name: entry.name,
      type: "heatmap",
      data: entry.data,
      itemStyle: { borderColor: theme.cardBg, borderWidth: 1 },
    })),
  };
}

function buildCandlestick(spec: ChartSpec, theme: ChartTheme) {
  const series = spec.series ?? [];
  const hasLegend = series.length > 1 || Boolean(series[0]?.name);
  return {
    animationDuration: 300,
    color: theme.palette,
    tooltip: { trigger: "axis", axisPointer: { type: "cross" } },
    grid: { left: 8, right: 16, top: hasLegend ? 36 : 16, bottom: 6, containLabel: true },
    xAxis: {
      type: "category",
      data: spec.x ?? [],
      axisLine: { lineStyle: { color: theme.splitLine } },
      axisTick: { show: false },
      axisLabel: axisTextStyle(theme),
    },
    yAxis: {
      type: "value",
      scale: true,
      splitLine: { lineStyle: { color: theme.splitLine, type: "dashed" } },
      axisLabel: axisTextStyle(theme),
    },
    legend: hasLegend ? legendConfig(theme, "top") : undefined,
    series: series.map((entry) => ({
      name: entry.name,
      type: "candlestick",
      data: entry.data,
      itemStyle: {
        color: theme.success,
        color0: theme.danger,
        borderColor: theme.success,
        borderColor0: theme.danger,
      },
    })),
  };
}

function buildTreemap(spec: ChartSpec, theme: ChartTheme) {
  return {
    animationDuration: 300,
    color: theme.palette,
    tooltip: {
      trigger: "item",
      valueFormatter: (value: unknown) => formatValue(value, spec.unit),
    },
    series: [
      {
        type: "treemap",
        roam: false,
        nodeClick: false,
        breadcrumb: { show: false },
        top: 8,
        left: 4,
        right: 4,
        bottom: 4,
        label: { color: theme.labelText, fontSize: 11 },
        itemStyle: { borderColor: theme.cardBg, borderWidth: 1, gapWidth: 1 },
        data: treemapSeriesData(spec).map((node, i) => {
          const color = theme.palette[i % theme.palette.length];
          return { ...node, itemStyle: { color }, label: { color: contrastText(color) } };
        }),
      },
    ],
  };
}

function buildFlow(spec: ChartSpec, theme: ChartTheme, type: "sankey" | "graph") {
  const nodes = spec.nodes ?? [];
  const links = spec.links ?? [];
  if (type === "graph") {
    return {
      animationDuration: 300,
      color: theme.palette,
      tooltip: { trigger: "item" },
      series: [
        {
          type: "graph",
          // Small teams need reproducible spacing even when every link has the same weight.
          layout: nodes.length <= 12 ? "circular" : "force",
          top: 22,
          bottom: 42,
          left: 42,
          right: 42,
          force: {
            initLayout: "circular",
            repulsion: 140,
            edgeLength: 76,
            gravity: 0.12,
            layoutAnimation: false,
          },
          roam: true,
          draggable: true,
          symbolSize: nodes.length <= 12 ? 20 : 12,
          label: {
            show: true,
            color: theme.labelText,
            fontSize: 12,
            position: "bottom",
            backgroundColor: theme.cardBg,
            padding: [2, 4],
            borderRadius: 4,
          },
          emphasis: { focus: "adjacency" },
          lineStyle: { color: theme.axisText, opacity: 0.55, width: 1.5, curveness: 0.08 },
          itemStyle: { borderColor: theme.cardBg, borderWidth: 2 },
          data: nodes.map((node, i) => ({
            ...node,
            itemStyle: { color: theme.palette[i % theme.palette.length] },
          })),
          links,
        },
      ],
    };
  }
  return {
    animationDuration: 300,
    color: theme.palette,
    tooltip: { trigger: "item" },
    series: [
      {
        type: "sankey",
        top: 8,
        bottom: 8,
        left: 8,
        right: 48,
        nodeAlign: "justify",
        label: { color: theme.labelText, fontSize: 10 },
        itemStyle: { borderColor: theme.cardBg, borderWidth: 1 },
        lineStyle: { color: "gradient", opacity: 0.4 },
        data: nodes,
        links,
      },
    ],
  };
}

function buildParallel(spec: ChartSpec, theme: ChartTheme) {
  const dimensions = spec.dimensions ?? [];
  const series = spec.series ?? [];
  return {
    animationDuration: 300,
    color: theme.palette,
    tooltip: { trigger: "item" },
    parallel: { left: 54, right: 54, top: 42, bottom: 20 },
    parallelAxis: dimensions.map((name, dim) => ({
      dim,
      name,
      nameGap: 20,
      splitNumber: 4,
      nameTextStyle: { color: theme.axisText, fontSize: 11 },
      axisLabel: axisTextStyle(theme),
      axisLine: { lineStyle: { color: theme.splitLine } },
    })),
    series: series.map((entry, i) => ({
      name: entry.name,
      type: "parallel",
      data: entry.data,
      lineStyle: {
        color: theme.palette[i % theme.palette.length],
        width: 1.5,
        opacity: 0.7,
      },
    })),
  };
}

function buildGrid3D(width: number, height: number) {
  // Orthographic size is the vertical span. Leave space for ticks on narrow cards.
  const aspect = width / Math.max(1, height);
  return {
    boxWidth: Math.min(194, Math.max(100, aspect * 96)),
    boxDepth: 96,
    boxHeight: 76,
    viewControl: {
      projection: "orthographic",
      orthographicSize: Math.max(168, 166 / Math.max(0.5, aspect)),
      alpha: 22,
      beta: 26,
      autoRotate: false,
    },
  };
}

function build3DAxes(theme: ChartTheme, margin = 14) {
  return {
    name: "",
    splitNumber: 3,
    axisLine: { lineStyle: { color: theme.axisText } },
    axisLabel: { color: theme.axisText, fontSize: 12, margin },
    splitLine: { lineStyle: { color: theme.splitLine, opacity: 0.4 } },
  };
}

function buildBar3D(spec: ChartSpec, theme: ChartTheme, width: number, height: number) {
  const series = spec.series ?? [];
  return {
    animationDuration: 300,
    color: theme.palette,
    tooltip: {},
    grid3D: buildGrid3D(width, height),
    xAxis3D: { type: "category", data: spec.x ?? [], ...build3DAxes(theme) },
    yAxis3D: { type: "category", data: spec.y ?? [], ...build3DAxes(theme) },
    zAxis3D: { type: "value", ...build3DAxes(theme, 36) },
    series: series.map((entry, i) => ({
      name: entry.name,
      type: "bar3D",
      data: entry.data,
      shading: "lambert",
      bevelSize: 0.08,
      itemStyle: { color: theme.palette[i % theme.palette.length], opacity: 1 },
    })),
  };
}

function buildPoint3D(
  spec: ChartSpec,
  theme: ChartTheme,
  type: "scatter3D" | "surface" | "line3D",
  width: number,
  height: number,
) {
  const series = spec.series ?? [];
  const axes = {
    xAxis3D: { type: "value", ...build3DAxes(theme) },
    yAxis3D: { type: "value", ...build3DAxes(theme), splitNumber: 2 },
    zAxis3D: { type: "value", ...build3DAxes(theme, 36) },
  };
  return {
    animationDuration: 300,
    color: theme.palette,
    tooltip: {},
    grid3D: buildGrid3D(width, height),
    ...axes,
    series: series.map((entry, i) => {
      const color = theme.palette[i % theme.palette.length];
      if (type === "surface") {
        return {
          name: entry.name,
          type,
          data: entry.data,
          shading: "lambert",
          wireframe: { show: false },
          itemStyle: { color, opacity: 0.85 },
        };
      }
      if (type === "line3D") {
        return { name: entry.name, type, data: entry.data, lineStyle: { width: 2, color } };
      }
      return {
        name: entry.name,
        type,
        data: entry.data,
        symbolSize: 8,
        itemStyle: { color, opacity: 0.85 },
      };
    }),
  };
}

function buildCustom(spec: ChartSpec, theme: ChartTheme) {
  const option = spec.option ?? {};
  const rawTooltip =
    typeof option.tooltip === "object" && option.tooltip !== null && !Array.isArray(option.tooltip)
      ? option.tooltip
      : {};
  return {
    ...option,
    series: Array.isArray(option.series)
      ? option.series.map((series) =>
          series.type === "sunburst"
            ? {
                radius: ["12%", "94%"],
                ...series,
                label: {
                  color: theme.labelText,
                  backgroundColor: theme.cardBg,
                  borderRadius: 3,
                  padding: [2, 3],
                  fontSize: 12,
                  ...series.label,
                },
                itemStyle: { borderColor: theme.cardBg, borderWidth: 2, ...series.itemStyle },
              }
            : series,
        )
      : option.series,
    color: Array.isArray(option.color) && option.color.length > 0 ? option.color : theme.palette,
    backgroundColor: "transparent",
    animationDuration: 300,
    // Force canvas-rendered tooltips: model-supplied formatter strings must
    // never become HTML in the DOM (everything else stays canvas-drawn).
    tooltip: { renderMode: "richText", ...rawTooltip },
  };
}

function buildOption(
  spec: ChartSpec,
  theme: ChartTheme,
  width: number,
  height: number,
): EChartsCoreOption {
  switch (spec.type) {
    case "bar":
    case "line":
      return buildCartesian(spec, theme, spec.type);
    case "scatter":
      return buildScatter(spec, theme);
    case "pie":
    case "funnel":
      return buildSlices(spec, theme, spec.type);
    case "gauge":
      return buildGauge(spec, theme);
    case "radar":
      return buildRadar(spec, theme);
    case "heatmap":
      return buildHeatmap(spec, theme);
    case "candlestick":
      return buildCandlestick(spec, theme);
    case "treemap":
      return buildTreemap(spec, theme);
    case "sankey":
    case "graph":
      return buildFlow(spec, theme, spec.type);
    case "parallel":
      return buildParallel(spec, theme);
    case "bar3d":
      return buildBar3D(spec, theme, width, height);
    case "scatter3d":
      return buildPoint3D(spec, theme, "scatter3D", width, height);
    case "surface":
      return buildPoint3D(spec, theme, "surface", width, height);
    case "line3d":
      return buildPoint3D(spec, theme, "line3D", width, height);
    case "custom":
      return buildCustom(spec, theme);
  }
}

async function renderChart() {
  const revision = ++renderRevision;
  chartReady.value = false;
  errorMessage.value = "";
  if (!chartEl.value) return;
  try {
    const spec = props.spec;
    const optionSeries = spec.option?.series;
    const customSeriesTypes =
      spec.type === "custom" && Array.isArray(optionSeries)
        ? optionSeries
            .map((series) =>
              series && typeof series === "object" && "type" in series
                ? String((series as { type?: unknown }).type ?? "")
                : "",
            )
            .filter(Boolean)
        : [];
    await ensureChartModules(spec.type, customSeriesTypes);

    if (revision !== renderRevision || !chartEl.value) return;

    // ECharts captures layout stages at init. An instance created before the
    // treemap module loads has no treemap layout, even after registration.
    const moduleKey = [spec.type, ...customSeriesTypes].join(":");
    if (!chart || moduleKey !== chartModuleKey) {
      chart?.dispose();
      chart = echarts.init(chartEl.value);
      chartModuleKey = moduleKey;
    }
    // The spec prop is a Vue reactive proxy. Deep-clone it to plain data so
    // echarts' merge/clone machinery never sees proxied objects (a known
    // source of subtle echarts-in-Vue breakage).
    const plainSpec = JSON.parse(JSON.stringify(spec)) as ChartSpec;
    chart.setOption(buildOption(plainSpec, readTheme(), chart.getWidth(), chart.getHeight()), {
      notMerge: true,
    });
    chartReady.value = true;
    errorMessage.value = "";
  } catch (error) {
    if (revision !== renderRevision) return;
    // renderChart is async and called fire-and-forget, so an unhandled throw
    // would surface as an unhandledrejection; show the failure instead.
    console.warn("chart render failed:", error);
    errorMessage.value = error instanceof Error ? error.message : String(error);
  }
}

async function downloadImage() {
  if (!chart) return;
  const ok = await exportChartPng(chart, props.spec.title || props.spec.type, {
    // 3D charts must stay at the device pixel ratio: zrender's
    // getRenderedCanvas only composites GL layers when
    // pixelRatio <= devicePixelRatio (higher values re-brush 2D only).
    pixelRatio: GL_TYPES.has(props.spec.type) ? undefined : 2,
    backgroundColor: readTheme().cardBg,
  });
  if (!ok) errorMessage.value = "Failed to export image. Please try again.";
}

defineExpose({ downloadImage });
let observer: ResizeObserver | undefined;
onMounted(() => {
  void renderChart();
  if (!chartEl.value || typeof ResizeObserver === "undefined") return;
  observer = new ResizeObserver(([entry]) => {
    if (!chart || !entry || !entry.contentRect.width) return;
    const { width, height } = entry.contentRect;
    if (Math.abs(chart.getWidth() - width) < 1 && Math.abs(chart.getHeight() - height) < 1) return;
    chart.resize();
    if (GL_TYPES.has(props.spec.type)) chart.setOption({ grid3D: buildGrid3D(width, height) });
  });
  observer.observe(chartEl.value);
});

watch(
  () => props.spec,
  () => void renderChart(),
);
watch(isDark, () => void renderChart());

onUnmounted(() => {
  observer?.disconnect();
  renderRevision++;

  chart?.dispose();
  chart = null;
});
</script>

<style scoped>
.chart-canvas {
  box-sizing: border-box;
  width: 100%;
  height: 260px;
  padding: 0;
}

.chart-canvas.tall {
  height: clamp(300px, 48cqw, 380px);
}
.chart-error {
  box-sizing: border-box;
  min-height: 60px;
  padding: 10px 12px;
  color: var(--peek-danger, #c42b1c);
  font-size: 12px;
  line-height: 1.5;
  overflow-wrap: anywhere;
  white-space: pre-wrap;
}
</style>
