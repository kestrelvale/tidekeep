<template>
  <div>
    <PageHeader title="直播多维分析">
      <template #toolbar>
        <el-date-picker v-model="range" type="daterange" value-format="YYYY-MM-DD" :clearable="false" @change="load" />
        <el-select v-model="platform" placeholder="平台" clearable style="width: var(--ctl-sm)" @change="load">
          <el-option v-for="p in PLATFORM_OPTIONS" :key="p" :label="plat(p)" :value="p" />
        </el-select>
        <el-button type="primary" @click="load">查询</el-button>
        <span style="color: var(--ink-3); font-size: 12px">未配置主播归「未配置」桶（{{ unmapped }} 个）</span>
      </template>
    </PageHeader>

    <!-- 引导条：让用户知道哪些可手动录入 -->
    <div v-if="showHint" class="edit-hint">
      <el-icon style="color:#ff7a59"><EditPen /></el-icon>
      <span>点击每行「+抖音」「+视频号」上传直播大屏截图，系统自动识别填入指标；也可点击各指标旁的笔图标手动录入修正值（仅修正该场次展示，不影响采集原始数据）。</span>
      <el-button text size="small" @click="showHint = false">知道了</el-button>
    </div>

    <div class="page-card">
    <el-table :data="rows" size="default" border :max-height="680">
      <el-table-column type="index" label="#" width="48" :index="seq" />
      <el-table-column label="日期" width="104" fixed="left">
        <template #default="{ row }">{{ row.dims?.live_date || '--' }}</template>
      </el-table-column>
      <el-table-column label="场次" min-width="130" fixed="left">
        <template #default="{ row }">{{ row.dims?.title || '场次#' + row.dims?.session_id }}</template>
      </el-table-column>
      <el-table-column label="平台" width="76"><template #default="{ row }">{{ plat(row.dims?.platform) }}</template></el-table-column>
      <el-table-column label="主播" width="76"><template #default="{ row }">{{ row.dims?.scene || '--' }}</template></el-table-column>
      <el-table-column label="截图录入" width="130" fixed="left">
        <template #default="{ row }">
          <div class="upload-cell">
            <el-button v-if="row.dims?.platform === 'DOUYIN'" size="small" type="primary" plain :loading="ocrLoading[row.dims?.session_id] === 'DOUYIN'" @click="triggerUpload(row, 'DOUYIN')">
              <el-icon><Plus /></el-icon><span>抖音</span>
            </el-button>
            <el-button v-else-if="row.dims?.platform === 'SHIPINHAO'" size="small" type="success" plain :loading="ocrLoading[row.dims?.session_id] === 'SHIPINHAO'" @click="triggerUpload(row, 'SHIPINHAO')">
              <el-icon><Plus /></el-icon><span>视频号</span>
            </el-button>
            <span v-else style="color: var(--ink-3); font-size: 12px">--</span>
            <input type="file" accept="image/*" style="display:none" :ref="(el) => setFileRef(el, row.dims?.session_id, 'DOUYIN')" @change="(e) => onFileChange(e, row, 'DOUYIN')" />
            <input type="file" accept="image/*" style="display:none" :ref="(el) => setFileRef(el, row.dims?.session_id, 'SHIPINHAO')" @change="(e) => onFileChange(e, row, 'SHIPINHAO')" />
          </div>
        </template>
      </el-table-column>
      <el-table-column label="状态" width="80"><template #default="{ row }">{{ sessionStatus(row.dims?.status) }}</template></el-table-column>
      <el-table-column label="开始时间" width="92"><template #default="{ row }">{{ hm(row.dims?.session_start_at) }}</template></el-table-column>
      <!-- 流量 -->
      <el-table-column label="曝光数" width="150">
        <template #default="{ row }">
          <div class="cell-edit">
            <span class="cell-val">{{ fmt(row.period?.exposure_count) }}<el-tag v-if="row.manual?.exposure" size="small" class="hand-tag">手写</el-tag></span>
            <el-button v-if="row.manual?.exposure" class="cell-clear" size="small" text @click="clearManual(row,'exposure')">清除</el-button>
            <el-tooltip content="手动录入曝光数" placement="top"><el-icon class="cell-pen" @click="openEdit(row,'exposure')"><EditPen /></el-icon></el-tooltip>
          </div>
        </template>
      </el-table-column>
      <el-table-column label="观看" width="76"><template #default="{ row }">{{ fmt(row.period?.watch_count) }}</template></el-table-column>
      <el-table-column label="在线峰值" width="84"><template #default="{ row }">{{ fmt(row.period?.peak_online) }}</template></el-table-column>
      <el-table-column label="进入率" width="80"><template #default="{ row }">{{ row.period?.enter_rate != null ? row.period.enter_rate + '%' : '--' }}</template></el-table-column>
      <!-- 互动 -->
      <el-table-column label="互动量" width="120">
        <template #default="{ row }">
          <div class="cell-edit">
            <el-input v-model.number="row.interactDraft" size="small" style="width: 68px" :placeholder="String(fmt(row.period?.interact_count))" @change="saveInteract(row)" />
            <el-tag v-if="row.manual?.interact_count" size="small" class="hand-tag">手写</el-tag>
          </div>
        </template>
      </el-table-column>
      <el-table-column label="组件点击" width="150">
        <template #default="{ row }">
          <div class="cell-edit">
            <span class="cell-val">{{ fmt(row.period?.component_clicks) }}<el-tag v-if="row.manual?.component_clicks" size="small" class="hand-tag">手写</el-tag></span>
            <el-button v-if="row.manual?.component_clicks" class="cell-clear" size="small" text @click="clearManual(row,'component_clicks')">清除</el-button>
            <el-tooltip content="手动录入组件点击人数" placement="top"><el-icon class="cell-pen" @click="openEdit(row,'component_clicks')"><EditPen /></el-icon></el-tooltip>
          </div>
        </template>
      </el-table-column>
      <el-table-column label="评论" width="72"><template #default="{ row }">{{ fmt(row.period?.comment_count) }}</template></el-table-column>
      <el-table-column label="涨粉" width="72"><template #default="{ row }">{{ fmt(row.period?.add_fans) }}</template></el-table-column>
      <!-- 时长 -->
      <el-table-column label="时长" width="84"><template #default="{ row }">{{ durFmt(row.period?.live_duration_min) }}</template></el-table-column>
      <!-- 转化：全场景线索为统一留资口径（手写覆盖>采集>lead表关联），转化=已转化线索数 -->
      <el-table-column label="全场景线索" width="96"><template #default="{ row }">{{ fmt(row.period?.full_scene_leads) }}</template></el-table-column>
      <el-table-column label="转化" width="72"><template #default="{ row }">{{ fmt(row.period?.convert_count) }}</template></el-table-column>
      <!-- 花费与成本 -->
      <el-table-column label="投流花费" width="150">
        <template #default="{ row }">
          <div class="cell-edit">
            <span class="cell-val">{{ fmtMoney(row.period?.ad_spend) }}<el-tag v-if="row.manual?.spend" size="small" class="hand-tag">手写</el-tag></span>
            <el-button v-if="row.manual?.spend" class="cell-clear" size="small" text @click="clearManual(row,'spend')">清除</el-button>
            <el-tooltip content="手动录入投流花费" placement="top"><el-icon class="cell-pen" @click="openEdit(row,'spend')"><EditPen /></el-icon></el-tooltip>
          </div>
        </template>
      </el-table-column>
      <el-table-column label="单客成本" width="88"><template #default="{ row }">{{ row.derived?.cpl != null ? '¥' + row.derived.cpl : '--' }}</template></el-table-column>
      <el-table-column label="ROI" width="72"><template #default="{ row }">{{ row.derived?.roi }}</template></el-table-column>
    </el-table>
    <el-empty v-if="!rows.length" description="该时段无场次数据" :image-size="70" />
    <el-pagination v-model:current-page="page" :page-size="size" :total="total" layout="total, prev, pager, next" @current-change="load" />
    </div>

    <!-- 手动录入弹窗（二次确认，不 blur 保存） -->
    <el-dialog v-model="editDialog" :title="dialogTitle" width="440px" :close-on-click-modal="false" @closed="editVal=null">
      <div style="font-size:13px;color:var(--ink-2);margin-bottom:12px;line-height:1.6">
        仅用于修正本场次展示数据，<b>不影响采集原始数据</b>。<br/>
        当前采集值：<b style="color:var(--brand)">{{ dialogBase }}</b>
      </div>
      <el-input-number v-model="editVal" :controls="false" :precision="editKey==='spend'?2:0" :min="0" style="width:100%" placeholder="请输入修正值" />
      <div style="font-size:12px;color:var(--ink-3);margin-top:6px">留空或取消 = 不修改</div>
      <template #footer>
        <el-button @click="editDialog=false">取消</el-button>
        <el-button type="primary" :loading="savingEdit" @click="confirmEdit">确认保存</el-button>
      </template>
    </el-dialog>

    <!-- OCR 识别结果确认弹窗 -->
    <el-dialog v-model="ocrDialog" :title="ocrDialogTitle" width="680px" :close-on-click-modal="false" @closed="resetOcr">
      <div v-if="ocrResult" class="ocr-result">
        <div class="ocr-confidence">
          识别置信度：<el-tag :type="ocrResult.confidence >= 70 ? 'success' : ocrResult.confidence >= 40 ? 'warning' : 'danger'" size="small">{{ ocrResult.confidence }}%</el-tag>
          <span style="margin-left:12px;font-size:12px;color:var(--ink-3)">请核对以下识别结果，可手动修正后保存</span>
        </div>
        <el-table :data="ocrFieldRows" size="small" border style="margin-top:12px">
          <el-table-column label="指标" prop="label" width="120" />
          <el-table-column label="大屏取值来源" prop="source" width="180" />
          <el-table-column label="识别值" width="200">
            <template #default="{ row }">
              <el-input-number v-model="ocrDraft[row.key]" :controls="false" :precision="row.key === 'enter_rate' ? 2 : 0" :min="0" style="width:100%" :placeholder="row.auto != null ? String(row.auto) : '未识别'" />
            </template>
          </el-table-column>
          <el-table-column label="备注" prop="note" min-width="120" />
        </el-table>
        <div style="margin-top:12px;font-size:12px;color:var(--ink-3)">
          <b>投流花费</b>：直播大屏无法抓取，请手动填写 →
          <el-input-number v-model="ocrDraft.spend" :controls="false" :precision="2" :min="0" style="width:140px;margin-left:8px" placeholder="投流花费(元)" />
        </div>
      </div>
      <div v-else style="text-align:center;padding:40px 0;color:var(--ink-3)">正在识别截图，请稍候...</div>
      <template #footer>
        <el-button @click="ocrDialog=false">取消</el-button>
        <el-button type="primary" :loading="savingOcr" :disabled="!ocrResult" @click="confirmOcr">确认保存</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup>
