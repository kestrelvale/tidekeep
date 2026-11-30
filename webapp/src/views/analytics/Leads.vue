<template>
  <div>
    <PageHeader title="获客分析">
      <template #toolbar>
        <el-date-picker v-model="range" type="daterange" value-format="YYYY-MM-DD" :clearable="false" @change="load" />
        <el-select v-model="platform" placeholder="平台" clearable style="width: var(--ctl-sm)" @change="load">
          <el-option v-for="p in PLATFORM_OPTIONS" :key="p" :label="plat(p)" :value="p" />
        </el-select>
        <el-button type="primary" @click="load">查询</el-button>
      </template>
    </PageHeader>

    <div class="chart-grid">
      <!-- 1 留资趋势 -->
      <ChartBlock title="留资趋势" chart-id="trend" :params="params" :fingerprint="fp" @to-plan="toPlan">
        <EChart :option="trendOption" style="height: 280px" />
      </ChartBlock>

      <!-- 2 来源质量 -->
      <ChartBlock title="来源质量" chart-id="source" :params="params" :fingerprint="fp" @to-plan="toPlan">
        <EChart :option="sourceOption" style="height: 280px" />
      </ChartBlock>

      <!-- 3 平台对比 -->
      <ChartBlock title="平台对比" chart-id="platform" :params="params" :fingerprint="fp" @to-plan="toPlan">
        <EChart :option="platformOption" style="height: 280px" />
      </ChartBlock>

      <!-- 4 主播能力 -->
      <ChartBlock title="主播能力" chart-id="anchor" :params="params" :fingerprint="fp" @to-plan="toPlan">
        <EChart :option="anchorOption" style="height: 300px" />
      </ChartBlock>

      <!-- 5 时段分布 -->
      <ChartBlock title="时段分布（0-23 时）" chart-id="timeslot" :params="params" :fingerprint="fp" @to-plan="toPlan">
        <EChart :option="hourOption" style="height: 280px" />
      </ChartBlock>

      <!-- 6 线索状态漏斗 -->
      <ChartBlock title="线索状态漏斗" chart-id="status" :params="params" :fingerprint="fp" @to-plan="toPlan">
        <EChart :option="statusOption" style="height: 280px" />
      </ChartBlock>
    </div>

    <!-- 线索明细 -->
    <div class="page-card" style="margin-top: 14px">
      <div class="block-head">
        <h3 class="page-title" style="margin: 0">线索明细（近 {{ detail.length }} 条）</h3>
        <el-tag size="small" effect="plain">最多展示 200 条</el-tag>
      </div>
      <el-table :data="detail" size="small" max-height="360">
        <el-table-column label="留资时间" width="160"><template #default="{ row }">{{ fmtTime(row.created_at) }}</template></el-table-column>
        <el-table-column prop="name" label="客户" width="140" />
        <el-table-column prop="phone" label="电话" width="140" />
        <el-table-column label="平台" width="100"><template #default="{ row }">{{ plat(row.platform) }}</template></el-table-column>
        <el-table-column label="来源" min-width="120"><template #default="{ row }">{{ leadSource(row.source) }}</template></el-table-column>
      </el-table>
      <el-empty v-if="!detail.length" description="该时段无留资" :image-size="60" />
    </div>

    <!-- 投流建议单 -->
    <div style="margin-top: 14px">
      <PlanSheet ref="planSheetRef" />
    </div>
  </div>
</template>

<script setup>
import { ref, onMounted, computed } from 'vue';
import PageHeader from '../../components/PageHeader.vue';
import { anaLeads, anaAnchor } from '../../api';
import { plat, PLATFORM_OPTIONS, leadSource } from '../../utils/plat';
import ChartBlock from './components/ChartBlock.vue';
import EChart from './components/EChart.vue';
import PlanSheet from './components/PlanSheet.vue';

