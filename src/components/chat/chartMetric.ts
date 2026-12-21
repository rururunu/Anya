import type { ChartSpec } from "@/services/chat/chartSpec";

function singleSeries(spec: ChartSpec) {
  const data = spec.series?.[0]?.data;
  if (
    spec.series?.length !== 1 ||
    !data?.length ||
    data.length !== spec.x?.length ||
    !data.every(Number.isFinite)
  )
    return null;
  return data as number[];
}

export function canDrawBars(spec: ChartSpec) {
  return (
    spec.type === "bar" &&
    Boolean(singleSeries(spec)) &&
    spec.x!.length <= 12 &&
    spec.x!.every((label) => label.length <= 10)
  );
}

export function chartMetric(spec: ChartSpec, zh: boolean) {
  if (spec.type !== "bar" && spec.type !== "line") return null;
  const data = singleSeries(spec);
  if (!data || data.length < 2) return null;
  const labels = spec.x!;
  const timed = labels.every((label) =>
    /^(?:\d{4}(?:[-/.]\d{1,2}){0,2}|\d+(?:年|月|日|时|季度|周)|Q[1-4]|Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)$/i.test(
      label,
    ),
  );
  const mode = spec.summary ?? (timed ? "last" : "max");
  const first = data[0],
    last = data[data.length - 1];
  const value =
    mode === "sum" ? data.reduce((a, b) => a + b, 0) : mode === "max" ? Math.max(...data) : last;
  if (!Number.isFinite(value)) return null;
  const name = spec.series?.[0]?.name;
  const caption =
    mode === "sum"
      ? zh
        ? "合计"
        : "Total"
      : mode === "max"
        ? zh
          ? "最高值"
          : "Peak"
        : labels[labels.length - 1];
  const label = name ? name + " · " + caption : caption;
  const delta = (last - first) / first;
  const change =
    timed && first > 0 && last >= 0 && Math.abs(delta) >= 0.0005 && Number.isFinite(delta)
      ? {
          base: labels[0],
          end: labels[labels.length - 1],
          down: delta < 0,
          text: delta.toLocaleString(zh ? "zh-CN" : "en-US", {
            style: "percent",
            maximumFractionDigits: 1,
            signDisplay: "always",
          }),
        }
      : null;
  return {
    label,
    value: value.toLocaleString(zh ? "zh-CN" : "en-US", { maximumSignificantDigits: 12 }),
    change,
  };
}