import { ref, reactive, onMounted, computed, onBeforeUnmount } from 'vue';
import { useRoute } from 'vue-router';
import PageHeader from '../../components/PageHeader.vue';
import { anaLive, sessionMetricOverride, sessionMetricOverrideDel, sessionMetricOverrideBatch, sessionOcrUpload, lastCollect } from '../../api';
import { plat, PLATFORM_OPTIONS, sessionStatus } from '../../utils/plat';
import { EditPen, Plus } from '@element-plus/icons-vue';
import { ElMessage } from 'element-plus';

const route = useRoute();
// 支持 query 初始化（运营总览卡片跳转透传同一统计口径/周期/平台）
function toRange(f, t) {
  if (f && t && /^\d{4}-\d{2}-\d{2}$/.test(f) && /^\d{4}-\d{2}-\d{2}$/.test(t) && f <= t) return [f, t];
  return [dateOffset(-6), dateOffset(0)];
}
const range = ref(toRange(route.query.dateFrom, route.query.dateTo));
const platform = ref(['', undefined, 'null', 'undefined'].includes(route.query.platform) ? '' : (route.query.platform || ''));
const rows = ref([]);
const unmapped = ref(0);
const page = ref(1);
const size = 20;
const total = ref(0);

// 录入弹窗状态
const showHint = ref(true);
const editDialog = ref(false);
const editKey = ref('');
const editSid = ref(null);
const editVal = ref(null);
const savingEdit = ref(false);
const EDIT_LABEL = { exposure: '曝光数', component_clicks: '组件点击人数', spend: '投流花费' };
const dialogTitle = computed(() => editKey.value ? `手动录入 · ${EDIT_LABEL[editKey.value] || editKey.value}` : '');
const dialogBase = computed(() => {
  const row = rows.value.find((r) => r.dims?.session_id === editSid.value);
  if (!row || !row.period) return '--';
  return editKey.value === 'spend' ? (row.period.ad_spend ?? '--') : editKey.value === 'component_clicks' ? (row.period.component_clicks ?? '--') : (row.period.exposure_count ?? '--');
});
function openEdit(row, key) {
  const sid = row.dims?.session_id; if (!sid) return;
  editKey.value = key; editSid.value = sid;
  editVal.value = row.period ? (key === 'spend' ? row.period.ad_spend : key === 'component_clicks' ? row.period.component_clicks : row.period.exposure_count) ?? null : null;
  editDialog.value = true;
}
async function confirmEdit() {
  if (!editSid.value) return;
  if (editVal.value === null || editVal.value === undefined || editVal.value === '') { ElMessage.warning('请填写修正值'); return; }
  savingEdit.value = true;
  try {
    await sessionMetricOverride(editSid.value, { metric_key: editKey.value, value: Number(editVal.value) });
    ElMessage.success('已保存手写值（仅该场次，不影响采集原始数据）');
    editDialog.value = false;
    load();
  } catch (e) { ElMessage.error(e?.message || '保存失败'); }
  finally { savingEdit.value = false; }
}
async function clearManual(row, key) {
  const sid = row.dims?.session_id; if (!sid) return;
  try {
    await sessionMetricOverrideDel(sid, key);
    ElMessage.success('已清除手写，恢复采集值');
    load();
  } catch (e) { ElMessage.error(e?.message || '清除失败'); }
}
// 互动量行内手动录入修正值（信息性覆盖，不影响采集原值）
async function saveInteract(row) {
  const sid = row.dims?.session_id; if (!sid) return;
  const v = row.interactDraft;
  if (v === undefined || v === null || v === '') { row.interactDraft = null; return; }
  if (!Number.isFinite(Number(v)) || Number(v) < 0) { ElMessage.warning('互动量须为非负数字'); return; }
  try {
    await sessionMetricOverride(sid, { metric_key: 'interact_count', value: Number(v) });
    ElMessage.success('互动量已保存（该场次修正值）');
    row.interactDraft = null;
    load();
  } catch (e) { ElMessage.error(e?.message || '保存失败'); }
}

