<template>
  <div>
    <PageHeader :title="'采集原始数据 · 梳理'" />

    <!-- 状态卡：按插页类型展示 -->
    <div class="metric-cards" style="margin-bottom: 14px">
      <div class="metric-card"><div class="label">直播原始·抖音</div><div class="value">{{ st.sessions?.byPlatform?.DOUYIN ?? '--' }}</div><div class="sub">已挂接 {{ st.sessions?.matched ?? 0 }} · 未挂接 {{ st.sessions?.unmatched ?? 0 }}</div></div>
      <div class="metric-card"><div class="label">直播原始·视频号</div><div class="value">{{ st.sessions?.byPlatform?.SHIPINHAO ?? '--' }}</div><div class="sub">回填 {{ st.sessions?.backfill ?? 0 }}</div></div>
      <div class="metric-card"><div class="label">线索台账原始</div><div class="value">{{ st.leads?.current ?? '--' }}</div><div class="sub">当前有效 · 全量 {{ st.leads?.total ?? 0 }} / 回填 {{ st.leads?.backfill ?? 0 }}</div></div>
      <div class="metric-card" style="border-color: var(--brand-color-translucent, #e2d9f3)">
        <div class="label">采集异常</div>
        <div class="value" :style="{ color: (st.anomalies?.openMismatch ?? 0) > 0 ? '#f56c6c' : '#0e6e7e' }">{{ st.anomalies?.open ?? 0 }}</div>
        <div class="sub">待处理 {{ st.anomalies?.open ?? 0 }} · 平台错分 {{ st.anomalies?.openMismatch ?? 0 }}</div>
      </div>
    </div>

    <div class="page-card">
      <el-tabs v-model="activeName" @tab-change="onTabChange">
        <!-- 直播插页：按平台生成，抖音/视频号为固定项，未来新直播平台自动追加 -->
        <el-tab-pane
          v-for="pane in sessionPanes"
          :key="'sess-' + pane.platform"
          :label="pane.label"
          :name="'sess-' + pane.platform"
        >
          <div class="filter-bar" style="margin: 0 0 12px">
            <el-input v-model="pane.keyword" placeholder="账号 / 顾问 搜索" clearable style="width: 200px" @keyup.enter="loadSessions(pane)" />
            <el-date-picker v-model="pane.range" type="daterange" value-format="YYYY-MM-DD" @change="loadSessions(pane)" style="width: 260px" />
            <el-checkbox v-model="pane.onlyUnmatched" @change="loadSessions(pane)">仅未挂接</el-checkbox>
            <el-checkbox v-model="pane.onlyBackfill" @change="loadSessions(pane)">仅回填</el-checkbox>
            <el-button type="primary" @click="loadSessions(pane)">查询</el-button>
          </div>
          <el-table :data="pane.list" size="default" @expand-change="onExpand">
            <el-table-column type="expand">
              <template #default="{ row }">
                <div class="raw-block">
                  <b>解析字段（raw_payload）</b>
                  <div class="kv-grid">
                    <template v-for="(v, key) in row.raw_payload" :key="key">
                      <div class="kv-label">{{ key }}</div><div class="kv-value">{{ fmtCell(v) }}</div>
                    </template>
                  </div>
                  <template v-if="row.raw_text">
                    <b style="margin-top: 10px; display: block">原始文本（raw_text）</b>
                    <pre class="raw-pre">{{ row.raw_text }}</pre>
                  </template>
                </div>
              </template>
            </el-table-column>
            <el-table-column label="平台" width="90"><template #default="{ row }"><el-tag size="small" effect="plain">{{ plat(row.platform) }}</el-tag></template></el-table-column>
            <el-table-column label="开播时间" width="150"><template #default="{ row }">{{ fmt(row.session_start_at || row.snapshot_date) }}</template></el-table-column>
            <el-table-column label="账号/标题" min-width="150"><template #default="{ row }">{{ row.live_title || '--' }}</template></el-table-column>
            <el-table-column label="顾问" width="110"><template #default="{ row }">{{ row.advisor_name || '--' }}</template></el-table-column>
            <el-table-column label="采集时长" width="100"><template #default="{ row }">{{ row.run_duration_ms ? dur(row.run_duration_ms) : '--' }}</template></el-table-column>
            <el-table-column label="挂接" width="90">
              <template #default="{ row }"><el-tag size="small" :type="row.match_session_id ? 'success' : 'warning'">{{ row.match_session_id ? '已挂接' : '未挂接' }}</el-tag></template>
            </el-table-column>
            <el-table-column label="回填" width="80"><template #default="{ row }">{{ row.is_backfill ? '是' : '实时' }}</template></el-table-column>
            <el-table-column label="采集批" width="110"><template #default="{ row }">{{ row.run_id || '--' }}</template></el-table-column>
          </el-table>
          <el-pagination v-model:current-page="pane.page" :page-size="fsize" :total="pane.total" layout="total, prev, pager, next" @current-change="loadSessions(pane)" />
        </el-tab-pane>

        <!-- 线索台账插页 -->
        <el-tab-pane label="线索台账原始数据" name="leads">
          <div class="filter-bar" style="margin: 0 0 12px">
            <el-select v-model="fl.platform" placeholder="平台" clearable style="width: 130px" @change="loadLeads">
              <el-option v-for="p in PLATFORM_OPTIONS" :key="p" :label="plat(p)" :value="p" />
            </el-select>
            <el-input v-model="fl.keyword" placeholder="姓名 / 手机号 / 线索ID" clearable style="width: 220px" @keyup.enter="loadLeads" />
            <el-checkbox v-model="fl.onlyCurrent" @change="loadLeads">仅最近一次全量</el-checkbox>
            <el-checkbox v-model="fl.onlyBackfill" @change="loadLeads">仅回填</el-checkbox>
            <el-button type="primary" @click="loadLeads">查询</el-button>
          </div>
          <el-table :data="llist" size="default" @expand-change="onExpand">
            <el-table-column type="expand">
              <template #default="{ row }">
                <div class="raw-block">
                  <b>解析字段（raw_payload）</b>
                  <div class="kv-grid">
                    <template v-for="(v, key) in row.raw_payload" :key="key">
                      <div class="kv-label">{{ key }}</div><div class="kv-value">{{ fmtCell(v) }}</div>
                    </template>
                  </div>
                  <template v-if="row.raw_text">
                    <b style="margin-top: 10px; display: block">原始文本（raw_text）</b>
                    <pre class="raw-pre">{{ row.raw_text }}</pre>
                  </template>
                </div>
              </template>
            </el-table-column>
            <el-table-column label="平台" width="90"><template #default="{ row }"><el-tag size="small" effect="plain">{{ plat(row.platform) }}</el-tag></template></el-table-column>
            <el-table-column label="姓名" min-width="110"><template #default="{ row }">{{ row.lead_name || '--' }}</template></el-table-column>
            <el-table-column label="手机号" width="130"><template #default="{ row }">{{ row.phone_normal || '--' }}</template></el-table-column>
            <el-table-column label="留资时间" width="160"><template #default="{ row }">{{ fmt(row.leave_time) }}</template></el-table-column>
            <el-table-column label="采集时长" width="100"><template #default="{ row }">{{ row.run_duration_ms ? dur(row.run_duration_ms) : '--' }}</template></el-table-column>
            <el-table-column label="回填" width="80"><template #default="{ row }">{{ row.is_backfill ? '是' : '实时' }}</template></el-table-column>
            <el-table-column label="采集批" width="120"><template #default="{ row }">{{ row.run_id || '--' }}</template></el-table-column>
          </el-table>
          <el-pagination v-model:current-page="lpage" :page-size="lsize" :total="ltotal" layout="total, prev, pager, next" @current-change="loadLeads" />
        </el-tab-pane>

        <!-- 采集异常插页 -->
        <el-tab-pane label="采集异常" name="anomalies">
          <div class="filter-bar" style="margin: 0 0 12px">
            <el-select v-model="fa.status" placeholder="状态" clearable style="width: 130px" @change="loadAnomalies">
              <el-option v-for="s in ['OPEN','CLOSED','IGNORED']" :key="s" :label="s" :value="s" />
            </el-select>
            <el-select v-model="fa.anomaly_type" placeholder="异常类型" clearable style="width: 180px" @change="loadAnomalies">
              <el-option v-for="s in ['PLATFORM_MISMATCH','PAGE_INCOMPLETE','MISSING_FIELD','COUNT_SHIFT']" :key="s" :label="anomalyLabel(s)" :value="s" />
            </el-select>
            <el-button type="primary" @click="loadAnomalies">查询</el-button>
          </div>
          <el-table :data="alist" size="default">
            <el-table-column label="ID" width="80"><template #default="{ row }">{{ row.id }}</template></el-table-column>
            <el-table-column label="类型" width="160">
              <template #default="{ row }"><el-tag size="small" :type="anomalyTypeTag(row.anomaly_type)">{{ anomalyLabel(row.anomaly_type) }}</el-tag></template>
            </el-table-column>
            <el-table-column label="平台" width="90"><template #default="{ row }">{{ row.platform ? plat(row.platform) : '--' }}</template></el-table-column>
            <el-table-column label="状态" width="90"><template #default="{ row }"><el-tag size="small" effect="plain" :type="row.status==='OPEN'?'danger':'info'">{{ row.status }}</el-tag></template></el-table-column>
            <el-table-column prop="description" label="描述" min-width="240" show-overflow-tooltip />
            <el-table-column label="任务" width="140"><template #default="{ row }">{{ row.task_name || '--' }}</template></el-table-column>
            <el-table-column label="时间" width="160"><template #default="{ row }">{{ fmt(row.created_at) }}</template></el-table-column>
            <el-table-column label="操作" width="160" fixed="right">
              <template #default="{ row }">
                <template v-if="row.status==='OPEN'">
                  <el-button size="small" type="primary" link @click="resolveAnomaly(row, 'CLOSED')">处理完成</el-button>
                  <el-button size="small" type="info" link @click="resolveAnomaly(row, 'IGNORED')">忽略</el-button>
                </template>
                <span v-else style="color: var(--ink-3)">已处理</span>
              </template>
            </el-table-column>
          </el-table>
          <el-pagination v-model:current-page="apage" :page-size="asize" :total="atotal" layout="total, prev, pager, next" @current-change="loadAnomalies" />
        </el-tab-pane>
      </el-tabs>
    </div>
  </div>
