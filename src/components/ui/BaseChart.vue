<!-- src/components/ui/BaseChart.vue -->
<template>
  <div class="absolute inset-0">
    <div ref="chartRef" class="w-full h-full"></div>
  </div>
</template>

<script setup lang="ts">
import { ref, onMounted, onBeforeUnmount, watch, markRaw } from 'vue';
import * as echarts from 'echarts/core';
import {
  LineChart,
  BarChart,
  RadarChart,
  PieChart,
  ScatterChart,
} from 'echarts/charts';
import {
  TooltipComponent,
  LegendComponent,
  GridComponent,
  RadarComponent,
  MarkLineComponent,
  AxisPointerComponent,
} from 'echarts/components';
import { CanvasRenderer } from 'echarts/renderers';
import {
  applyLigneClaireChartTheme,
  getLigneClaireTokens,
} from '../../assets/ligne-claire';

echarts.use([
  LineChart,
  BarChart,
  RadarChart,
  PieChart,
  ScatterChart,
  TooltipComponent,
  LegendComponent,
  GridComponent,
  RadarComponent,
  MarkLineComponent,
  AxisPointerComponent,
  CanvasRenderer,
]);

const props = defineProps<{
  option: any;
  loading?: boolean;
}>();

const chartRef = ref<HTMLElement | null>(null);
let chartInstance: echarts.ECharts | null = null;
let themeObserver: MutationObserver | null = null;
let resizeObserver: ResizeObserver | null = null;

const isDark = ref(false);

const buildThemedOption = (rawOption: any) =>
  applyLigneClaireChartTheme(rawOption, isDark.value);

const initChart = () => {
  if (!chartRef.value) return;
  chartInstance = markRaw(echarts.init(chartRef.value, undefined, { renderer: 'canvas' }));
  if (props.option) {
    chartInstance.setOption(buildThemedOption(props.option), true);
  }
};

const handleResize = () => {
  chartInstance?.resize();
};

watch(
  () => props.option,
  (newOption) => {
    if (newOption && chartInstance) {
      chartInstance.setOption(buildThemedOption(newOption), true);
    }
  },
  { deep: true }
);

watch(isDark, () => {
  if (chartInstance && props.option) {
    chartInstance.setOption(buildThemedOption(props.option), true);
  }
});

watch(
  () => props.loading,
  (isLoading) => {
    if (!chartInstance) return;
    if (isLoading) {
      const tokens = getLigneClaireTokens(isDark.value);
      chartInstance.showLoading('default', {
        text: '加载中...',
        color: tokens.cobalt,
        textColor: tokens.textSecondary,
        maskColor: isDark.value ? 'rgba(20, 24, 32, 0.82)' : 'rgba(243, 237, 224, 0.82)',
        lineWidth: 2,
      });
    } else {
      chartInstance.hideLoading();
    }
  }
);

onMounted(() => {
  isDark.value = document.documentElement.classList.contains('dark');

  themeObserver = new MutationObserver(() => {
    isDark.value = document.documentElement.classList.contains('dark');
  });
  themeObserver.observe(document.documentElement, {
    attributes: true,
    attributeFilter: ['class'],
  });

  initChart();
  window.addEventListener('resize', handleResize);

  resizeObserver = new ResizeObserver(() => handleResize());
  if (chartRef.value) {
    resizeObserver.observe(chartRef.value);
  }
});

onBeforeUnmount(() => {
  themeObserver?.disconnect();
  resizeObserver?.disconnect();
  window.removeEventListener('resize', handleResize);
  chartInstance?.dispose();
  chartInstance = null;
});
</script>