const C = { douyin: '#e5484d', shipinha: '#0d9488', xhs: '#ff5a5f', lead: '#0e6e7e', cpl: '#67c23a', spend: '#f0a34a', convert: '#f56c6c' };
const STATUS_LABEL = { NEW: '新线索', ASSIGNED: '待跟进', FOLLOWING: '跟进中', CONVERTED: '已转化', LOST: '已流失', INVALID: '无效' };
const STATUS_ROW = { NEW: C.lead, ASSIGNED: C.spend, FOLLOWING: '#8b5cf6', CONVERTED: C.convert, LOST: '#9ca3af', INVALID: '#1f2937' };

const range = ref([dateOffset(-6), dateOffset(0)]);
const platform = ref('');
const data = ref({ trend: [], bySource: [], byHour: [], detail: [], statusFunnel: [], byPlatform: [] });
const anchors = ref([]);
const planSheetRef = ref(null);

const params = computed(() => ({ dateFrom: range.value?.[0], dateTo: range.value?.[1], platform: platform.value || undefined }));
const fp = computed(() => JSON.stringify(params.value));

function dateOffset(n) { const d = new Date(); d.setDate(d.getDate() + n); return d.toISOString().slice(0, 10); }
function fmtTime(t) { return t ? String(t).slice(0, 19).replace('T', ' ') : '--'; }
function pname(p) { return plat(p); }
function fmt(n) { return n == null ? '--' : Number(n).toLocaleString(); }
function pct(v) { return v == null ? '--' : (v * 100).toFixed(1) + '%'; }

const trend = computed(() => data.value.trend || []);
const bySource = computed(() => data.value.bySource || []);
const byPlatform = computed(() => data.value.byPlatform || []);
const hourRows = computed(() => (data.value.byHour || []).filter((h) => h.lead_count > 0));
const statusFunnel = computed(() => data.value.statusFunnel || []);
const detail = computed(() => data.value.detail || []);

// 1 留资趋势
const trendOption = computed(() => {
  const grouped = new Map();
  for (const t of trend.value) {
    if (!grouped.has(t.snapshot_date)) grouped.set(t.snapshot_date, { date: t.snapshot_date, total: 0 });
    grouped.get(t.snapshot_date).total += t.lead_count;
  }
  const days = Array.from(grouped.values()).sort((a, b) => (a.date < b.date ? -1 : 1));
  if (!days.length) return {};
  return {
    tooltip: { trigger: 'axis' },
    grid: { left: 50, right: 30, bottom: 30, top: 20 },
    xAxis: { type: 'category', data: days.map((d) => d.date.slice(5)), axisLabel: { color: '#666' } },
    yAxis: { type: 'value', axisLabel: { color: '#888' } },
    series: [{ name: '留资', type: 'line', smooth: true, areaStyle: { opacity: 0.12 }, data: days.map((d) => d.total), itemStyle: { color: C.lead } }],
  };
});

// 2 来源质量（留资 + 单客成本）
const sourceOption = computed(() => {
  const list = bySource.value;
  if (!list.length) return {};
  return {
    tooltip: { trigger: 'axis' },
    legend: { bottom: 0, data: ['留资', '单客成本'] },
    grid: { left: 50, right: 60, bottom: 40, top: 20 },
    xAxis: { type: 'category', data: list.map((s) => s.source) },
    yAxis: [
      { type: 'value' },
      { type: 'value', name: '单客成本', splitLine: { show: false }, axisLabel: { color: '#888' } },
    ],
    series: [
      { name: '留资', type: 'bar', barMaxWidth: 30, data: list.map((s) => s.lead_count), itemStyle: { color: C.lead } },
      { name: '单客成本', type: 'line', smooth: true, yAxisIndex: 1, data: list.map((s) => s.cpl ?? null), itemStyle: { color: C.cpl } },
    ],
  };
});