</template>

<script setup>
import { ref, reactive, onMounted } from 'vue';
import PageHeader from '../../components/PageHeader.vue';
import { stagingStatus, stagingSessions, stagingLeads, stagingAnomalies, stagingAnomalyResolve } from '../../api';
import { plat, PLATFORM_OPTIONS } from '../../utils/plat';
import { fmtDateTime } from '../../utils/datetime';
import { ElMessage } from 'element-plus';

// 直播平台插页名称映射（新直播平台在 PLATFORM_MAP 出现即自动成为新插页，需在此补标签）
const SESSION_PANE_LABEL = { DOUYIN: '抖音号直播原始数据', SHIPINHAO: '视频号直播原始数据', XIAOHONGSHU: '小红书直播原始数据' };
// 已纳入固定直播插页的平台（新的直播采集平台追加到此处）
const SESSION_PANES_PLATFORMS = ['DOUYIN', 'SHIPINHAO'];
const ANOMALY_LABEL = { PLATFORM_MISMATCH: '平台错分', PAGE_INCOMPLETE: '分页不完整', MISSING_FIELD: '关键字段缺失', COUNT_SHIFT: '数量骤变' };

const activeName = ref('sess-DOUYIN');
const st = ref({ sessions: {}, leads: {}, anomalies: {} });
const fsize = 20;

