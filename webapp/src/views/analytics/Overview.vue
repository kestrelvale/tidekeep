<template>
  <div>
    <PageHeader :title="'运营总览'" />
    <!-- 顶部筛选栏 -->
    <div class="page-card" style="margin-bottom: 14px">
      <div class="filter-bar" style="margin: 0; flex-wrap: wrap">
        <el-date-picker v-model="range" type="daterange" value-format="YYYY-MM-DD" :clearable="false" @change="onFilterChange" />
        <el-select v-model="platform" placeholder="平台" clearable style="width: 130px" @change="onFilterChange">
          <el-option v-for="p in PLATFORM_OPTIONS" :key="p" :label="plat(p)" :value="p" />
        </el-select>
        <el-radio-group v-model="granularity" size="small" @change="loadTrend">
          <el-radio-button value="day">日</el-radio-button>
          <el-radio-button value="week">周</el-radio-button>
          <el-radio-button value="month">月</el-radio-button>
        </el-radio-group>
        <el-button type="primary" @click="refresh('manual')">刷新</el-button>
        <div class="refresh-indicator">
          <span>自动刷新: {{ autoLabel }}</span>
          <el-switch v-model="autoRefresh" size="small" @change="onAutoToggle" />
          <span v-if="autoRefreshOn" class="last-refresh">上次 {{ lastRefreshTime }}</span>
        </div>
      </div>
    </div>

    <!-- 核心结论 AI 摘要 -->
    <AISummary :params="summaryParams" :fingerprint="fp" />

    <!-- 核心指标卡 -->
    <div class="metric-cards">
      <el-tooltip v-for="c in cards" :key="c.key" :content="c.desc" placement="top" effect="dark" :disabled="!c.desc">
        <div class="metric-card" :class="{ clickable: !!c.to }" @click="onCardClick(c)">
          <div class="label">{{ c.label }}</div>
          <div class="value" :class="{ hasnote: c.note }">{{ fmtCard(c, k) }}</div>
          <div class="sub" v-if="c.sub !== undefined">{{ c.sub(c, k) }}</div>
          <div class="note" v-if="c.note">{{ c.note }}<el-icon v-if="c.to" class="go-icon"><ArrowRight /></el-icon></div>
        </div>
      </el-tooltip>
    </div>

    <!-- 图表区 -->
    <div class="chart-grid">
      <!-- 1 获客漏斗 -->
      <ChartBlock title="获客漏斗" chart-id="funnel" :params="params" :fingerprint="fp" @to-plan="toPlan">
        <template #extra><el-tag size="small" effect="plain">曝光→观看→互动→组件点击→留资</el-tag></template>
        <EChart :option="funnelOption" style="height: 260px" />
      </ChartBlock>

      <!-- 2 留资/花费/单客成本 趋势 -->
      <ChartBlock title="留资 · 花费 · 单客成本 趋势" chart-id="trend" :params="params" :fingerprint="fp" @to-plan="toPlan">
        <div ref="trendChartRef" style="width: 100%; height: 300px"></div>
      </ChartBlock>

      <!-- 3 平台对比 -->
      <ChartBlock title="平台对比" chart-id="platform" :params="params" :fingerprint="fp" @to-plan="toPlan">
        <EChart :option="platformOption" style="height: 260px" />
      </ChartBlock>

      <!-- 4 近14日留资趋势 -->
      <ChartBlock title="近14日留资趋势" chart-id="recent" :params="params" :fingerprint="fp" @to-plan="toPlan">
        <div ref="recentChartRef" style="width: 100%; height: 280px"></div>
      </ChartBlock>

      <!-- 5 周度对比 -->
      <ChartBlock title="周度对比" chart-id="week" :params="params" :fingerprint="fp" @to-plan="toPlan">
        <EChart :option="weekOption" style="height: 260px" />
      </ChartBlock>

      <!-- 6 主播能力看板 -->
      <ChartBlock title="主播能力看板" chart-id="anchor" :params="params" :fingerprint="fp" @to-plan="toPlan">
        <EChart :option="anchorOption" style="height: 230px" />
        <el-table v-if="anchorData.length" :data="anchorData" size="small" border style="margin-top:10px">
          <el-table-column prop="anchor" label="主播" width="86" fixed />
          <el-table-column label="场次"><template #default="{ row }">{{ row.sessions ?? '--' }}</template></el-table-column>
          <el-table-column label="场均时长"><template #default="{ row }">{{ row.avg_duration_min != null ? row.avg_duration_min + '分' : '--' }}</template></el-table-column>
          <el-table-column label="场均留资"><template #default="{ row }"><b>{{ row.avg_lead_per_session != null ? row.avg_lead_per_session : '--' }}</b></template></el-table-column>
          <el-table-column label="评论转留资"><template #default="{ row }">{{ row.comment_to_lead_rate != null ? row.comment_to_lead_rate + '%' : '--' }}</template></el-table-column>
        </el-table>
        <div v-if="anchorData.length" class="an-ins-box">
          <div v-for="x in anchorData" :key="x.anchor" class="an-ins">· <b>{{ x.anchor }}</b>：{{ x.insight }}</div>
        </div>
      </ChartBlock>

      <!-- 7 评论互动分析 -->
      <ChartBlock title="评论互动分析" chart-id="comment" :params="params" :fingerprint="fp" @to-plan="toPlan">
        <EChart :option="commentAnchorOption" style="height: 230px" />
        <el-table v-if="comment.sessionRows.length" :data="comment.sessionRows" size="small" border style="margin-top:10px" :max-height="260">
          <el-table-column prop="title" label="主题" min-width="130" show-overflow-tooltip />
          <el-table-column prop="anchor" label="主播" width="80" />
          <el-table-column label="平台" width="74"><template #default="{ row }">{{ pname(row.platform) }}</template></el-table-column>
          <el-table-column label="评论数" width="76"><template #default="{ row }">{{ row.comment_count ?? '--' }}</template></el-table-column>
          <el-table-column label="评论人数" width="82"><template #default="{ row }">{{ row.comment_users ?? '--' }}</template></el-table-column>
          <el-table-column label="互动次数" width="88"><template #default="{ row }"><b>{{ row.interact_count ?? '--' }}</b></template></el-table-column>
          <el-table-column label="互动率"><template #default="{ row }">{{ row.interact_rate != null ? row.interact_rate + '%' : '--' }}</template></el-table-column>
          <el-table-column label="评论转留资"><template #default="{ row }">{{ row.comment_to_lead_rate != null ? row.comment_to_lead_rate + '%' : '--' }}</template></el-table-column>
        </el-table>
        <el-table v-if="comment.byAnchor.length" :data="comment.byAnchor" size="small" border style="margin-top:10px">
          <el-table-column prop="anchor" label="主播" width="86" fixed />
          <el-table-column label="场次"><template #default="{ row }">{{ row.sessions }}</template></el-table-column>
          <el-table-column label="评论总数"><template #default="{ row }">{{ row.comment_count }}</template></el-table-column>
          <el-table-column label="互动总和"><template #default="{ row }">{{ row.interact_count }}</template></el-table-column>
          <el-table-column label="场均互动"><template #default="{ row }"><b>{{ row.avg_interact_per_session ?? '--' }}</b></template></el-table-column>
          <el-table-column label="评论转留资"><template #default="{ row }">{{ row.comment_to_lead_rate != null ? row.comment_to_lead_rate + '%' : '--' }}</template></el-table-column>
        </el-table>
        <div v-if="comment.byAnchor.length" class="an-ins-box">
          <div v-for="(x, i) in comment.byAnchor" :key="x.anchor" class="an-ins">· <b>{{ i + 1 }}.{{ x.anchor }}</b>：{{ x.insight }}</div>
          <div class="an-ins" style="color:#b0882a;margin-top:6px">大盘：场均评论 {{ comment.norms.avg_comment_per_session }} 条 · 场均互动 {{ comment.norms.avg_interact_per_session }} 次 · 平均评论转留资 {{ comment.norms.avg_comment_to_lead }}%（{{ comment.norms.suggestion }}）</div>
        </div>
        <el-empty v-if="!comment.sessionRows.length" description="区间内暂无评论/互动数据" :image-size="60" />
      </ChartBlock>

      <!-- 7 时段分布热力图 -->
      <ChartBlock title="时段分布热力图" chart-id="timeslot" :params="params" :fingerprint="fp" @to-plan="toPlan">
        <EChart :option="timeslotOption" style="height: 280px" />
      </ChartBlock>

      <!-- 8 转化分析 -->
      <ChartBlock title="转化分析" chart-id="convert" :params="params" :fingerprint="fp" @to-plan="toPlan">
        <EChart :option="convertOption" style="height: 260px" />
      </ChartBlock>

      <!-- 9 趋势预估（折叠进运营总览，占全宽独立行，避免右侧留空） -->
      <div class="span-full">
        <ChartBlock title="趋势预估（未来 7 日）" chart-id="forecast" :params="params" :fingerprint="fp" @to-plan="toPlan">
          <template #extra>
            <el-tag v-if="fc.insufficient > 0" size="small" type="warning">样本不足（&lt;7 日），暂不预估</el-tag>
            <el-tag v-else size="small" effect="plain" style="margin-left:6px">置信度 {{ fc.confidence }} · {{ fc.sampleCount }} 日</el-tag>
          </template>
          <EChart :option="forecastOption" style="height: 300px" />
          <div v-if="fc.suggestions && fc.suggestions.length" style="margin-top:10px">
            <div v-for="(s, i) in fc.suggestions" :key="i" class="fc-sug">· {{ s }}</div>
          </div>
          <div v-if="fc.disclaimer" class="fc-disc">{{ fc.disclaimer }}</div>
        </ChartBlock>
      </div>
    </div>

    <!-- 底部投流计划单 -->
    <div style="margin-top: 14px">
      <PlanSheet ref="planSheetRef" />
    </div>
  </div>
