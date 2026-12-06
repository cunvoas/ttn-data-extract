<script setup lang="ts">
import { computed } from 'vue';
import { use } from 'echarts/core';
import { CanvasRenderer } from 'echarts/renderers';
import { LineChart } from 'echarts/charts';
import {
  DataZoomComponent,
  GridComponent,
  LegendComponent,
  MarkLineComponent,
  ToolboxComponent,
  TooltipComponent,
} from 'echarts/components';
import type { ComposeOption } from 'echarts/core';
import type { LineSeriesOption } from 'echarts/charts';
import type {
  DataZoomComponentOption,
  GridComponentOption,
  LegendComponentOption,
  MarkLineComponentOption,
  ToolboxComponentOption,
  TooltipComponentOption,
} from 'echarts/components';
import VChart from 'vue-echarts';
import type { DataPoint, PollutantConfig, PollutantKey, ZoomRange } from '../types';

// Enregistre uniquement les modules ECharts nécessaires (tree-shaking + rendu Canvas performant).
use([
  CanvasRenderer,
  LineChart,
  GridComponent,
  TooltipComponent,
  LegendComponent,
  DataZoomComponent,
  MarkLineComponent,
  ToolboxComponent,
]);

type EChartsOption = ComposeOption<
  | LineSeriesOption
  | GridComponentOption
  | TooltipComponentOption
  | LegendComponentOption
  | DataZoomComponentOption
  | MarkLineComponentOption
  | ToolboxComponentOption
>;

const props = defineProps<{
  points: DataPoint[];
  pollutantKey: PollutantKey;
  pollutant: PollutantConfig;
  stationName: string;
}>();

const emit = defineEmits<{
  zoomChange: [range: ZoomRange];
}>();

const dateFormatter = new Intl.DateTimeFormat('fr-FR', {
  dateStyle: 'short',
  timeStyle: 'short',
});

const chartOption = computed<EChartsOption>(() => {
  const seriesData: [string, number | null][] = props.points.map((p) => [
    p.t,
    p[props.pollutantKey],
  ]);

  // Lignes horizontales de seuils OMS générées dynamiquement depuis config.json.
  const markLineData = props.pollutant.thresholds.map((threshold) => ({
    name: threshold.label,
    yAxis: threshold.value,
    lineStyle: {
      color: threshold.color,
      type: threshold.lineStyle,
      width: 1.5,
    },
    label: {
      formatter: `${threshold.label} (${threshold.value} ${props.pollutant.unit})`,
      position: 'insideEndTop' as const,
      color: threshold.color,
      fontSize: 11,
      fontWeight: 600,
    },
  }));

  return {
    animationDuration: 300,
    grid: {
      top: 56,
      right: 28,
      bottom: 76,
      left: 56,
    },
    legend: {
      top: 10,
      right: 52,
      textStyle: { color: '#334155', fontSize: 12 },
    },
    toolbox: {
      top: 6,
      right: 10,
      feature: {
        saveAsImage: {
          title: 'Exporter PNG',
          name: `${props.stationName.toLowerCase().replace(/\s+/g, '-')}-${props.pollutantKey}`,
          pixelRatio: 2,
        },
      },
    },
    tooltip: {
      trigger: 'axis',
      backgroundColor: 'rgba(15, 23, 42, 0.92)',
      borderWidth: 0,
      textStyle: { color: '#f8fafc', fontSize: 12 },
      formatter: (params: unknown) => {
        const list = Array.isArray(params) ? params : [params];
        const first = list[0] as { value?: [string, number | null] } | undefined;
        if (!first?.value) return '';
        const [iso, val] = first.value;
        const when = dateFormatter.format(new Date(iso));
        const valText =
          val === null || val === undefined ? 'N/A' : `${val.toFixed(1)} ${props.pollutant.unit}`;
        return `<div style="font-weight:600;margin-bottom:4px">${when}</div>
                <div>${props.pollutant.label} : <strong>${valText}</strong></div>`;
      },
    },
    xAxis: {
      type: 'time',
      axisLine: { lineStyle: { color: '#cbd5e1' } },
      axisLabel: { color: '#475569', fontSize: 11 },
      splitLine: {
        show: true,
        lineStyle: { color: '#e2e8f0', type: 'dashed' },
      },
    },
    yAxis: {
      type: 'value',
      name: props.pollutant.unit,
      nameTextStyle: { color: '#475569', fontSize: 11 },
      axisLabel: { color: '#475569', fontSize: 11 },
      splitLine: {
        lineStyle: { color: '#e2e8f0', type: 'dashed' },
      },
    },
    dataZoom: [
      { type: 'inside', filterMode: 'filter' },
      {
        type: 'slider',
        height: 24,
        bottom: 16,
        borderColor: '#cbd5e1',
        fillerColor: 'rgba(30, 58, 138, 0.14)',
        handleStyle: { color: '#1e3a8a' },
      },
    ],
    series: [
      {
        name: `${props.pollutant.label} (${props.pollutant.unit})`,
        type: 'line',
        showSymbol: false,
        sampling: 'lttb',
        smooth: false,
        lineStyle: { color: props.pollutant.color, width: 2 },
        itemStyle: { color: props.pollutant.color },
        areaStyle: {
          color: 'rgba(30, 58, 138, 0.06)',
        },
        data: seriesData,
        markLine: {
          silent: true,
          symbol: ['none', 'none'],
          data: markLineData,
        },
      },
    ],
  };
});

// Propage la fenêtre visible (en %) au parent pour mettre à jour ThresholdSummary.
function handleDataZoom(event: Record<string, unknown>) {
  const batch = Array.isArray(event.batch) ? event.batch : undefined;
  const payload = (batch?.[0] as Record<string, unknown> | undefined) ?? event;
  const startPercent = typeof payload.start === 'number' ? payload.start : 0;
  const endPercent = typeof payload.end === 'number' ? payload.end : 100;
  emit('zoomChange', { startPercent, endPercent });
}
</script>

<template>
  <div class="rounded-xl border border-slate-200 bg-white p-4 shadow-sm">
    <VChart
      class="h-[420px] w-full"
      :option="chartOption"
      :init-options="{ renderer: 'canvas' }"
      autoresize
      @datazoom="handleDataZoom"
    />
  </div>
</template>