// ====== OCR 截图录入 ======
const ocrLoading = reactive({});
const ocrDialog = ref(false);
const ocrSid = ref(null);
const ocrPlatform = ref('');
const ocrResult = ref(null);
const ocrDraft = reactive({});
const savingOcr = ref(false);
const fileRefs = {};
function setFileRef(el, sid, plat) { if (el) fileRefs[`${sid}_${plat}`] = el; }
const ocrDialogTitle = computed(() => ocrSid.value ? `${ocrPlatform.value === 'DOUYIN' ? '抖音' : '视频号'}大屏截图识别 · 场次#${ocrSid.value}` : '截图识别');

const OCR_FIELDS_DOUYIN = [
  { key: 'exposure', label: '曝光数', source: '曝光次数' },
  { key: 'watch_count', label: '观看', source: '观看人数' },
  { key: 'enter_rate', label: '进入率(%)', source: '曝光进入率' },
  { key: 'interact_count', label: '互动量', source: '点赞次数 + 评论次数' },
  { key: 'comment_users', label: '评论次数', source: '评论次数' },
  { key: 'add_fans', label: '涨粉', source: '大屏无此字段（仅有加粉率），需手填', note: '需手动填写' },
  { key: 'peak_online', label: '在线峰值', source: '最高在线人数' },
  { key: 'component_clicks', label: '组件点击', source: '线索工具点击人数' },
  { key: 'live_duration_min', label: '时长(分)', source: '直播时长' },
  { key: 'full_scene_leads', label: '全场景线索', source: '线索收集人数（漏斗最底层）' },
];
const OCR_FIELDS_SHIPINHAO = [
  { key: 'exposure', label: '曝光数', source: '直播曝光人数' },
  { key: 'watch_count', label: '观看', source: '观看人数' },
  { key: 'enter_rate', label: '进入率(%)', source: '曝光进入率' },
  { key: 'interact_count', label: '互动量', source: '点赞+评论+分享' },
  { key: 'comment_users', label: '评论人数', source: '评论人数' },
  { key: 'add_fans', label: '涨粉', source: '净增关注' },
  { key: 'peak_online', label: '在线峰值', source: '最高在线人数' },
  { key: 'component_clicks', label: '组件点击', source: '气泡点击人数' },
  { key: 'live_duration_min', label: '时长(分)', source: '开播时长' },
  { key: 'full_scene_leads', label: '全场景线索', source: '大屏无此字段', note: '需手动填写' },
];
const ocrFieldRows = computed(() => {
  const fields = ocrPlatform.value === 'DOUYIN' ? OCR_FIELDS_DOUYIN : OCR_FIELDS_SHIPINHAO;
  const m = ocrResult.value?.metrics || {};
  return fields.map((f) => ({ ...f, auto: m[f.key] }));
});