</template>

<script setup>
import { ref, onMounted, onBeforeUnmount, computed } from 'vue';
import { useRouter, useRoute } from 'vue-router';
import * as echarts from 'echarts';
import { ArrowRight } from '@element-plus/icons-vue';
import PageHeader from '../../components/PageHeader.vue';
import { anaOverview, anaTimeslot, anaAnchor, anaComment, leadsTrend, anaLeads, anaForecast, lastCollect } from '../../api';
import { plat, PLATFORM_OPTIONS } from '../../utils/plat';
import ChartBlock from './components/ChartBlock.vue';
import AISummary from './components/AISummary.vue';
import PlanSheet from './components/PlanSheet.vue';
import EChart from './components/EChart.vue';

// ---- 筛选状态 ----
const router = useRouter();
const route = useRoute();
const range = ref(toDateRange(route.query.dateFrom, route.query.dateTo, [dateOffset(-6), dateOffset(0)]));
const platform = ref(['', undefined, 'null', 'undefined'].includes(route.query.platform) ? '' : (route.query.platform || ''));
const granularity = ref('day');

// ---- 自动刷新状态 ----
const autoRefresh = ref(true);
const autoRefreshOn = ref(true);
const autoGapMs = 60000;
const lastRefreshTime = ref('');
const autoLabel = computed(() => `${Math.round(autoGapMs / 1000)}s/次`);
let refreshTimer = null;
let isInteracting = false;

