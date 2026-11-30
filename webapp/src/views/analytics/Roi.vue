<template>
  <div>
    <PageHeader title="投入产出">
      <template #toolbar>
        <el-date-picker v-model="range" type="daterange" value-format="YYYY-MM-DD" :clearable="false" @change="load" />
        <el-select v-model="platform" placeholder="平台" clearable style="width: var(--ctl-sm)" @change="load">
          <el-option v-for="p in PLATFORM_OPTIONS" :key="p" :label="plat(p)" :value="p" />
        </el-select>
        <el-button type="primary" @click="load">查询</el-button>
        <el-tag v-if="rec.weightsInUse === false" size="small" type="warning">未配置权重，ROI 按 1:1 折算</el-tag>
      </template>
    </PageHeader>

    <!-- 对账状态 4 张 KPI：对账后花费 / 差额·待对账 / 单客成本 / 加权 ROI -->
    <div class="metric-cards">
      <div class="metric-card"><div class="label">对账后花费（实际消耗）</div><div class="value"><span class="money">{{ fmtMoney(rec.spend_adjusted) }}</span></div><div class="sub">登记 {{ fmtMoney(rec.spend) }} · 留资 {{ cards.leads }} · 成交 {{ cards.converts }}</div></div>
      <div class="metric-card gap-card" @click="gapOpen = true">
        <div class="label">对账差额 · 待对账</div>
        <div class="value" :style="{ color: gapColor }">{{ fmtGap(rec.spend_gap) }}</div>
        <div class="sub">{{ isBalanced ? '已对平（登记=实际）' : `待对账 ${rec.pendingConfirm ?? 0} 天` }}</div>
      </div>
      <div class="metric-card"><div class="label">单客成本</div><div class="value">{{ cards.cpl }}</div><div class="sub">单客成本（实际消耗÷留资）</div></div>
      <div class="metric-card"><div class="label">加权投入产出比</div><div class="value" style="color:#17a673">{{ cards.roi }}</div><div class="sub">产出 ÷ 花费（产出=留资×权重+成交×折算系数）</div></div>
    </div>

    <div class="chart-grid">
      <!-- 1 花费趋势 实际消耗 -->
      <ChartBlock title="花费趋势 · 实际消耗" chart-id="roi-trend" :params="params" :fingerprint="fp" @to-plan="toPlan">
        <EChart :option="trendOption" style="height: 280px" />
      </ChartBlock>

      <!-- 2 渠道 ROI -->
      <ChartBlock title="渠道 ROI" chart-id="roi-channel" :params="params" :fingerprint="fp" @to-plan="toPlan">
        <EChart :option="channelOption" style="height: 300px" />
      </ChartBlock>

      <!-- 3 主播 ROI -->
      <ChartBlock title="主播 ROI" chart-id="roi-anchor" :params="params" :fingerprint="fp" @to-plan="toPlan">
        <EChart :option="anchorOption" style="height: 300px" />
      </ChartBlock>

      <!-- 4 场次 ROI 明细 -->
      <ChartBlock title="场次 ROI 明细" chart-id="roi-session" :params="params" :fingerprint="fp" @to-plan="toPlan">
        <el-table :data="bySession" size="small" max-height="300">
          <el-table-column prop="title" label="场次" min-width="150" />
          <el-table-column label="平台" width="80"><template #default="{ row }">{{ plat(row.platform) }}</template></el-table-column>
          <el-table-column label="花费" width="96"><template #default="{ row }"><span class="money">{{ fmtMoney(row.spend) }}</span></template></el-table-column>
          <el-table-column prop="lead_count" label="留资" width="70" />
          <el-table-column label="单客成本" width="80"><template #default="{ row }">{{ row.cpl ?? '--' }}</template></el-table-column>
          <el-table-column label="ROI" width="80"><template #default="{ row }">{{ row.roi ?? '--' }}</template></el-table-column>
        </el-table>
        <el-empty v-if="!bySession.length" description="暂无场次数据" :image-size="60" />
      </ChartBlock>

      <!-- 5 浪费识别 -->
      <ChartBlock title="浪费识别" chart-id="roi-waste" :params="params" :fingerprint="fp" @to-plan="toPlan">
        <el-table :data="waste" size="small" max-height="300">
          <el-table-column prop="title" label="场次" min-width="140" />
          <el-table-column label="平台" width="80"><template #default="{ row }">{{ plat(row.platform) }}</template></el-table-column>
          <el-table-column label="花费" width="96"><template #default="{ row }"><span class="money">{{ fmtMoney(row.spend) }}</span></template></el-table-column>
          <el-table-column label="单客成本" width="90"><template #default="{ row }"><span class="danger">{{ row.cpl }}</span></template></el-table-column>
          <el-table-column label="阈值" width="90"><template #default="{ row }">&gt;{{ row.threshold }}</template></el-table-column>
        </el-table>
        <el-empty v-if="!waste.length" description="本期暂无浪费场次（均低于阈值）" :image-size="60" />
      </ChartBlock>

      <!-- 6 各渠道投入产出比 排名 -->
      <ChartBlock title="各渠道投入产出比（排名）" chart-id="roi-channel-roi" :params="params" :fingerprint="fp" @to-plan="toPlan">
        <EChart :option="channelRoiOption" style="height: 300px" />
        <el-empty v-if="!byChannel.length" description="暂无渠道花费数据" :image-size="60" />
      </ChartBlock>
    </div>

    <!-- 投流建议单 -->
    <div style="margin-top: 14px">
      <PlanSheet ref="planSheetRef" />
    </div>

    <!-- 对账差额明细：点击「对账差额·待对账」卡片打开 -->
    <el-drawer v-model="gapOpen" title="对账差额明细（登记 vs 实际）" size="480px">
      <el-table :data="gapDetail" size="small" max-height="520">
        <el-table-column prop="date" label="日期" width="110" />
        <el-table-column label="登记花费" width="110"><template #default="{ row }"><span class="money">{{ fmtMoney(row.registered) }}</span></template></el-table-column>
        <el-table-column label="实际消耗" width="110"><template #default="{ row }"><span class="money">{{ fmtMoney(row.actual) }}</span></template></el-table-column>
        <el-table-column label="差额" width="90">
          <template #default="{ row }"><span :style="{ color: Math.abs(row.gap) > 0.5 ? '#e2574c' : '#17a673' }">{{ fmtGap(row.gap) }}</span></template>
        </el-table-column>
        <el-table-column label="状态" width="90">
          <template #default="{ row }">
            <el-tag :type="Math.abs(row.gap) > 0.5 ? 'danger' : 'success'" size="small">{{ Math.abs(row.gap) > 0.5 ? '待对账' : '已对平' }}</el-tag>
          </template>
        </el-table-column>
      </el-table>
      <el-empty v-if="!gapDetail.length" description="所选区间内无差额（登记=实际）" :image-size="60" />
      <div class="gap-note">差额 = 实际消耗 − 登记花费（>¥0.5 即视为待对账）</div>
    </el-drawer>
  </div>
