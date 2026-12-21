// @vitest-environment jsdom
import { mount } from "@vue/test-utils";
import { expect, it, vi } from "vitest";
import { parseChartSpec } from "@/services/chat/chartSpec";
import ChartCard from "./ChartCard.vue";
import { echarts } from "./chartEcharts";
import { chartMetric } from "./chartMetric";

it("renders the six-month card as SVG and exposes its source on demand", async () => {
  const spec = parseChartSpec(
    JSON.stringify({
      type: "bar",
      summary: "sum",
      unit: "万元",
      x: ["1月", "2月", "3月", "4月", "5月", "6月"],
      series: [{ name: "营收", data: [18, 28, 24, 45, 54, 72] }],
    }),
  )!;
  const wrapper = mount(ChartCard, { props: { spec } });
  try {
    expect(wrapper.findAll(".plot svg path")).toHaveLength(6);
    expect(wrapper.get(".value").text()).toContain("241");
    expect(wrapper.get(".comparison").text()).toContain("+300%");
    expect(wrapper.find("pre").exists()).toBe(false);
    await wrapper.get(".source-toggle").trigger("click");
    expect(JSON.parse(wrapper.get("pre").text())).toEqual(spec);
    await wrapper.get(".source-toggle").trigger("click");
    expect(wrapper.find("pre").exists()).toBe(false);
  } finally {
    wrapper.unmount();
  }
});

it("avoids guessing totals and suppresses invalid comparisons", () => {
  const spec = { type: "bar" as const, unit: "%", x: ["1月", "2月"], series: [{ data: [0, 72] }] };
  expect(chartMetric(spec, true)).toMatchObject({ value: "72", change: null });
  expect(chartMetric({ ...spec, x: ["A", "B"], series: [{ data: [72, 20] }] }, true)).toMatchObject(
    { value: "72", change: null },
  );
  expect(chartMetric({ ...spec, series: [{ data: [1, 2] }, { data: [2, 3] }] }, true)).toBeNull();
});

// Use the app's real lazy module registration and layout pipeline. Only swap
// the canvas painter for SVG because jsdom doesn't implement canvas drawing.
vi.mock("./chartEcharts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./chartEcharts")>();
  const { SVGRenderer } = await import("echarts/renderers");
  actual.echarts.use(SVGRenderer);
  actual.echarts.setPlatformAPI({
    measureText: (text) => ({ width: text.length * 8 }) as TextMetrics,
  });
  return {
    ...actual,
    echarts: {
      ...actual.echarts,
      init: (el: HTMLElement) =>
        actual.echarts.init(el, undefined, {
          renderer: "svg",
          width: 1040,
          height: 260,
        }),
    },
  };
});

it("lays out a treemap on the first ChartCard mount before any extra series are loaded", async () => {
  const values = [34.52, 18.37, 9.52, 8.21, 7.66, 4.18, 0.76];
  const names = [
    "旧版 JetBrains 缓存",
    "Temp 过期文件",
    "回收站",
    "uv 缓存",
    "Android Studio 旧缓存",
    "pnpm 缓存",
    "Yarn 缓存",
  ];
  const spec = parseChartSpec(
    JSON.stringify({
      type: "treemap",
      title: "本次维护清理量（GB，逻辑大小）",
      data: {
        name: "合计约 83.2 GB",
        children: values.map((value, i) => ({ name: names[i], value })),
      },
    }),
  )!;
  const card = mount(ChartCard, { props: { spec }, attachTo: document.body });
  try {
    await vi.waitFor(() => {
      expect(card.find("[role=alert]").exists()).toBe(false);
      const svg = card.get(".chart-canvas svg");
      expect(svg.text()).toContain("JetBrains");
      expect(svg.text()).toContain("回收站");
    });
  } finally {
    card.unmount();
  }
});
it("shows gauge units and keeps heatmap rows in input order", async () => {
  const card = mount(ChartCard, {
    props: { spec: { type: "gauge", unit: "%", items: [{ name: "Progress", value: 72 }] } },
  });
  try {
    await vi.waitFor(() => expect(card.get(".chart-canvas svg").text()).toContain("72%"));
    await card.setProps({
      spec: {
        type: "heatmap",
        x: ["Day"],
        y: ["AM", "PM"],
        series: [
          {
            data: [
              [0, 0, 10],
              [0, 1, 20],
            ],
          },
        ],
      },
    });
    await vi.waitFor(() => {
      const instance = echarts.getInstanceByDom(card.get(".chart-canvas").element as HTMLElement)!;
      expect(instance.convertToPixel({ yAxisIndex: 0 }, 0)).toBeLessThan(
        instance.convertToPixel({ yAxisIndex: 0 }, 1) as number,
      );
    });
  } finally {
    card.unmount();
  }
});

it("spreads a five-person graph across the available height", async () => {
  const nodes = ["Alice", "Ben", "Cindy", "David", "Erin"].map((name) => ({ name }));
  const links = nodes.slice(1).map((node) => ({ source: "Alice", target: node.name }));
  const card = mount(ChartCard, { props: { spec: { type: "graph", nodes, links } } });
  try {
    await vi.waitFor(() => {
      const instance = echarts.getInstanceByDom(card.get(".chart-canvas").element as HTMLElement)!;
      const data = instance.getModel().getSeriesByIndex(0)!.getData();
      const ys = nodes.map((_, i) => data.getItemLayout(i)[1]);
      expect(Math.max(...ys) - Math.min(...ys)).toBeGreaterThan(140);
    });
  } finally {
    card.unmount();
  }
});

it("uses the latest chart type and ignores pending renders after unmount", async () => {
  const bar = parseChartSpec('{"type":"bar","x":["Before"],"series":[{"data":[10]}]}')!;
  const tree = parseChartSpec('{"type":"treemap","data":[{"name":"After","value":10}]}')!;
  const card = mount(ChartCard, { props: { spec: bar }, attachTo: document.body });
  try {
    await vi.waitFor(() => expect(card.get(".chart-canvas svg").text()).toContain("Before"));
    await card.setProps({ spec: tree });
    await vi.waitFor(() => expect(card.get(".chart-canvas svg").text()).toContain("After"));
    expect(card.find("[role=alert]").exists()).toBe(false);
    await card.setProps({ spec: bar });
  } finally {
    card.unmount();
  }
  await Promise.resolve();
  expect(document.querySelector(".chart-canvas")).toBeNull();
});