// ---- 数据 ----
const data = ref({ kpis: {}, funnel: [], byPlatform: [] });
const k = computed(() => data.value.kpis || {});
const fp = ref('');
const trendChartRef = ref(null);
const recentChartRef = ref(null);
const planSheetRef = ref(null);
let trendChart = null, recentChart = null;

const params = computed(() => ({ dateFrom: range.value?.[0], dateTo: range.value?.[1], platform: platform.value || undefined }));
const summaryParams = computed(() => ({ dateFrom: range.value?.[0], dateTo: range.value?.[1], platform: platform.value || undefined }));

// ---- 主题色 ----
const C = { douyin: '#e5484d', shipinha: '#0d9488', spend: '#f0a34a', lead: '#0e6e7e', cpl: '#67c23a' };

function fmt(n) { return n == null ? '--' : Number(n).toLocaleString(); }
function fmtMoney(n) { return n == null ? '--' : (Number(n) >= 10000 ? (Number(n) / 10000).toFixed(1) + 'w' : '¥' + Number(n).toLocaleString()); }
function pctN(v) { return v == null ? '--' : (v * 100).toFixed(2) + '%'; }
function g(x) { return x == null ? '--' : (x >= 0 ? '+' : '') + (x * 100).toFixed(1) + '%'; }