// 3 平台对比
const platformOption = computed(() => {
  const list = byPlatform.value;
  if (!list.length) return {};
  return {
    tooltip: { trigger: 'axis' },
    legend: { bottom: 0, data: ['留资', '花费', '单客成本'] },
    grid: { left: 50, right: 70, bottom: 36, top: 20 },
    xAxis: { type: 'category', data: list.map((p) => pname(p.platform)) },
    yAxis: [
      { type: 'value', name: '留资', axisLabel: { color: '#888' } },
      { type: 'value', name: '单客成本', splitLine: { show: false }, axisLabel: { color: '#888' } },
      { type: 'value', name: '花费(元)', splitLine: { show: false }, axisLabel: { color: '#888' } },
    ],
    series: [
      { name: '留资', type: 'bar', data: list.map((p) => p.lead_count), itemStyle: { color: C.lead }, barMaxWidth: 26 },
      { name: '花费', type: 'bar', yAxisIndex: 2, data: list.map((p) => p.spend), itemStyle: { color: C.spend }, barMaxWidth: 26 },
      { name: '单客成本', type: 'line', smooth: true, yAxisIndex: 1, data: list.map((p) => p.cpl ?? null), itemStyle: { color: C.cpl } },
    ],
  };
});

// 4 主播能力
const anchorOption = ref({});
async function loadAnchors() {
  const r = await anaAnchor(params.value);
  anchors.value = r.anchors || [];
  const top = anchors.value.slice(0, 10);
  anchorOption.value = {
    tooltip: { trigger: 'axis' },
    legend: { bottom: 0, data: ['留资', '留资率%'] },
    grid: { left: 90, right: 50, bottom: 36, top: 20 },
    xAxis: { type: 'value' },
    yAxis: { type: 'category', inverse: true, data: top.map((a) => a.anchor) },
    series: [
      { name: '留资', type: 'bar', data: top.map((a) => a.leads), itemStyle: { color: C.lead }, barMaxWidth: 18 },
      { name: '留资率%', type: 'line', data: top.map((a) => a.lead_rate ?? 0), itemStyle: { color: C.cpl } },
    ],
  };
}

// 5 时段分布
const hourOption = computed(() => {
  const list = hourRows.value;
  if (!list.length) return {};
  return {
    tooltip: { trigger: 'axis' },
    grid: { left: 50, right: 30, bottom: 30, top: 20 },
    xAxis: { type: 'category', data: list.map((h) => `${h.hour_bucket}时`), axisLabel: { color: '#666' }, axisLabelInterval: 'auto' },
    yAxis: { type: 'value', axisLabel: { color: '#888' } },
    series: [{ name: '留资', type: 'bar', data: list.map((h) => h.lead_count), itemStyle: { color: C.douyin }, barMaxWidth: 22 }],
  };
});

// 6 状态漏斗
const statusOption = computed(() => {
  const list = statusFunnel.value;
  if (!list.length) return {};
  return {
    tooltip: { trigger: 'item', formatter: '{b}: {c} 条' },
    legend: { bottom: 0, type: 'scroll' },
    series: [{
      type: 'pie', radius: ['40%', '68%'], center: ['50%', '44%'],
      avoidLabelOverlap: true, label: { show: true, formatter: '{b}\n{c}条' },
      data: list.map((s) => ({ name: STATUS_LABEL[s.status] || s.status, value: s.count, itemStyle: { color: STATUS_ROW[s.status] || C.lead } })),
    }],
  };
});

async function load() {
  data.value = await anaLeads({ ...params.value, includeDetail: 'true' });
  await loadAnchors();
}
function toPlan(p) { planSheetRef.value && planSheetRef.value.add(p); }

onMounted(load);
</script>

<style scoped>
.chart-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 14px; }
@media (max-width: 1100px) { .chart-grid { grid-template-columns: 1fr; } }
.block-head { display: flex; align-items: center; justify-content: space-between; margin-bottom: 12px; }
</style>