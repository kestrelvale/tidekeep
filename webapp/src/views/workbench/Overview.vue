<template>
  <div>
    <!-- 页头 -->
    <PageHeader title="今日作战">
      <template #actions><el-button type="primary" @click="refresh('manual')">刷新</el-button></template>
      <template #toolbar>
        <span class="filter-label">日期</span>
        <el-date-picker v-model="date" type="date" value-format="YYYY-MM-DD" :clearable="false" style="width: var(--ctl-date)" @change="onFilterChange" />
        <el-select v-model="platform" placeholder="平台" clearable style="width: var(--ctl-sm)" @change="onFilterChange">
          <el-option v-for="p in PLATFORM_OPTIONS" :key="p" :label="plat(p)" :value="p" />
        </el-select>
        <div class="refresh-indicator">
          <span>自动刷新: 60s</span>
          <el-switch v-model="autoRefresh" size="small" @change="onAutoToggle" />
          <span v-if="autoRefresh" class="last-refresh">上次 {{ lastRefreshTime }}</span>
        </div>
      </template>
    </PageHeader>

    <!-- 主视觉带：一屏一个焦点 -->
    <div class="hero">
      <div class="hero-main">
        <!-- 潮汐纹：三道错速的浪线，很淡，只负责让空白有呼吸 -->
        <svg class="hero-wave" viewBox="0 0 420 140" preserveAspectRatio="none" aria-hidden="true">
          <path class="w w1" d="M-20 96 C 60 60, 120 122, 200 92 S 340 62, 440 96" />
          <path class="w w2" d="M-20 112 C 60 80, 130 132, 210 104 S 350 80, 440 112" />
          <path class="w w3" d="M-20 78 C 70 48, 120 106, 205 78 S 345 50, 440 78" />
        </svg>
        <div class="hero-label">今日留资 · TODAY LEADS</div>
        <div class="hero-num">{{ fmt(k.lead_count) }}<small>条</small></div>
        <div class="hero-foot">
          <span class="hero-delta">转化 {{ fmt(k.conversion_count) }}</span>
          <span class="hero-hint">单客成本 {{ cost.cpl ?? '--' }} 元 · 转化率 {{ pctN(cost.conversion_rate) }}</span>
        </div>
      </div>
      <div class="hero-side">
        <div class="hero-stat">
          <div class="chip-label">今日花费</div>
          <div class="chip-num">{{ fmtMoney(cost.total_spend) }}</div>
          <div class="chip-sub">待对账 {{ cost.spend_missing_sessions }}</div>
        </div>
        <div class="hero-stat">
          <div class="chip-label">在线峰值</div>
          <div class="chip-num">{{ fmt(k.peak_online) }}</div>
          <div class="chip-sub">互动 {{ fmt(k.interact_count) }}</div>
        </div>
        <div class="hero-stat">
          <div class="chip-label">今日评论</div>
          <div class="chip-num">{{ fmt(k.comment_count) }}</div>
          <div class="chip-sub">涨粉 {{ fmt(k.add_fans) }}</div>
        </div>
      </div>
    </div>

    <!-- 核心结论 AI 摘要 -->
    <AISummary :params="summaryParams" :fingerprint="fp" use="workbench" />


    <!-- LIVE 实时横幅（有直播中场次才显示） -->
    <div v-if="liveMatrix.length" class="page-card live-banner" style="margin-top: 14px">
      <el-tag type="danger" effect="dark" size="small">LIVE</el-tag>
      <span style="margin-left:8px">正在直播：</span>
      <template v-for="(lg, i) in liveMatrix" :key="lg.session_id">
        <el-tag v-if="i" effect="plain" style="margin-left:6px">|</el-tag>
        <span style="margin-left:6px">{{ plat(lg.platform) }} · 在线 {{ fmt(lg.online_count) }}</span>
      </template>
    </div>

    <!-- 图表区 -->
    <div class="chart-grid">
      <!-- 1 今日平台对比 -->
      <ChartBlock title="今日平台对比" chart-id="today_platform" :params="params" :fingerprint="fp" use="workbench" @to-plan="toPlan">
        <EChart :option="platformOption" style="height: 260px" />
      </ChartBlock>

      <!-- 2 今日场次状态看板 -->
      <ChartBlock title="今日场次状态看板" chart-id="today_sessions" :params="params" :fingerprint="fp" use="workbench" @to-plan="toPlan">
        <div style="height: 300px">
          <el-table :data="sessions" size="small" :max-height="300">
            <el-table-column prop="session_title" label="场次" min-width="130" />
            <el-table-column label="平台" width="70"><template #default="{ row }"><el-tag size="small" effect="plain">{{ plat(row.platform) }}</el-tag></template></el-table-column>
            <el-table-column label="状态" width="80"><template #default="{ row }"><el-tag :type="statusType(row.session_status)" size="small">{{ sessionStatus(row.session_status) }}</el-tag></template></el-table-column>
            <el-table-column prop="online_count" label="在线" width="64" />
            <el-table-column prop="lead_count" label="留资" width="64" />
            <el-table-column label="单客成本" width="70"><template #default="{ row }">{{ row.cpl ?? '--' }}</template></el-table-column>
          </el-table>
        </div>
      </ChartBlock>

      <!-- 3 今日时段分布 -->
      <ChartBlock title="今日时段分布" chart-id="today_timeslot" :params="params" :fingerprint="fp" use="workbench" @to-plan="toPlan">
        <EChart :option="timeslotOption" style="height: 260px" />
      </ChartBlock>

      <!-- 4 今日转化分析 -->
      <ChartBlock title="今日转化分析" chart-id="today_convert" :params="params" :fingerprint="fp" use="workbench" @to-plan="toPlan">
        <EChart v-if="!convertEmpty" :option="convertOption" style="height: 260px" />
        <el-empty v-else description="今日暂无留资，暂无可分析" :image-size="60" />
      </ChartBlock>

      <!-- 5 获客漏斗 -->
      <ChartBlock title="获客漏斗" chart-id="today_funnel" :params="params" :fingerprint="fp" use="workbench" @to-plan="toPlan">
        <EChart :option="funnelOption" style="height: 260px" />
      </ChartBlock>

      <!-- 6 今日互动概览（填补网格空位） -->
      <ChartBlock title="今日互动概览" chart-id="today_interact" :params="params" :fingerprint="fp" use="workbench" @to-plan="toPlan">
        <EChart :option="interactOption" style="height: 260px" />
      </ChartBlock>
    </div>

    <!-- 底部投流计划单 -->
    <div style="margin-top: 14px">
      <PlanSheet ref="planSheetRef" />
    </div>
  </div>