function triggerUpload(row, plat) {
  const sid = row.dims?.session_id;
  const el = fileRefs[`${sid}_${plat}`];
  if (el) el.click();
}

async function onFileChange(e, row, plat) {
  const sid = row.dims?.session_id;
  const file = e.target.files?.[0];
  if (!file) return;
  ocrLoading[sid] = plat;
  ocrSid.value = sid;
  ocrPlatform.value = plat;
  ocrResult.value = null;
  ocrDialog.value = true;
  try {
    const fd = new FormData();
    fd.append('file', file);
    fd.append('platform', plat);
    const d = await sessionOcrUpload(sid, fd);
    ocrResult.value = d;
    // 初始化草稿为识别值
    for (const f of (plat === 'DOUYIN' ? OCR_FIELDS_DOUYIN : OCR_FIELDS_SHIPINHAO)) {
      ocrDraft[f.key] = d.metrics?.[f.key] != null ? d.metrics[f.key] : null;
    }
    ocrDraft.spend = null;
  } catch (e) {
    ElMessage.error(e?.message || '识别失败，请重试或手动录入');
    ocrDialog.value = false;
  } finally {
    ocrLoading[sid] = null;
    if (e.target) e.target.value = '';
  }
}

async function confirmOcr() {
  if (!ocrSid.value) return;
  savingOcr.value = true;
  try {
    const metrics = {};
    for (const [k, v] of Object.entries(ocrDraft)) {
      if (v != null && v !== '' && Number.isFinite(Number(v))) metrics[k] = Number(v);
    }
    await sessionMetricOverrideBatch(ocrSid.value, { metrics });
    ElMessage.success(`已保存 ${Object.keys(metrics).length} 项指标修正值`);
    ocrDialog.value = false;
    load();
  } catch (e) {
    ElMessage.error(e?.message || '保存失败');
  } finally {
    savingOcr.value = false;
  }
}
function resetOcr() {
  ocrResult.value = null;
  for (const k of Object.keys(ocrDraft)) delete ocrDraft[k];
}