// 指标卡配置：key/label + 取数口径小字说明 + tooltip 详情
const cards = [
  { key: 'exposure', label: '曝光数', to: '/analytics/live', desc: '所选平台+时间区间内，所有直播场次的曝光人次合计；点击跳转「直播多维」查看各场次', note: '各场次曝光人次合计', v: (k2) => fmt(k2.exposure), sub: (c, k2) => '环比 ' + g(k2.growth?.exposure) },
  { key: 'watch', label: '观看数', to: '/analytics/live', desc: '区间内各场次观看人数合计（直播观众人数）；点击跳转「直播多维」查看各场次', note: '各场次观看人数合计', v: (k2) => fmt(k2.watch), sub: (c, k2) => '场次 ' + (k2.sessions ?? 0) },
  { key: 'lead_count', label: '留资', to: '/leads/ledger', desc: '区间内线索总量（按「留资时间」计入所选周期，与线索台账口径一致）；点击跳转「线索台账」查看明细', note: '直播留资线索合计', v: (k2) => fmt(k2.lead_count), sub: (c, k2) => '环比 ' + g(k2.growth?.lead_count) },
  { key: 'cpl', label: '单客成本', desc: '总消耗 ÷ 留资数（单条线索获客成本）', note: '总消耗 ÷ 留资', v: (k2) => fmtMoney(k2.cpl) },
  { key: 'fans', label: '新增粉丝', desc: '区间内各场次新增粉丝数合计', note: '各场次新增粉丝合计', v: (k2) => fmt(k2.fans) },
  { key: 'conversion_rate', label: '线索转化率', desc: '留资 ÷ 观看人数 ×100%', note: '留资 ÷ 观看 ×100%', v: (k2) => pctN(k2.conversion_rate) },
  { key: 'spend', label: '总消耗', desc: '区间内投放消耗合计（直播间消耗优先，采集缺失用花费记录兜底）', note: '各场次投放消耗合计', v: (k2) => fmtMoney(k2.spend), sub: (c, k2) => '环比 ' + g(k2.growth?.spend) },
  { key: 'roi', label: 'ROI', desc: '留资数 ÷ 消耗（加权口径）', note: '留资 ÷ 消耗', v: (k2) => (k2.roi ?? '--') },
];
function fmtCard(c, k2) { return c.v(k2); }
function dateOffset(n) { const d = new Date(); d.setDate(d.getDate() + n); return d.toISOString().slice(0, 10); }
// 从路由 query 还原日期区间（供卡片跳转打开同口径时使用；非法/缺失则回退默认区间）
function toDateRange(f, t, def) {
  if (f && t && /^\d{4}-\d{2}-\d{2}$/.test(f) && /^\d{4}-\d{2}-\d{2}$/.test(t) && f <= t) return [f, t];
  return def;
}
// 指标卡点击跳转：曝光/观看 → 直播多维；留资 → 线索台账（透传当前周期/平台筛选）
function onCardClick(c) {
  if (!c.to || !route.name) return;
  const q = { dateFrom: range.value?.[0], dateTo: range.value?.[1] };
  if (platform.value) q.platform = platform.value;
  router.push({ path: c.to, query: q });
}
function weekLabel(s) { const d = new Date(s + 'T00:00:00'); const day = (d.getDay() + 6) % 7; d.setDate(d.getDate() - day); return d.toISOString().slice(0, 10); }
function monthLabel(s) { return s.slice(0, 7); }
function pname(p) { return p === 'DOUYIN' ? '抖音' : p === 'SHIPINHAO' ? '视频号' : p === 'XIAOHONGSHU' ? '小红书' : p || '--'; }