</template>

<script setup>
import { ref, onMounted, computed } from 'vue';
import PageHeader from '../../components/PageHeader.vue';
import { anaRoi } from '../../api';
import { plat, PLATFORM_OPTIONS } from '../../utils/plat';
import ChartBlock from './components/ChartBlock.vue';
import EChart from './components/EChart.vue';
import PlanSheet from './components/PlanSheet.vue';

const C = { registered: '#ff7a59', actual: '#0e6e7e', cpl: '#e2574c', roi: '#17a673', lead: '#0e6e7e' };
const range = ref([dateOffset(-13), dateOffset(0)]);
const platform = ref('');
const gapOpen = ref(false);
const data = ref({ reconciliation: {}, cards: {}, byChannel: [], byAnchor: [], bySession: [], waste: [], curve: [] });
const planSheetRef = ref(null);

const rec = computed(() => data.value.reconciliation || {});
const cards = computed(() => data.value.cards || {});
const gap = computed(() => Number(rec.value.spend_gap) || 0);
const isBalanced = computed(() => Math.abs(gap.value) < 0.5);
const gapColor = computed(() => (isBalanced.value ? '#17a673' : '#e2574c'));
function fmtGap(n) { return n == null ? '--' : (Math.abs(Number(n)) >= 10000 ? (Number(n) / 10000).toFixed(1) + 'w' : (Number(n) > 0 ? '+' : '') + '¥' + Number(n).toLocaleString()); }
const byChannel = computed(() => data.value.byChannel || []);
const byAnchor = computed(() => data.value.byAnchor || []);
const bySession = computed(() => data.value.bySession || []);
const waste = computed(() => data.value.waste || []);
const curve = computed(() => data.value.curve || []);
// 对账差额明细：差额 > ¥0.5 的天（与后端 pendingConfirm 口径一致）
const gapDetail = computed(() => curve.value
  .filter((c) => Math.abs(Number(c.actual) - Number(c.registered)) > 0.5)
  .map((c) => ({ date: c.snapshot_date, registered: Number(c.registered), actual: Number(c.actual), gap: Number(c.actual) - Number(c.registered) }))
  .sort((a, b) => (a.date > b.date ? -1 : 1)));

const params = computed(() => ({ dateFrom: range.value?.[0], dateTo: range.value?.[1], platform: platform.value || undefined }));
const fp = computed(() => JSON.stringify(params.value));

function dateOffset(n) { const d = new Date(); d.setDate(d.getDate() + n); return d.toISOString().slice(0, 10); }
function fmtMoney(n) { return n == null ? '--' : (Math.abs(Number(n)) >= 10000 ? (Number(n) / 10000).toFixed(1) + 'w' : '¥' + Number(n).toLocaleString()); }