</template>

<script setup>
import { ref, onMounted, onBeforeUnmount, computed } from 'vue';
import { workbenchToday, anaTimeslot, anaLeads, anaOverview, workbenchMonitor, lastCollect } from '../../api';
import PageHeader from '../../components/PageHeader.vue';
import { plat, PLATFORM_OPTIONS, sessionStatus } from '../../utils/plat';
import ChartBlock from '../analytics/components/ChartBlock.vue';
import AISummary from '../analytics/components/AISummary.vue';
import PlanSheet from '../analytics/components/PlanSheet.vue';
import EChart from '../analytics/components/EChart.vue';

const platform = ref('');
const date = ref(new Date().toISOString().slice(0, 10));
const autoRefresh = ref(true);
const lastRefreshTime = ref('');
const fp = ref('');
const planSheetRef = ref(null);

const data = ref({ sessions: [], funnel: {}, cost_card: {}, my_todo_count: { total: 0, overdue: 0 } });
const byPlatData = ref([]);
const timeslotData = ref([]);
const convertData = ref([]);
let lastRawFp = '';

const params = computed(() => ({ platform: platform.value || undefined, date: date.value }));
const summaryParams = computed(() => ({ platform: platform.value || undefined, date: date.value }));

const sessions = computed(() => data.value.sessions || []);
const k = computed(() => data.value.funnel || {});
const cost = computed(() => data.value.cost_card || {});
const todo = computed(() => data.value.my_todo_count || { total: 0, overdue: 0 });
const liveMatrix = ref([]);

const C = { lead: '#0e6e7e', spend: '#f0a34a', cpl: '#67c23a', douyin: '#e5484d', shipinha: '#0d9488' };
function fmt(n) { return n == null ? '--' : Number(n).toLocaleString(); }
function fmtMoney(n) { return n == null ? '--' : (Number(n) >= 10000 ? (Number(n) / 10000).toFixed(1) + 'w' : '¥' + Number(n).toLocaleString()); }
function pctN(v) { return v == null ? '--' : (v * 100).toFixed(2) + '%'; }
function statusType(s) { return { DRAFT: 'info', LIVE: 'success', ENDED: 'warning', CANCELLED: 'danger' }[s] || 'info'; }