// ---- 漏斗 option ----
const funnelOption = computed(() => {
  const f = data.value.funnel || [];
  if (!f.length) return {};
  return {
    tooltip: { trigger: 'item', formatter: '{b}: {c}' },
    series: [{
      type: 'funnel', left: '8%', top: 10, bottom: 10, width: '84%',
      min: 0, max: Math.max(...f.map((x) => x.value || 0), 1), minSize: '20%', maxSize: '100%',
      sort: 'none', gap: 2,
      label: { formatter: '{b}\n{c}', position: 'inside' },
      data: f.map((x) => ({ name: x.name, value: x.value, rate: x.rate })),
    }],
  };
});

// ---- 平台对比 option ----
const platformOption = computed(() => {
  const bp = data.value.byPlatform || [];
  if (!bp.length) return {};
  const names = bp.map((b) => pname(b.platform));
  const leads = bp.map((b) => b.lead_count);
  const cpls = bp.map((b) => b.cpl ?? 0);
  return {
    tooltip: { trigger: 'axis' },
    legend: { bottom: 0, data: ['留资', '单客成本'] },
    grid: { left: 50, right: 50, bottom: 40, top: 20 },
    xAxis: { type: 'category', data: names },
    yAxis: [
      { type: 'value', name: '留资' }, { type: 'value', name: '单客成本', splitLine: { show: false } },
    ],
    series: [
      { name: '留资', type: 'bar', data: leads, itemStyle: { color: C.lead }, barMaxWidth: 40 },
      { name: '单客成本', type: 'line', smooth: true, yAxisIndex: 1, data: cpls, itemStyle: { color: C.cpl } },
    ],
  };
});

// ---- 周度对比 option ----
const weekOption = computed(() => {
  const bp = data.value.byPlatform || [];
  if (!bp.length) return {};
  return {
    tooltip: { trigger: 'axis' },
    legend: { bottom: 0 },
    grid: { left: 50, right: 30, bottom: 40, top: 20 },
    xAxis: { type: 'category', data: bp.map((b) => pname(b.platform)) },
    yAxis: [{ type: 'value' }],
    series: [
      { name: '本期留资', type: 'bar', data: bp.map((b) => b.lead_count), itemStyle: { color: C.lead }, barMaxWidth: 30 },
      { name: '环比增长%', type: 'line', smooth: true, data: bp.map((b) => (b.growth?.lead_count ?? 0) * 100), itemStyle: { color: '#f56c6c' } },
    ],
  };
});

// ---- 主播 option ----
const anchorOption = ref({});
const anchorData = ref([]);
async function loadAnchors() {
  const r = await anaAnchor(params.value);
  const list = r.anchors || [];
  anchorData.value = list;
  const top = list.slice(0, 10);
  anchorOption.value = {
    tooltip: { trigger: 'axis' },
    legend: { bottom: 0, data: ['场均留资', '评论转留资%'] },
    grid: { left: 120, right: 60, bottom: 36, top: 20 },
    xAxis: { type: 'value' },
    yAxis: { type: 'category', inverse: true, data: top.map((a) => a.anchor) },
    series: [
      { name: '场均留资', type: 'bar', data: top.map((a) => a.avg_lead_per_session ?? 0), itemStyle: { color: C.lead }, barMaxWidth: 16 },
      { name: '评论转留资%', type: 'line', data: top.map((a) => a.comment_to_lead_rate ?? 0), itemStyle: { color: C.cpl } },
    ],
  };
}

// ---- 评论互动分析 ----
const comment = ref({ sessionRows: [], byAnchor: [], norms: {} });
const commentAnchorOption = ref({});
async function loadComment() {
  const r = await anaComment(params.value);
  const byAnchor = r.byAnchor || [];
  const sessionRows = r.bySession || [];
  comment.value = { sessionRows, byAnchor, norms: r.norms || {} };
  const top = byAnchor.slice(0, 10);
  commentAnchorOption.value = {
    tooltip: { trigger: 'axis' },
    legend: { bottom: 0, data: ['场均互动', '场均评论'] },
    grid: { left: 110, right: 40, bottom: 36, top: 20 },
    xAxis: { type: 'value' },
    yAxis: { type: 'category', inverse: true, data: top.map((a) => a.anchor) },
    series: [
      { name: '场均互动', type: 'bar', data: top.map((a) => a.avg_interact_per_session ?? 0), itemStyle: { color: '#0e6e7e' }, barMaxWidth: 16 },
      { name: '场均评论', type: 'bar', data: top.map((a) => a.avg_comment_per_session ?? 0), itemStyle: { color: '#0d9488' }, barMaxWidth: 16 },
    ],
  };
}

