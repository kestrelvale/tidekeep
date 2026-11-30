<template>
  <div>
    <PageHeader title="线索看板">
      <template #toolbar>
        <el-date-picker v-model="range" type="daterange" value-format="YYYY-MM-DD" :clearable="false" @change="load" style="width: var(--ctl-date)" />
        <el-select v-model="platform" multiple collapse-tags placeholder="平台" clearable style="width: var(--ctl-sm)" @change="load">
          <el-option v-for="p in PLATFORM_OPTIONS" :key="p" :label="plat(p)" :value="p" />
        </el-select>
        <el-button type="primary" @click="load">查询</el-button>
        <div style="flex:1"></div>
      </template>
    </PageHeader>

    <!-- AI 解读（顶部，核心） -->
    <div class="page-card ai-card" style="margin-bottom: 14px">
      <div class="ai-head">
        <el-icon style="margin-right:6px"><i class="el-icon"><svg viewBox="0 0 1024 1024" width="16" height="16"><path fill="currentColor" d="M446 274a30 30 0 1 0 0 60 30 30 0 0 0 0-60M270 274a30 30 0 1 0 0 60 30 30 0 0 0 0-60m176 308a32 32 0 0 0-90 0l-42 50 42 50a32 32 0 0 0 90 0l23-27h194l23 27a32 32 0 0 0 90 0l42-50-42-50a32 32 0 0 0-90 0l-23 27H469zM678 194a52 52 0 1 0 0 104 52 52 0 0 0 0-104"/></svg></i></el-icon>
        <span class="ai-title">AI 解读</span>
        <span class="ai-range">{{ rangeLabel }}</span>
      </div>
      <p class="ai-text">{{ board.ai?.conclusion || '加载中...' }}</p>
      <ul v-if="board.ai?.bullet && board.ai.bullet.length" class="ai-bullets">
        <li v-for="(b, i) in board.ai.bullet" :key="i">{{ b }}</li>
      </ul>
    </div>

    <!-- 精简指标卡（无花费则不显示单客成本/ROI） -->
    <div class="metric-cards">
      <div class="metric-card"><div class="label">留资总数</div><div class="value">{{ fmt(stat.lead) }}</div><div class="sub">转化 {{ fmt(convCount) }} · 转化率 {{ pctN(convRate) }}</div></div>
      <div class="metric-card"><div class="label">总花费</div><div class="value">{{ fmtMoney(stat.spend) }}</div><div class="sub">{{ stat.spend > 0 ? '单客成本 ¥' + board.cpl + ' · ROI ' + board.roi : '暂无投放记录' }}</div></div>
    </div>

    <!-- 趋势图（唯一主图） -->
    <div class="page-card" style="margin-top: 14px">
      <div class="page-title">线索 &amp; 成本趋势</div>
      <div ref="trendEl" class="chart-box" style="height: 320px"></div>
    </div>

    <!-- 维度分布：Tab 切换（平台/来源/主播/销售，一次只看一个） -->
    <div class="page-card" style="margin-top: 14px">
      <div class="toolbar">
        <div class="page-title">维度分布</div>
        <el-radio-group v-model="dim" size="small" @change="renderMisc">
          <el-radio-button label="platform">平台</el-radio-button>
          <el-radio-button label="source">来源</el-radio-button>
          <el-radio-button label="anchor">主播</el-radio-button>
          <el-radio-button label="sales">归属销售</el-radio-button>
        </el-radio-group>
      </div>
      <!-- 主播/销售：横向排名条；平台/来源：同一块横向条形 -->
      <div class="rank-list">
        <div v-for="r in dimRows" :key="r.name" class="rank-row">
          <div class="rank-name">{{ r.name }}</div>
          <div class="rank-bar"><div class="rank-fill" :style="{ width: pctOf(r.lead_count, maxRank) + '%' }"></div></div>
          <div class="rank-val">{{ r.lead_count }} 条</div>
        </div>
        <el-empty v-if="!dimRows.length" description="暂无数据" :image-size="50" />
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, onMounted, computed } from 'vue';
import * as echarts from 'echarts';
import PageHeader from '../../components/PageHeader.vue';
import { leadsBoard } from '../../api';
import { plat, PLATFORM_OPTIONS, leadSource as leadSourceLabel } from '../../utils/plat';

const range = ref([dateOffset(-13), dateOffset(0)]);
const platform = ref([]);
const dim = ref('platform');
const board = ref({ trend: { daily: [], totals: { lead: 0, spend: 0 } }, platform: [], funnel: {}, anchor_top: [], sales_top: [], source: [], cpl: 0, roi: 0, ai: {} });

const trendEl = ref(null);
let trendChart = null;
const C = { brand: '#0e6e7e', brandLight: '#b39ddb', gold: '#ff7a59', green: '#67c23a' };

const stat = computed(() => board.value.trend.totals || { lead: 0, spend: 0 });
const convCount = computed(() => board.value.funnel.converted || 0);
const convRate = computed(() => (stat.value.lead ? (convCount.value / stat.value.lead) : 0));
const rangeLabel = computed(() => (range.value && range.value[0] ? `${range.value[0]} 至 ${range.value[1]}` : ''));

const dimRows = computed(() => {
  const b = board.value;
  if (dim.value === 'source') return (b.source || []).map((x) => ({ name: leadSourceLabel(x.source) || x.source, lead_count: x.lead_count }));
  if (dim.value === 'anchor') return (b.anchor_top || []).map((x) => ({ name: x.name, lead_count: x.lead_count }));
  if (dim.value === 'sales') return (b.sales_top || []).map((x) => ({ name: x.name, lead_count: x.lead_count }));
  return (b.platform || []).map((x) => ({ name: plat(x.platform), lead_count: x.lead_count }));
});
const maxRank = computed(() => Math.max(1, ...dimRows.value.map((r) => r.lead_count || 0)));