// 平台对比
const platformOption = computed(() => {
  const bp = byPlatData.value;
  if (!bp.length) return {};
  return {
    tooltip: { trigger: 'axis' },
    legend: { bottom: 0, data: ['留资', '花费', '单客成本'] },
    grid: { left: 50, right: 50, bottom: 40, top: 20 },
    xAxis: { type: 'category', data: bp.map((b) => plat(b.platform)) },
    yAxis: [
      { type: 'value', name: '留资/花费' }, { type: 'value', name: '单客成本', splitLine: { show: false } },
    ],
    series: [
      { name: '留资', type: 'bar', data: bp.map((b) => b.lead_count), itemStyle: { color: C.lead }, barMaxWidth: 30 },
      { name: '花费', type: 'bar', data: bp.map((b) => b.spend), itemStyle: { color: C.spend }, barMaxWidth: 30 },
      { name: '单客成本', type: 'line', smooth: true, yAxisIndex: 1, data: bp.map((b) => b.cpl ?? 0), itemStyle: { color: C.cpl } },
    ],
  };
});

// 今日时段
const timeslotOption = ref({});
async function loadTimeslot() {
  const d = date.value;
  const r = await anaTimeslot({ dateFrom: d, dateTo: d, platform: platform.value || undefined });
  const hours = Array.from({ length: 24 }, (_, i) => {
    const row = (r.hours || []).find((x) => x.hour === i) || { lead_count: 0 };
    return row.lead_count;
  });
  timeslotOption.value = {
    tooltip: { trigger: 'axis' },
    grid: { left: 40, right: 20, top: 20, bottom: 30 },
    xAxis: { type: 'category', data: Array.from({ length: 24 }, (_, i) => `${i}时`), axisLabel: { interval: 2 } },
    yAxis: [{ type: 'value' }],
    series: [{ name: '时段留资', type: 'bar', data: hours, itemStyle: { color: C.lead }, barMaxWidth: 16 }],
  };
}

// 今日转化：由单一来源环改为「今日线索状态构成」环，始终展示完整 6 状态（0 淡色占位）+ 中心总留资/转化率，分析颗粒度更清晰
const convertOption = ref({});
const convertEmpty = ref(false);
async function loadConvert() {
  const d = date.value;
  const r = await anaLeads({ dateFrom: d, dateTo: d, platform: platform.value || undefined });
  const sfMap = new Map((r.statusFunnel || []).map((s) => [s.status, s.count]));
  const stDef = [
    { k: 'NEW', label: '新线索' }, { k: 'ASSIGNED', label: '待跟进' }, { k: 'FOLLOWING', label: '跟进中' },
    { k: 'CONVERTED', label: '已转化' }, { k: 'LOST', label: '已流失' }, { k: 'INVALID', label: '无效' },
  ];
  const colormap = { '新线索': C.lead, '待跟进': '#ff7a59', '跟进中': '#8b5cf6', '已转化': '#17a673', '已流失': '#9ca3af', '无效': '#5b616a' };
  const data = stDef.map((s) => ({ name: s.label, value: sfMap.get(s.k) || 0 }));
  const total = data.reduce((a, x) => a + x.value, 0);
  const conv = sfMap.get('CONVERTED') || 0;
  convertEmpty.value = total === 0;
  convertOption.value = {
    tooltip: { trigger: 'item', formatter: '{b}: {c} 条 ({d}%)' },
    legend: { bottom: 0, type: 'scroll', data: data.map((x) => x.name) },
    title: {
      text: String(total), subtext: total > 0 ? `转化率 ${((conv / total) * 100).toFixed(1)}%` : '今日暂未留资',
      left: 'center', top: '30%',
      textStyle: { fontSize: 26, color: C.lead, fontWeight: 700 },
      subtextStyle: { fontSize: 12, color: '#888' },
    },
    series: [{
      type: 'pie', radius: ['48%', '70%'], center: ['50%', '48%'],
      avoidLabelOverlap: true, label: { show: false }, emphasis: { label: { show: true, formatter: '{b}\n{c} 条' } },
      data: data.map((x) => ({ ...x, itemStyle: { color: colormap[x.name] || C.lead, opacity: x.value > 0 ? 1 : 0.15 } })),
    }],
  };
}

// 漏斗
const funnelOption = computed(() => {
  const f = data.value.funnel || {};
  const watch = Number(f.watch_count) || 0;
  const viewer = Number(f.viewer_count) || 0;
  const lead = Number(f.lead_count) || 0;
  const conv = Number(f.conversion_count) || 0;
  // 观看字段可能为0而场观在 viewer（采集回写口径不一）；无观看则用在线兜底，避免图表空白
  const rows = [
    { name: '观看', value: watch || (viewer || lead) },
    { name: '在线观众', value: viewer },
    { name: '留资', value: lead },
    { name: '转化', value: conv },
  ].filter((r) => Number(r.value) > 0);
  if (!rows.length) return {};
  return {
    tooltip: { trigger: 'item', formatter: '{b}: {c}' },
    series: [{
      type: 'funnel', left: '8%', top: 10, bottom: 10, width: '84%',
      min: 0, max: Math.max(...rows.map((x) => x.value || 0), 1), minSize: '20%', maxSize: '100%',
      sort: 'none', gap: 2, label: { formatter: '{b}\n{c}', position: 'inside' },
      data: rows.map((r) => ({ name: r.name, value: r.value })),
    }],
  };
});