function dateOffset(n) { const d = new Date(); d.setDate(d.getDate() + n); return d.toISOString().slice(0, 10); }
const seq = (i) => (page.value - 1) * size + i + 1;
function fmt(n) { return n == null ? '--' : Number(n).toLocaleString(); }
// 时长格式化：分钟 → 「X时Y分」（≥1小时）/「Y分」（<1小时），与明源直播时长展示一致
function durFmt(m) { if (m == null || Number(m) <= 0) return '--'; const mm = Math.round(Number(m)); const h = Math.floor(mm / 60), r = mm % 60; return h > 0 ? (r > 0 ? `${h}时${r}分` : `${h}时`) : `${r}分`; }
function fmtMoney(n) { return n == null || n <= 0 ? '--' : (Number(n) >= 10000 ? (Number(n) / 10000).toFixed(1) + 'w' : '¥' + Number(n).toLocaleString()); }
function hm(d) { if (!d) return '--'; const dt = new Date(d); if (Number.isNaN(dt.getTime())) return String(d).slice(11, 16); return `${String(dt.getHours()).padStart(2, '0')}:${String(dt.getMinutes()).padStart(2, '0')}`; }

async function load() {
  const d = await anaLive({ dateFrom: range.value[0], dateTo: range.value[1], platform: platform.value || undefined, page: page.value, size });
  rows.value = d.rows || [];
  unmapped.value = d.unmappedAnchors || 0;
  total.value = d.total || rows.value.length;
}
// 采集完成即时联动：15s 探测 last_collect_done_at，发现新批次立即刷新
let collectTimer3 = null;
let lastCollectTs3 = '';
onMounted(() => {
  load();
  collectTimer3 = setInterval(async () => {
    if (document.hidden) return;
    try {
      const d = await lastCollect();
      const ts = d?.last_collect_done_at || '';
      if (ts && ts !== lastCollectTs3) { lastCollectTs3 = ts; load(); }
    } catch { /* ignore */ }
  }, 15000);
});
onBeforeUnmount(() => { if (collectTimer3) clearInterval(collectTimer3); });
</script>

<style scoped>
.edit-hint { display: flex; align-items: center; gap: 8px; background: #FCF7E9; border: 1px solid #F0E0B8; color: #7A6428; font-size: 13px; border-radius: 8px; padding: 8px 14px; margin-bottom: 12px; }
.cell-edit { display: inline-flex; align-items: center; gap: 4px; }
.cell-val { display: inline-flex; align-items: center; gap: 4px; }
.cell-pen { cursor: pointer; color: var(--ink-3); font-size: 15px; }
.cell-pen:hover { color: var(--brand); }
.cell-clear { color: #f56c6c; padding: 0; margin-left: 2px; }
.hand-tag { background: #F6E27A; color: #8a6d1f; border: none; font-size: 11px; padding: 0 5px; line-height: 16px; }
.upload-cell { display: flex; flex-direction: column; gap: 4px; }
.upload-cell .el-button { padding: 4px 8px; font-size: 12px; }
.upload-cell .el-button .el-icon { margin-right: 2px; }
.ocr-confidence { display: flex; align-items: center; font-size: 13px; color: var(--ink-2); }
</style>
