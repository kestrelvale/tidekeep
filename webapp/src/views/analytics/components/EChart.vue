<template>
  <div ref="el" class="echart-wrap"></div>
</template>

<script setup>
import { ref, watch, onMounted, onBeforeUnmount, nextTick } from 'vue';
import * as echarts from 'echarts';

const props = defineProps({
  option: { type: Object, default: () => ({}) },
});
const el = ref(null);
let chart = null;

/** 从主题变量取色，换肤时图表自动跟着走 */
function pick(name, fallback) {
  const v = getComputedStyle(document.documentElement).getPropertyValue(name).trim();
  return v || fallback;
}

/** 按比例混色，用来生成单色阶 */
function mix(hex, withHex, t) {
  const parse = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
  const [r1, g1, b1] = parse(hex);
  const [r2, g2, b2] = parse(withHex);
  const ch = (a, b) => Math.round(a + (b - a) * t).toString(16).padStart(2, '0');
  return `#${ch(r1, r2)}${ch(g1, g2)}${ch(b1, b2)}`;
}

/** 坐标轴统一用主题的中性色，保证深浅皮肤都可读 */
function themed(option) {
  const ink = pick('--ink-2', '#4b5f6c');
  const line = pick('--line', '#e2eaef');

  const axis = (a = {}) => ({
    ...a,
    axisLine: { lineStyle: { color: line }, ...(a.axisLine || {}) },
    axisTick: { lineStyle: { color: line }, ...(a.axisTick || {}) },
    axisLabel: { ...(a.axisLabel || {}), color: ink },
    splitLine: { lineStyle: { color: line, type: 'dashed' }, ...(a.splitLine || {}) },
  });
  const fix = (v) => (Array.isArray(v) ? v.map((x) => axis(x)) : v ? axis(v) : v);

  const next = {
    textStyle: { color: ink },
    ...option,
    xAxis: fix(option.xAxis),
    yAxis: fix(option.yAxis),
  };
  if (option.legend) {
    next.legend = { ...option.legend, textStyle: { color: ink, ...(option.legend.textStyle || {}) } };
  }
  return next;
}

/** 页面没给配色时补一套克制默认；漏斗强制单色阶，杜绝彩虹 */
function withPalette(option) {
  const brand = pick('--brand', '#0e6e7e');
  const accent = pick('--accent', '#ff7a59');
  const ink3 = pick('--ink-3', '#8aa0ad');

  const next = { ...option };
  if (!next.color) next.color = [brand, accent, ink3];

  if (Array.isArray(next.series)) {
    next.series = next.series.map((s) => {
      if (!s || s.type !== 'funnel' || !Array.isArray(s.data)) return s;
      const steps = s.data.map((_, i) =>
        mix(brand, '#ffffff', (i / Math.max(1, s.data.length - 1)) * 0.6)
      );
      return {
        ...s,
        itemStyle: { ...(s.itemStyle || {}), borderWidth: 0 },
        label: { ...(s.label || {}), color: '#fff', fontWeight: 600 },
        data: s.data.map((d, i) => ({ ...d, itemStyle: { ...(d.itemStyle || {}), color: steps[i] } })),
      };
    });
  }
  return next;
}

function render() {
  if (el.value && props.option && Object.keys(props.option).length) {
    if (!chart) chart = echarts.init(el.value);
    chart.setOption(withPalette(themed(props.option)), true);
  }
}
function onResize() {
  chart && chart.resize();
}
function onThemeChange() {
  nextTick(() => render());
}

watch(() => props.option, render, { deep: true });
onMounted(async () => {
  await nextTick();
  render();
  window.addEventListener('resize', onResize);
  window.addEventListener('themechange', onThemeChange);
});
onBeforeUnmount(() => {
  window.removeEventListener('resize', onResize);
  window.removeEventListener('themechange', onThemeChange);
  if (chart) {
    chart.dispose();
    chart = null;
  }
});
</script>

<style scoped>
.echart-wrap {
  width: 100%;
  height: 100%;
}
</style>