// 直播插页状态：每平台独立 keyword/range/filters/page/list/total
function makePane(platform) {
  return reactive({
    platform,
    label: SESSION_PANE_LABEL[platform] || plat(platform) + '直播原始数据',
    keyword: '', range: null, onlyUnmatched: false, onlyBackfill: false,
    page: 1, total: 0, list: [],
  });
}
const sessionPanes = SESSION_PANES_PLATFORMS.map(makePane);

// 线索插页状态
const llist = ref([]); const ltotal = ref(0); const lpage = ref(1); const lsize = 20;
const fl = reactive({ platform: '', keyword: '', onlyCurrent: true, onlyBackfill: false });

// 采集异常插页状态
const alist = ref([]); const atotal = ref(0); const apage = ref(1); const asize = 20;
const fa = reactive({ status: '', anomaly_type: '' });
const anomalyLabel = (t) => ANOMALY_LABEL[t] || t;
const anomalyTypeTag = (t) => ({ PLATFORM_MISMATCH: 'danger', PAGE_INCOMPLETE: 'warning', MISSING_FIELD: 'warning', COUNT_SHIFT: 'info' }[t] || 'info');

const fmt = (d) => (d ? fmtDateTime(d) : '--');
const dur = (ms) => { const n = Number(ms); if (!Number.isFinite(n) || n <= 0) return '--'; const s = Math.round(n / 1000); const hh = Math.floor(s / 3600), mm = Math.floor((s % 3600) / 60); return hh ? `${hh}时${mm}分` : `${mm}分${s % 60}秒`; };
function fmtCell(v) { if (v === null || v === undefined || v === '') return '--'; if (typeof v === 'object') return JSON.stringify(v); return String(v); }