// ---- 时段热力图 option ----
const timeslotOption = ref({});
async function loadTimeslot() {
  const r = await anaTimeslot(params.value);
  const hours = r.hours || [];
  const max = Math.max(...hours.map((x) => x.lead_count), 1);
  timeslotOption.value = {
    tooltip: { formatter: (p) => `${p.value[0]} 时: 留资 ${p.value[2]}` },
    grid: { left: 40, right: 20, top: 20, bottom: 40 },
    xAxis: { type: 'category', data: hours.map((x) => `${x.hour}时`), axisLabel: { interval: 1 } },
    yAxis: { type: 'category', data: ['留资'] },
    visualMap: { min: 0, max, dimension: 2, inRange: { color: ['#F1EBFA', '#0e6e7e'] }, show: false },
    series: [{ type: 'heatmap', data: hours.map((x) => [x.hour, 0, x.lead_count]) }],
  };
}

// ---- 转化 option ----
const convertOption = ref({});
const fc = ref({ trend: [], forecast: [], confidence: '', sampleCount: 0, insufficient: 0, suggestions: [], disclaimer: '' });
const forecastOption = ref({});

// 未来7日预估区间
async function loadForecast() {
  const r = await anaForecast(params.value);
  fc.value = r;
  const hist = r.trend || [];
  const pred = r.forecast || [];
  const histX = hist.map((h) => h.snapshot_date.slice(5));
  const allX = [...histX, ...pred.map((p) => p.date.slice(5))];
  const start = histX.length;
  const lows = [...hist.map(() => null), ...pred.map((p) => p.low)];
  const highs = [...hist.map(() => null), ...pred.map((p) => p.high)];
  const mids = [...hist.map((h) => h.lead_count), ...pred.map((p) => p.mid)];
  forecastOption.value = {
    tooltip: { trigger: 'axis' },
    legend: { bottom: 0, data: ['实际留资', '预计中值'] },
    grid: { left: 50, right: 30, bottom: 36, top: 20 },
    xAxis: { type: 'category', data: allX, axisLabel: { interval: 'auto', color: '#888' } },
    yAxis: { type: 'value', axisLabel: { color: '#888' } },
    series: [
      { name: '预测区间', type: 'line', stack: 'fc', symbol: 'none', lineStyle: { opacity: 0 }, data: highs },
      { name: '预测区间', type: 'line', stack: 'fc', symbol: 'none', lineStyle: { opacity: 0 }, areaStyle: { color: '#EDE6F5' }, data: lows, tooltip: { show: false } },
      { name: '实际留资', type: 'line', smooth: true, symbolSize: 5, data: mids.slice(0, start).concat([null]), itemStyle: { color: '#0e6e7e' } },
      { name: '预计中值', type: 'line', smooth: true, data: [...Array(start).fill(null), ...pred.map((p) => p.mid)], itemStyle: { color: '#ff7a59' }, lineStyle: { type: 'dashed' } },
    ],
  };
}
async function loadConvert() {
  const r = await anaLeads({ ...params.value, includeDetail: 'true' });
  const sources = r.bySource || [];
  convertOption.value = {
    tooltip: { trigger: 'item', formatter: '{b}: {c} ({d}%)' },
    legend: { bottom: 0, type: 'scroll' },
    series: [{
      type: 'pie', radius: ['40%', '68%'], center: ['50%', '44%'],
      avoidLabelOverlap: true, label: { show: true, formatter: '{b}\n{c}条' },
      data: sources.map((s) => ({ name: s.source, value: s.lead_count })),
    }],
  };
}