async function loadAll() {
  data.value = await workbenchToday(params.value);
  const d = date.value;
  const [ov, mon] = await Promise.all([
    anaOverview({ dateFrom: d, dateTo: d, platform: platform.value || undefined }).catch(() => ({ byPlatform: [] })),
    workbenchMonitor().catch(() => ({ live_matrix: [], lead_stream: [] })),
  ]);
  // 今日平台对比：使用「线索台账」按平台口径（byPlatform=lead 表实计），与今日留资总额一致，
  // 不再用场次归因 byPlatformUnified（full_scene_leads 与 lead 表同源，且会虚高/漏算）
  byPlatData.value = ov.byPlatform || [];
  liveMatrix.value = (mon.live_matrix || []).filter((x) => x.live_stream_status === 'LIVE');
  await Promise.all([loadTimeslot(), loadConvert()]);
  fp.value = JSON.stringify([params.value, data.value.funnel, data.value.cost_card]);
  lastRefreshTime.value = new Date().toLocaleTimeString('zh-CN', { hour12: false });
}

function onFilterChange() { refresh('filter'); }

// 自动刷新
let refreshTimer = null;
let collectTimer = null;
let lastCollectTs = '';
function scheduleAuto() {
  if (refreshTimer) clearInterval(refreshTimer);
  if (collectTimer) clearInterval(collectTimer);
  if (!autoRefresh.value) return;
  refreshTimer = setInterval(() => {
    if (document.hidden) return;
    refresh('auto');
  }, 60000);
  // 采集完成即时联动：15s 探测 last_collect_done_at，发现新批次立即刷新
  collectTimer = setInterval(async () => {
    if (document.hidden) return;
    try {
      const d = await lastCollect();
      const ts = d?.last_collect_done_at || '';
      if (ts && ts !== lastCollectTs) { lastCollectTs = ts; refresh('collect'); }
    } catch { /* ignore */ }
  }, 15000);
}
function refresh(kind) {
  void kind;
  loadAll().catch(() => {});
}
function onAutoToggle() {
  if (autoRefresh.value) { loadAll().catch(() => {}); }
  scheduleAuto();
}
// 挂载时预取当前采集完成时间戳作为基线，避免首次 15s 探测误触发无谓刷新
async function seedCollectBaseline() {
  try { const d = await lastCollect(); lastCollectTs = d?.last_collect_done_at || ''; } catch { lastCollectTs = ''; }
}
// 今日互动概览（横向条形：互动量/组件点击/评论/涨粉）
const interactOption = computed(() => {
  const f = k.value || {};
  const items = [
    { name: '互动量', value: Number(f.interact_count) || 0 },
    { name: '组件点击', value: Number(f.component_clicks) || 0 },
    { name: '评论', value: Number(f.comment_count) || 0 },
    { name: '涨粉', value: Number(f.add_fans) || 0 },
  ].filter((x) => x.value > 0);
  if (!items.length) return {};
  return {
    tooltip: { trigger: 'axis', axisPointer: { type: 'shadow' } },
    grid: { left: 70, right: 40, top: 20, bottom: 20 },
    xAxis: { type: 'value' },
    yAxis: { type: 'category', inverse: true, data: items.map((x) => x.name) },
    series: [{
      name: '今日互动', type: 'bar', data: items.map((x) => x.value),
      barMaxWidth: 18, itemStyle: { color: '#e8a23a' },
      label: { show: true, position: 'right' },
    }],
  };
});

function toPlan(p) { planSheetRef.value && planSheetRef.value.add(p); }

onMounted(() => { scheduleAuto(); seedCollectBaseline(); loadAll().catch(() => {}); });
onBeforeUnmount(() => { if (refreshTimer) clearInterval(refreshTimer); if (collectTimer) clearInterval(collectTimer); });
</script>

<style scoped>
.chart-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 14px; margin-top: 14px; }
@media (max-width: 1100px) { .chart-grid { grid-template-columns: 1fr; } }
.filter-bar { display: flex; align-items: center; gap: 10px; }
.refresh-indicator { display: flex; align-items: center; gap: 6px; margin-left: auto; font-size: 12px; color: var(--ink-3); }
.last-refresh { color: #999; }
</style>