function dateOffset(n) { const d = new Date(); d.setDate(d.getDate() + n); return d.toISOString().slice(0, 10); }
function fmt(n) { return n == null ? '--' : Number(n).toLocaleString(); }
function fmtMoney(n) { return n == null ? '--' : (Number(n) >= 10000 ? (Number(n) / 10000).toFixed(1) + 'w' : '¥' + Number(n).toLocaleString()); }
function pctN(v) { return v == null ? '--' : (v * 100).toFixed(1) + '%'; }
function pctOf(v, max) { const n = Number(v) || 0; return max ? Math.round((n / max) * 100) : 0; }

function bucketed(daily) {
  const map = new Map(), order = [];
  for (const it of daily) {
    const k = it.label.slice(0, 10);
    if (!map.has(k)) { map.set(k, { label: k.slice(5), lead: 0, spend: 0 }); order.push(k); }
    const b = map.get(k); b.lead += (it.lead || 0); b.spend += (it.spend || 0);
  }
  return order.map((k) => map.get(k));
}

async function load() {
  const r = await leadsBoard({ dateFrom: range.value[0], dateTo: range.value[1], platform: platform.value.length ? platform.value.join(',') : undefined });
  r.trend.totals = { lead: r.trend.daily.reduce((a, x) => a + (x.lead || 0), 0), spend: r.trend.daily.reduce((a, x) => a + (x.spend || 0), 0) };
  board.value = { ...r, _items: bucketed(r.trend.daily || []) };
  renderTrend();
}

function renderTrend() {
  const items = board.value._items || [];
  const labels = items.map((b) => b.label);
  const leadCount = items.map((b) => b.lead);
  const spend = items.map((b) => b.spend);
  const cpl = items.map((b) => (b.lead ? +(b.spend / b.lead).toFixed(2) : 0));
  if (!trendChart) trendChart = initChart(trendEl.value);
  trendChart.setOption({
    color: [C.brand, C.gold, C.green],
    tooltip: { trigger: 'axis', axisPointer: { type: 'shadow' } },
    legend: { top: 0, right: 0, data: ['留资', '花费', '单客成本'], icon: 'circle', itemWidth: 8, itemHeight: 8, textStyle: { fontSize: 12, color: '#666' } },
    grid: { left: 42, right: 104, top: 34, bottom: 30 },
    xAxis: { type: 'category', data: labels, axisLabel: { color: '#888', fontSize: 11, interval: labels.length > 20 ? 'auto' : 0 } },
    yAxis: [
      { type: 'value', name: '留资', nameTextStyle: { color: '#999' }, splitLine: { lineStyle: { color: '#f0f0f0' } }, axisLabel: { color: '#999' } },
      { type: 'value', name: '花费(¥)', nameTextStyle: { color: '#999' }, splitLine: { show: false }, axisLabel: { color: '#999' } },
      { type: 'value', name: '单客成本(¥)', nameTextStyle: { color: '#999' }, splitLine: { show: false }, offset: 52, axisLabel: { color: '#999' } },
    ],
    series: [
      { name: '留资', type: 'bar', yAxisIndex: 0, data: leadCount, barWidth: '24%', itemStyle: { color: C.brandLight, borderRadius: [3, 3, 0, 0] } },
      { name: '花费', type: 'bar', yAxisIndex: 1, data: spend, barWidth: '24%', itemStyle: { color: '#f0d9b5', borderRadius: [3, 3, 0, 0] }, barGap: '0%' },
      { name: '单客成本', type: 'line', yAxisIndex: 2, data: cpl, smooth: true, symbol: 'circle', symbolSize: 5, lineStyle: { color: C.green, width: 2 }, itemStyle: { color: C.green } },
    ],
  });
}

function renderMisc() { /* 排名条为响应式 computed，无需 EChart；仅触发更新 */ void dim.value; }

function initChart(el) { return echarts.init(el); }

function onResize() { trendChart && trendChart.resize(); }
onMounted(() => { window.addEventListener('resize', onResize); load(); });
</script>

<style scoped>
.ai-card { border: 1px solid #ece5f5; }
.ai-head { display: flex; align-items: center; font-size: 14px; font-weight: 600; color: #0e6e7e; }
.ai-range { margin-left: auto; font-size: 12px; color: #999; font-weight: 400; }
.ai-text { margin: 8px 0 4px; color: #444; line-height: 1.7; }
.ai-bullets { margin: 0; padding-left: 18px; color: #666; font-size: 13px; line-height: 1.8; }
.toolbar { display: flex; align-items: center; justify-content: space-between; margin-bottom: 12px; }
.chart-box { width: 100%; }
.rank-list { display: flex; flex-direction: column; gap: 10px; min-height: 120px; }
.rank-row { display: flex; align-items: center; gap: 10px; font-size: 13px; }
.rank-name { width: 120px; color: #444; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.rank-bar { flex: 1; background: #f0f0f0; border-radius: 6px; height: 16px; overflow: hidden; }
.rank-fill { height: 100%; background: linear-gradient(90deg, #b39ddb, #8b5cf6); border-radius: 6px; transition: width .3s; }
.rank-val { width: 60px; text-align: right; color: #8b5cf6; font-weight: 600; }
</style>