// ---- 趋势 ----
async function loadTrend() {
  if (!range.value || range.value.length !== 2) return;
  const resp = await leadsTrend(params.value);
  const daily = resp.daily || [];
  let categories = [], leadVals = [], spendVals = [];
  if (granularity.value === 'day') {
    categories = daily.map((d) => d.label); leadVals = daily.map((d) => d.lead); spendVals = daily.map((d) => d.spend);
  } else {
    const keyFn = granularity.value === 'week' ? weekLabel : monthLabel;
    const buckets = new Map();
    for (const d of daily) { const kk = keyFn(d.label); if (!buckets.has(kk)) buckets.set(kk, { lead: 0, spend: 0 }); buckets.get(kk).lead += d.lead; buckets.get(kk).spend += d.spend; }
    const sorted = Array.from(buckets.entries()).sort((a, b) => (a[0] < b[0] ? -1 : 1));
    categories = sorted.map((x) => x[0]); leadVals = sorted.map((x) => x[1].lead); spendVals = sorted.map((x) => x[1].spend);
  }
  const cplVals = leadVals.map((l, i) => (l ? +(spendVals[i] / l).toFixed(2) : null));
  const opt = {
    tooltip: { trigger: 'axis', axisPointer: { type: 'shadow' } },
    legend: { data: ['留资', '花费', '单客成本'], bottom: 0 },
    grid: { left: 60, right: 96, bottom: 36, top: 12 },
    xAxis: { type: 'category', data: categories, boundaryGap: true, axisLabel: { color: '#666' } },
    yAxis: [
      { type: 'value', name: '留资', axisLabel: { color: '#888' } },
      { type: 'value', name: '花费(¥)', splitLine: { show: false }, axisLabel: { color: '#888' } },
      { type: 'value', name: '单客成本(¥)', splitLine: { show: false }, offset: 52, axisLabel: { color: '#888' } },
    ],
    series: [
      { name: '留资', type: 'line', smooth: true, data: leadVals, yAxisIndex: 0, itemStyle: { color: C.lead } },
      { name: '花费', type: 'bar', data: spendVals, yAxisIndex: 1, itemStyle: { color: C.spend }, barMaxWidth: 22 },
      { name: '单客成本', type: 'line', smooth: true, data: cplVals, yAxisIndex: 2, itemStyle: { color: C.cpl } },
    ],
  };
  if (trendChart) trendChart.setOption(opt, true);
}

// ---- 近14日趋势 ----
async function loadRecent() {
  const end = range.value?.[1] || dateOffset(0);
  const start = dateOffset(-13);
  const r = await leadsTrend({ dateFrom: start, dateTo: end, platform: platform.value || undefined });
  const daily = r.daily || [];
  const labels = daily.map((d) => d.label);
  const leads = daily.map((d) => d.lead);
  let cum = 0; const cumVals = leads.map((l) => (cum += l));
  if (recentChart) recentChart.setOption({
    tooltip: { trigger: 'axis' },
    legend: { bottom: 0, data: ['留资', '累计'] },
    grid: { left: 50, right: 50, bottom: 36, top: 12 },
    xAxis: { type: 'category', data: labels, axisLabel: { interval: 'auto' } },
    yAxis: [{ type: 'value' }],
    series: [
      { name: '留资', type: 'bar', data: leads, itemStyle: { color: C.lead }, barMaxWidth: 22 },
      { name: '累计', type: 'line', smooth: true, data: cumVals, itemStyle: { color: '#f0a34a' } },
    ],
  }, true);
}

// ---- 主加载 ----
async function loadAll() {
  data.value = await anaOverview(params.value);
  await Promise.all([loadTrend(), loadRecent(), loadAnchors(), loadComment(), loadTimeslot(), loadConvert(), loadForecast()]);
  fp.value = JSON.stringify([params.value, data.value.kpis]);
  lastRefreshTime.value = new Date().toLocaleTimeString('zh-CN', { hour12: false });
  requestAnimationFrame(() => { trendChart && trendChart.resize(); recentChart && recentChart.resize(); });
}

function onFilterChange() { refresh('filter'); }