const trendOption = computed(() => {
  if (!curve.value.length) return {};
  return {
    tooltip: { trigger: 'axis' },
    legend: { bottom: 0, data: ['实际消耗'] },
    grid: { left: 60, right: 30, bottom: 36, top: 20 },
    xAxis: { type: 'category', data: curve.value.map((c) => c.snapshot_date.slice(5)), axisLabel: { interval: 'auto', color: '#888' } },
    yAxis: { type: 'value', axisLabel: { color: '#888' } },
    series: [
      { name: '实际消耗', type: 'line', smooth: true, areaStyle: { opacity: 0.12 }, data: curve.value.map((c) => c.actual), itemStyle: { color: C.actual } },
    ],
  };
});

const channelOption = computed(() => {
  const list = byChannel.value;
  if (!list.length) return {};
  return {
    tooltip: { trigger: 'axis' },
    legend: { bottom: 0, data: ['花费', '单客成本'] },
    grid: { left: 60, right: 60, bottom: 36, top: 20 },
    xAxis: { type: 'category', data: list.map((c) => plat(c.channel)) },
    yAxis: [
      { type: 'value', name: '花费', axisLabel: { color: '#888' } },
      { type: 'value', name: '单客成本', splitLine: { show: false }, axisLabel: { color: '#888' } },
    ],
    series: [
      { name: '花费', type: 'bar', data: list.map((c) => c.spend), itemStyle: { color: C.lead }, barMaxWidth: 40 },
      { name: '单客成本', type: 'line', smooth: true, yAxisIndex: 1, data: list.map((c) => c.cpl ?? null), itemStyle: { color: C.cpl } },
    ],
  };
});

// 各渠道投入产出比 · 排名条（从高到低，>=1 绿 <1 红）
const channelRoiOption = computed(() => {
  const list = [...byChannel.value].filter((c) => c.roi != null).sort((a, b) => b.roi - a.roi);
  if (!list.length) return {};
  return {
    tooltip: { formatter: (p) => { const d = list[p.dataIndex]; return `${plat(d.channel)}<br/>投入产出比：${d.roi}${d.cpl != null ? `<br/>单客成本：${d.cpl}` : ''}`; } },
    grid: { left: 90, right: 40, bottom: 30, top: 20 },
    xAxis: { type: 'value', axisLabel: { color: '#888' } },
    yAxis: { type: 'category', inverse: true, data: list.map((c) => plat(c.channel)), axisLabel: { color: '#5b616a' } },
    series: [{
      name: '投入产出比',
      type: 'bar',
      data: list.map((c) => c.roi),
      barMaxWidth: 30,
      label: { show: true, position: 'right', formatter: '{c}' },
      itemStyle: { color: (p) => (list[p.dataIndex].roi >= 1 ? '#17a673' : '#e2574c'), borderRadius: [0, 6, 6, 0] },
      markLine: {
        symbol: 'none',
        silent: true,
        data: [{ xAxis: 1 }],
        lineStyle: { color: '#23262b', type: 'dashed', width: 1 },
        label: { show: true, position: 'end', formatter: '盈亏线 1.0', color: '#5b616a', fontSize: 11 },
      },
    }],
  };
});

const anchorOption = computed(() => {
  const list = byAnchor.value.slice(0, 10);
  if (!list.length) return {};
  return {
    tooltip: {
      trigger: 'axis',
      formatter: (ps) => {
        const i = ps[0]?.dataIndex;
        if (i == null) return '';
        const a = list[i];
        return `${a.anchor}<br/>平台：${(a.platforms || '').split(',').map((x) => plat(x)).join('、') || '--'}<br/>花费：${fmtMoney(a.spend)}<br/>ROI：${a.roi ?? '--'}`;
      },
    },
    legend: { bottom: 0, data: ['花费', 'ROI'] },
    grid: { left: 80, right: 50, bottom: 36, top: 20 },
    xAxis: { type: 'value' },
    yAxis: { type: 'category', inverse: true, data: list.map((a) => a.anchor) },
    series: [
      { name: '花费', type: 'bar', data: list.map((a) => a.spend), itemStyle: { color: C.lead }, barMaxWidth: 18 },
      { name: 'ROI', type: 'line', data: list.map((a) => a.roi ?? 0), itemStyle: { color: C.roi } },
    ],
  };
});

async function load() {
  data.value = await anaRoi(params.value);
}
function toPlan(p) { planSheetRef.value && planSheetRef.value.add(p); }

onMounted(load);
</script>

<style scoped>
.chart-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 14px; }
@media (max-width: 1100px) { .chart-grid { grid-template-columns: 1fr; } }
.danger { color: #e2574c; font-weight: 600; }
.gap-card { cursor: pointer; }
.gap-card:hover { box-shadow: 0 2px 10px rgba(93, 58, 142, 0.18); }
.gap-note { margin-top: 10px; color: #888; font-size: 12px; }
</style>