async function loadStatus() {
  try { st.value = await stagingStatus(); } catch (e) { /* 待首次迁移后生效前 */ }
}
async function loadSessions(pane) {
  const resp = await stagingSessions({
    page: pane.page, size: fsize,
    platform: pane.platform,
    keyword: pane.keyword || undefined,
    dateFrom: pane.range && pane.range[0], dateTo: pane.range && pane.range[1],
    onlyUnmatched: pane.onlyUnmatched ? 'true' : undefined,
    onlyBackfill: pane.onlyBackfill ? 'true' : undefined,
  });
  pane.list = resp.list || []; pane.total = resp.total || 0;
}
async function loadLeads() {
  const resp = await stagingLeads({
    page: lpage.value, size: lsize,
    platform: fl.platform || undefined,
    keyword: fl.keyword || undefined,
    onlyCurrent: fl.onlyCurrent ? 'true' : 'false',
    onlyBackfill: fl.onlyBackfill ? 'true' : undefined,
  });
  llist.value = resp.list || []; ltotal.value = resp.total || 0;
}
async function loadAnomalies() {
  const resp = await stagingAnomalies({
    page: apage.value, size: asize,
    status: fa.status || undefined,
    anomaly_type: fa.anomaly_type || undefined,
  });
  alist.value = resp.list || []; atotal.value = resp.total || 0;
}
async function resolveAnomaly(row, status) {
  await stagingAnomalyResolve(row.id, { status });
  ElMessage.success(status === 'CLOSED' ? '已标记处理完成' : '已忽略');
  loadStatus();
  loadAnomalies();
}
function onTabChange(name) {
  if (name === 'leads') { if (!llist.value.length) loadLeads(); return; }
  if (name === 'anomalies') { if (!alist.value.length) loadAnomalies(); return; }
  const pane = sessionPanes.find((p) => 'sess-' + p.platform === name);
  if (pane && !pane.list.length) loadSessions(pane);
}
function onExpand(row, expandedRows) { void row; void expandedRows; }
onMounted(async () => {
  await loadStatus();
  await loadSessions(sessionPanes[0]);
});
</script>

<style scoped>
.raw-block { padding: 8px 12px; }
.kv-grid { display: grid; grid-template-columns: 180px 1fr; gap: 4px 12px; margin-top: 6px; font-size: 13px; }
.kv-label { color: var(--ink-3); text-align: right; }
.kv-value { color: var(--ink-1); word-break: break-all; }
.raw-pre { background: #f6f5f2; border-radius: 6px; padding: 10px; font-size: 12px; line-height: 1.6; white-space: pre-wrap; word-break: break-all; max-height: 320px; overflow: auto; }
</style>