// ---- 自动刷新 ----
let collectTimer2 = null;
let lastCollectTs2 = '';
function scheduleAuto() {
  if (refreshTimer) clearInterval(refreshTimer);
  if (collectTimer2) clearInterval(collectTimer2);
  if (!autoRefreshOn || !autoRefresh.value) return;
  refreshTimer = setInterval(() => {
    if (document.hidden || isInteracting) return;
    refresh('auto');
  }, autoGapMs);
  // 采集完成即时联动：15s 探测 last_collect_done_at，发现新批次立即刷新
  collectTimer2 = setInterval(async () => {
    if (document.hidden || isInteracting) return;
    try {
      const d = await lastCollect();
      const ts = d?.last_collect_done_at || '';
      if (ts && ts !== lastCollectTs2) { lastCollectTs2 = ts; refresh('auto'); }
    } catch { /* ignore */ }
  }, 15000);
}
function refresh(kind) {
  if (kind === 'manual' || kind === 'filter' || kind === 'auto') {
    loadAll().catch(() => {});
  }
}
function onAutoToggle() {
  autoRefreshOn.value = autoRefresh.value;
  if (autoRefreshOn.value) { loadAll().catch(() => {}); }
  scheduleAuto();
}

function toPlan(p) { planSheetRef.value && planSheetRef.value.add(p); }

// ---- 交互防打断 ----
function onPointerActive() { isInteracting = true; clearTimeout(window.__aiIdle); window.__aiIdle = setTimeout(() => { isInteracting = false; }, 1500); }

onMounted(() => {
  if (trendChartRef.value) trendChart = echarts.init(trendChartRef.value);
  if (recentChartRef.value) recentChart = echarts.init(recentChartRef.value);
  scheduleAuto();
  // 预取当前采集完成时间戳作为基线，避免首次 15s 探测误触发无谓刷新
  lastCollect().then((d) => { lastCollectTs2 = d?.last_collect_done_at || ''; }).catch(() => { lastCollectTs2 = ''; });
  loadAll().catch(() => {});
  document.addEventListener('pointermove', onPointerActive);
});
onBeforeUnmount(() => {
  if (refreshTimer) clearInterval(refreshTimer);
  if (collectTimer2) clearInterval(collectTimer2);
  document.removeEventListener('pointermove', onPointerActive);
  if (trendChart) { trendChart.dispose(); trendChart = null; }
  if (recentChart) { recentChart.dispose(); recentChart = null; }
});
</script>

<style scoped>
.chart-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 14px;
  margin-top: 14px;
}
/* 本页指标卡固定 4 列：8 卡 2 行正好满格，避免 auto-fit 大屏变 6 列留空缺 */
.metric-cards { grid-template-columns: repeat(4, 1fr); }
.metric-card .note { margin-top: 2px; font-size: .68rem; color: var(--ink-3); line-height: 1.4; }
.metric-card.clickable { cursor: pointer; }
.metric-card.clickable:hover { border-color: var(--brand); box-shadow: 0 2px 10px rgba(93, 58, 142, .12); }
.metric-card.clickable .label::after { content: ' ›'; color: var(--brand); }
.go-icon { vertical-align: -1px; margin-left: 2px; color: var(--brand); }
/* 趋势预估占满整行 */
.span-full { grid-column: 1 / -1; }
@media (max-width: 1100px) { .chart-grid { grid-template-columns: 1fr; } .metric-cards { grid-template-columns: repeat(2, 1fr); } }
.filter-bar { display: flex; align-items: center; gap: 10px; }
.fc-sug { font-size: .82rem; color: var(--ink-2); line-height: 1.7; }
.fc-disc { margin-top: 8px; font-size: .72rem; color: #b0882a; }
.an-ins-box { margin-top: 12px; background: #FAFAFC; border: 1px solid #EBEEF5; border-radius: 6px; padding: 10px 12px; }
.an-ins { font-size: .78rem; color: #555; line-height: 1.9; }
.an-ins b { color: #303133; }
.refresh-indicator { display: flex; align-items: center; gap: 6px; margin-left: auto; font-size: 12px; color: var(--ink-3); }
.last-refresh { color: #999; }
</style>