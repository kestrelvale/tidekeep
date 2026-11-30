<template>
  <div>
    <PageHeader :title="'报告列表'">
      <template #actions>
        <el-button v-if="canEdit" type="primary" @click="openGen">一键生成</el-button>
        <el-button v-if="canEdit" type="primary" plain @click="openReview">复盘周报（workbudy版）</el-button>
      </template>
      <template #toolbar>
        <!-- 频道 Tab：全部 / 日报 / 周报 -->
        <div class="chan-tabs">
          <button v-for="c in channels" :key="c.value" :class="{ active: chan === c.value }" @click="setChan(c.value)">{{ c.label }}</button>
        </div>
        <el-select v-model="q.report_status" placeholder="状态" clearable style="width: var(--ctl-sm)" @change="load">
          <el-option v-for="s in ['DRAFT','MISSING','FINAL','PUBLISHED']" :key="s" :label="reportStatusLabel(s)" :value="s" />
        </el-select>
        <el-button type="primary" @click="load">查询</el-button>
      </template>
    </PageHeader>

    <div class="page-card">
      <el-table :data="list" size="default">
        <el-table-column type="index" label="序号" width="60" :index="seq" />
        <el-table-column label="类型" width="80">
          <template #default="{ row }"><el-tag size="small" :type="row.report_type === 'DAILY' ? 'primary' : 'warning'" effect="plain">{{ reportType(row.report_type) }}</el-tag></template>
        </el-table-column>
        <el-table-column :label="chan === 'daily' ? '日期' : '周期'" min-width="170">
          <template #default="{ row }">{{ row.report_date || `${row.period_start} ~ ${row.period_end}` }}</template>
        </el-table-column>
        <el-table-column v-if="chan !== 'daily'" label="受众" width="110">
          <template #default="{ row }">{{ row.report_type === 'DAILY' ? '—' : (row.report_audience === 'leader' ? '领导版' : '客户策划版') }}</template>
        </el-table-column>
        <el-table-column prop="report_status" label="状态" width="100">
          <template #default="{ row }">
            <el-tooltip :content="statusTip(row)" placement="top">
              <el-tag :type="stType(row.report_status)" size="small">{{ reportStatusLabel(row.report_status) }}</el-tag>
            </el-tooltip>
          </template>
        </el-table-column>
        <el-table-column prop="version_no" label="版本" width="60" />
        <el-table-column label="缺失字段" min-width="150">
          <template #default="{ row }">
            <el-tag v-for="t in row.missing_field_tags || []" :key="t" type="warning" size="small" style="margin-right: 4px">{{ missingLabel(t) }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column prop="owner_name" label="负责人" width="90" />
        <el-table-column label="操作" width="190" fixed="right">
          <template #default="{ row }">
            <div class="tbl-ops">
              <el-button class="op-view" size="small" @click="showDetail(row)">详情</el-button>
              <RowMore :items="rowMoreItems(row)" @command="(k) => onMoreCmd(row, k)" />
            </div>
          </template>
        </el-table-column>
      </el-table>
      <el-pagination v-model:current-page="page" :page-size="size" :total="total" layout="total, prev, pager, next" @current-change="load" />
    </div>

    <!-- 报告详情（模板排版） -->
    <el-drawer v-model="drawer" title="报告详情" size="740px">
      <template v-if="detail">
        <div style="display:flex;gap:8px;margin-bottom:12px;flex-wrap:wrap">
          <el-button size="small" class="op-edit" @click="goVersion(detail)">版本对比</el-button>
        </div>
        <el-descriptions :column="2" border>
          <el-descriptions-item label="类型">{{ reportType(detail.report_type) }}</el-descriptions-item>
          <el-descriptions-item label="状态">{{ reportStatusLabel(detail.report_status) }}</el-descriptions-item>
          <el-descriptions-item label="日期/周期">{{ detail.report_date || (detail.period_start + ' ~ ' + detail.period_end) }}</el-descriptions-item>
          <el-descriptions-item label="版本">v{{ detail.version_no }}</el-descriptions-item>
          <el-descriptions-item label="所用模板">{{ templateNameOf(detail.template_id) }}</el-descriptions-item>
        </el-descriptions>
        <template v-for="sec in detail.content_json?.sections || []" :key="sec.key">
          <div v-if="!['note','manual','corrections'].includes(sec.key)" class="sec-block">
            <h4 style="margin: 16px 0 8px">{{ sec.title }}</h4>
            <el-descriptions :column="2" size="small" border>
              <el-descriptions-item v-for="(v, k) in sec.data || {}" :key="k" :label="mLabel(k)">{{ corrValue(sec, k, v) }}</el-descriptions-item>
            </el-descriptions>
          </div>
        </template>
        <!-- 修正指标（独立修正，不覆盖采集） -->
        <div class="sec-block" style="margin-top:14px">
          <h4 style="margin: 6px 0 8px">修正指标 <span style="font-weight:400;font-size:12px;color:#999">（手改存独立修正，不改采集原始数据）</span></h4>
          <template v-for="(vs, sk) in corrSchema" :key="sk">
            <div v-if="vs.enabled" style="margin-bottom:10px">
              <div style="font-size:13px;font-weight:600;color:#0e6e7e;margin-bottom:6px">{{ vs.label }}</div>
              <div style="display:flex;flex-wrap:wrap;gap:10px">
                <div v-for="mk in vs.metrics" :key="sk+':'+mk.key" style="display:flex;align-items:center;gap:6px">
                  <span style="font-size:12px;color:#6E6680;width:56px">{{ mk.label }}</span>
                  <el-input-number v-model="corr[sk][mk.key]" :controls="false" :precision="2" style="width:110px" placeholder="空=采集值" />
                  <span style="font-size:11px;color:#A29AAE">采集 {{ fmtPlain(sk, mk.key) }}</span>
                </div>
              </div>
            </div>
          </template>
          <div v-if="!Object.keys(corrSchema).length" style="color:#999;font-size:12px">本报告无平台指标段，无需修正。</div>
          <div style="margin-top:10px">
            <el-button size="small" type="primary" :loading="savingCorr" @click="saveCorrections">保存修正</el-button>
            <el-button size="small" @click="resetCorr">清空修正</el-button>
          </div>
        </div>
        <!-- 缺失字段补全指引 -->
        <div v-if="missingList.length" class="missing-tip">
          <div style="font-weight:600;margin-bottom:6px">缺失数据（待补全）</div>
          <div v-for="m in missingList" :key="m.key" style="line-height:1.8">· {{ m.label }}：{{ m.hint }}</div>
        </div>
        <h4 style="margin: 16px 0 8px">今日直播关注 / 人工区</h4>
        <ol v-if="manualFocus.length" style="padding-left:20px;color:#555"><li v-for="(f, i) in manualFocus" :key="i">{{ f }}</li></ol>
        <p v-else style="color:#999">（待人工补充）</p>
        <h4 style="margin: 16px 0 8px">小结</h4>
        <p>{{ noteData || '--' }}</p>
      </template>
    </el-drawer>

    <!-- 生成文本预览（发客户核心） -->
    <el-drawer v-model="textDrawer" :title="textTitle" size="640px" direction="rtl" destroy-on-close>
      <div style="margin-bottom:10px;display:flex;gap:8px;flex-wrap:wrap">
        <el-button type="primary" size="small" @click="copyText">复制文本（发客户）</el-button>
        <el-button size="small" @click="openFormForGen">同时保存到报告列表</el-button>
      </div>
      <pre class="text-pre">{{ genText }}</pre>
    </el-drawer>

    <!-- 一键生成配置 -->
    <el-drawer v-model="genDrawer" title="一键生成" size="460px" direction="rtl" destroy-on-close>
      <el-form :model="gen" label-width="110px">
        <el-form-item label="报告类型" required>
          <el-radio-group v-model="gen.report_type">
            <el-radio-button value="DAILY">日报</el-radio-button>
            <el-radio-button value="WEEKLY">周报</el-radio-button>
          </el-radio-group>
        </el-form-item>
        <template v-if="gen.report_type === 'DAILY'">
          <el-form-item label="报告日期" required><el-date-picker v-model="gen.date" type="date" value-format="YYYY-MM-DD" style="width:100%" /></el-form-item>
        </template>
        <template v-else>
          <el-form-item label="周期起" required><el-date-picker v-model="gen.period_start" type="date" value-format="YYYY-MM-DD" style="width:100%" /></el-form-item>
          <el-form-item label="周期止" required><el-date-picker v-model="gen.period_end" type="date" value-format="YYYY-MM-DD" style="width:100%" /></el-form-item>
        </template>
        <el-form-item label="平台">
          <el-select v-model="gen.platforms" multiple collapse-tags placeholder="平台（多选，不选=全部）" style="width:100%">
            <el-option label="抖音" value="DOUYIN" /><el-option label="视频号" value="SHIPINHAO" /><el-option label="小红书" value="XIAOHONGSHU" />
          </el-select>
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="genDrawer = false">取消</el-button>
        <el-button type="primary" :loading="genning" @click="doGenerate">生成</el-button>
      </template>
    </el-drawer>

    <!-- 新建/编辑报告抽屉（保存落库） -->
    <el-drawer v-model="formDrawer" :title="editId ? '编辑报告' : '保存报告'" size="520px" direction="rtl" destroy-on-close>
      <el-form :model="form" label-width="110px">
        <el-form-item label="报告类型" required>
          <el-select v-model="form.report_type" style="width:100%" :disabled="!!editId">
            <el-option label="日报" value="DAILY" /><el-option label="周报" value="WEEKLY" />
          </el-select>
        </el-form-item>
        <template v-if="form.report_type === 'DAILY'">
          <el-form-item label="报告日期" required><el-date-picker v-model="form.report_date" type="date" value-format="YYYY-MM-DD" style="width:100%" /></el-form-item>
        </template>
        <template v-else>
          <el-form-item label="周期起" required><el-date-picker v-model="form.period_start" type="date" value-format="YYYY-MM-DD" style="width:100%" /></el-form-item>
          <el-form-item label="周期止" required><el-date-picker v-model="form.period_end" type="date" value-format="YYYY-MM-DD" style="width:100%" /></el-form-item>
          <el-form-item label="受众" required>
            <el-select v-model="form.report_audience" style="width:100%"><el-option label="领导版" value="leader" /><el-option label="客户策划版" value="client_plan" /></el-select>
          </el-form-item>
        </template>
        <el-form-item label="初始小结"><el-input v-model="form.initial_note" type="textarea" /></el-form-item>
        <el-form-item label="使用模板">
          <el-select v-model="form.template_id" clearable placeholder="选择报告模板" style="width:100%">
            <el-option v-for="t in templates" :key="t.template_id" :label="t.template_name + '（' + t.template_type + '）'" :value="t.template_id" />
          </el-select>
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="formDrawer = false">取消</el-button>
        <el-button type="primary" :loading="saving" @click="save">保存</el-button>
      </template>
    </el-drawer>

    <!-- 分发报告 -->
    <el-drawer v-model="distDialog" title="分发已发布报告" size="420px" direction="rtl" destroy-on-close>
      <el-form :model="distForm" label-width="110px">
        <el-form-item label="渠道" required>
          <el-select v-model="distForm.delivery_channel" style="width:100%">
            <el-option label="飞书" value="feishu" />
            <el-option label="企业微信" value="wework" />
            <el-option label="邮件" value="mail" />
          </el-select>
        </el-form-item>
        <el-form-item label="接收人" required><el-input v-model="distForm.delivery_target" placeholder="接收人/群/邮箱" /></el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="distDialog = false">取消</el-button>
        <el-button type="primary" @click="doDist">确认分发</el-button>
      </template>
    </el-drawer>

    <!-- 复盘周报生成配置 -->
    <el-drawer v-model="reviewDrawer" title="复盘周报（workbudy版）" size="560px" direction="rtl" destroy-on-close>
      <el-form :model="rev" label-width="120px">
        <el-form-item label="周期起" required><el-date-picker v-model="rev.periodStart" type="date" value-format="YYYY-MM-DD" style="width:100%" /></el-form-item>
        <el-form-item label="周期止" required><el-date-picker v-model="rev.periodEnd" type="date" value-format="YYYY-MM-DD" style="width:100%" /></el-form-item>
        <el-form-item label="项目始"><el-date-picker v-model="rev.projectStart" type="date" value-format="YYYY-MM-DD" style="width:100%" /></el-form-item>
        <el-form-item label="节点日期"><el-date-picker v-model="rev.nodeDate" type="date" value-format="YYYY-MM-DD" style="width:100%" /></el-form-item>
        <el-form-item label="复盘期数"><el-input-number v-model="rev.questionNo" :min="1" :max="99" placeholder="留空自动" style="width:100%" /></el-form-item>
        <el-form-item label="留V数"><el-input-number v-model="rev.liuV" :min="0" placeholder="0=不显示" style="width:100%" /></el-form-item>
        <el-form-item label="提示词" required>
          <el-input v-model="rev.prompt" type="textarea" :rows="14" placeholder="粘贴「日报（如【0907】…【0912-0913】）+ 下周重点/计划」原文，系统自动解析填到工作重点/下周计划" />
        </el-form-item>
        <el-form-item label="开盘重点说明"><el-input v-model="rev.focus" type="textarea" :rows="2" placeholder="可选：如「单场曝光突破11.5万、收获客户线索26条…」" /></el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="reviewDrawer = false">取消</el-button>
        <el-button @click="fillSample">填入示例</el-button>
        <el-button type="primary" :loading="reviewing" @click="doReview">生成两版报告</el-button>
      </template>
    </el-drawer>

    <!-- 复盘周报展示区域：领导版/策划版 -->
    <el-drawer v-model="reviewTextDrawer" title="复盘周报（workbudy版）" size="760px" direction="rtl" destroy-on-close>
      <div style="margin-bottom:10px;display:flex;gap:8px;flex-wrap:wrap;align-items:center">
        <el-radio-group v-model="activeVer" size="small">
          <el-radio-button value="leader">领导版（含投流/成本）</el-radio-button>
          <el-radio-button value="client">策划版（无投流/成本）</el-radio-button>
        </el-radio-group>
        <div style="flex:1"></div>
        <el-button type="primary" size="small" @click="copyReviewText">复制文本（发客户）</el-button>
        <el-button size="small" @click="downloadReviewText">下载 .txt</el-button>
        <el-button size="small" @click="saveReview">{{ activeVer === 'leader' ? '保存领导版到列表' : '保存策划版到列表' }}</el-button>
      </div>
      <pre class="text-pre">{{ currentReviewText }}</pre>
    </el-drawer>
  </div>
</template>

<script setup>
import { ref, onMounted, computed } from 'vue';
import { useRouter } from 'vue-router';
import PageHeader from '../../components/PageHeader.vue';
import RowMore from '../../components/RowMore.vue';
import { useAuthStore } from '../../stores/auth';
import { listReports, getReport, createReport, updateReport, deleteReport, reportStatus, generateReport, reviewGenerate, reportSend, reportVersions, listTemplates } from '../../api';
import { reportType, reportStatus as reportStatusLabel } from '../../utils/plat';
import { ElMessage, ElMessageBox } from 'element-plus';

const auth = useAuthStore();
const canEdit = computed(() => auth.roleCodes.some((r) => ['SUPER_ADMIN', 'OP_MANAGER', 'OPERATOR'].includes(r)));
const channels = [{ value: 'all', label: '全部' }, { value: 'daily', label: '日报' }, { value: 'weekly', label: '周报' }];
const chan = ref('all');
const q = ref({ report_status: '', missing_only: false });
const list = ref([]); const total = ref(0); const page = ref(1); const size = 20;
const seq = (i) => (page.value - 1) * size + i + 1;
const drawer = ref(false); const detail = ref(null);
const formDrawer = ref(false); const editId = ref(null); const saving = ref(false); const form = ref({});
const genDrawer = ref(false); const genning = ref(false);
const gen = ref({ report_type: 'DAILY', date: '', period_start: '', period_end: '', platforms: [] });
const textDrawer = ref(false); const genText = ref(''); const textTitle = ref('日报文本（复制发客户）');

// ---- 修正指标（独立修正，不覆盖采集）----
const router = useRouter();
const templates = ref([]);
const corr = ref({});
const savingCorr = ref(false);
const CORR_METRICS = { exposure: '曝光', viewer: '场观', interact: '互动', fans: '涨粉', component_clicks: '组件点击', scene_leads: '全场景线索', ad_spend: '投流', cpl: '单客成本' };
const PLAT_LABEL = { douyin: '抖音', shipinha: '视频号', xhs: '小红书' };
const corrSchema = computed(() => {
  const out = {};
  for (const sk of Object.keys(PLAT_LABEL)) {
    const data = platformData(sk);
    if (!data) continue;
    const metrics = Object.keys(CORR_METRICS).filter((k) => data[k] != null);
    out[sk] = { enabled: metrics.length > 0, label: PLAT_LABEL[sk], metrics: metrics.map((k) => ({ key: k, label: CORR_METRICS[k] })) };
  }
  return out;
});
// 定位平台指标数据：顶层平台段（普通生成）或 weekly_detail（复盘周报）均兼容
function platformData(sk) {
  const secs = detail.value?.content_json?.sections || [];
  const top = secs.find((s) => s.key === sk)?.data;
  if (top && typeof top === 'object' && top !== null && ('exposure' in top)) return top;
  const wd = secs.find((s) => s.key === 'weekly_detail')?.data;
  return (wd && wd[sk] && typeof wd[sk] === 'object') ? wd[sk] : null;
}
function existingCorrections() {
  const sec = detail.value?.content_json?.sections?.find((x) => x.key === 'corrections');
  return (sec && sec.data) || {};
}
function initCorr() {
  const ex = existingCorrections();
  const o = {};
  for (const sk of Object.keys(PLAT_LABEL)) o[sk] = {};
  for (const sk of Object.keys(ex)) { o[sk] = Object.assign({}, ex[sk]); }
  corr.value = o;
}
function corrValueRaw(sk, k) { const c = corr.value[sk] || {}; const v = c[k]; return (v !== undefined && v !== null && v !== '') ? Number(v) : null; }
function corrValue(sec, k, v) {
  const cv = corrValueRaw(sec.key, k);
  if (cv != null) return (Number.isInteger(cv) ? cv : (+cv).toFixed(2)) + '（修正）';
  return fmtSec(k, v);
}
function resetCorr() { initCorr(); }
function fmtPlain(sk, k) {
  const data = platformData(sk);
  const v = data?.[k];
  if (v === null || v === undefined || v === '') return '--';
  const n = Number(v);
  return Number.isInteger(n) ? n : n.toFixed(2);
}
async function saveCorrections() {
  if (!detail.value) return;
  savingCorr.value = true;
  try {
    const cleaned = {};
    for (const sk of Object.keys(PLAT_LABEL)) {
      const c = corr.value[sk] || {};
      const row = {};
      for (const k of Object.keys(c)) { const v = c[k]; if (v !== undefined && v !== null && v !== '') row[k] = Number(v); }
      if (Object.keys(row).length) cleaned[sk] = row;
    }
    const secs = (detail.value.content_json?.sections || []).filter((x) => x.key !== 'corrections');
    const content = { ...detail.value.content_json, sections: [...secs, { key: 'corrections', title: '修正指标', data: cleaned }] };
    await updateReport(detail.value.report_id, { content_json: content, expected_version: detail.value.version });
    ElMessage.success('修正已保存（仅改本报告，未覆盖采集原始数据）');
    detail.value = await getReport(detail.value.report_id);
    initCorr();
  } catch (e) { ElMessage.error(e?.message || '保存修正失败'); }
  finally { savingCorr.value = false; }
}
function templateNameOf(id) { if (id == null) return '—'; const t = templates.value.find((x) => x.template_id === id); return t ? t.template_name + ' (v' + t.template_version + ')' : '模板#' + id; }
async function loadTemplates() { try { const d = await listTemplates({ size: 100 }); templates.value = d.list || []; } catch { /* ignore */ } }

// ---- 版本对比钻取 ----
function goVersion(detail) { router.push('/reports/version-compare?reportId=' + detail.report_id); }

// ---- 分发 ----
const distDialog = ref(false);
const distId = ref(null);
const distForm = ref({ delivery_channel: '', delivery_target: '' });
function openDist(row) { distId.value = row.report_id; distForm.value = { delivery_channel: 'feishu', delivery_target: '' }; distDialog.value = true; }
async function doDist() {
  if (!distForm.value.delivery_target) return ElMessage.warning('请填写接收人');
  try {
    const d = await reportSend(distId.value, { delivery_channel: distForm.value.delivery_channel, delivery_target: distForm.value.delivery_target });
    ElMessage.success('已分发（send #' + d.send_id + '）');
    distDialog.value = false;
  } catch (e) { ElMessage.error(e?.message || '分发失败'); }
}

// ---- 复盘周报（workbudy版）----
const reviewDrawer = ref(false);
const rev = ref({ periodStart: '', periodEnd: '', projectStart: '2026-07-16', nodeDate: '', questionNo: null, liuV: 0, prompt: '', focus: '' });
const reviewing = ref(false);
const reviewTextDrawer = ref(false);
const reviewRes = ref(null);
const activeVer = ref('leader');
const currentReviewText = computed(() => (activeVer.value === 'leader' ? reviewRes.value?.leaderText : reviewRes.value?.clientText) || '');

function lastWeekRange() {
  const now = new Date();
  const end = new Date(now); // 周日
  const dow = end.getDay(); end.setDate(end.getDate() - ((dow + 6) % 7));
  const start = new Date(end); start.setDate(end.getDate() - 6);
  const iso = (d) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
  return { s: iso(start), e: iso(end) };
}
function openReview() {
  const { s, e } = lastWeekRange();
  rev.value = { periodStart: s, periodEnd: e, projectStart: '2026-07-16', nodeDate: e, questionNo: null, liuV: 0, prompt: '', focus: '' };
  reviewDrawer.value = true;
}
function isDateHead(s) {
  const m = String(s).match(/^(\d{2})(\d{2})$/);
  if (m) { const mo = +m[1], d = +m[2]; return mo >= 1 && mo <= 12 && d >= 1 && d <= 31; }
  const r = String(s).match(/^(\d{2})(\d{2})-(\d{2})(\d{2})$/);
  return !!r && isDateHead(r[1] + r[2]) && isDateHead(r[3] + r[4]);
}
// 全角数字 → 半角（兼容用户从聊天/文档粘贴时的全角「１００８」）
function toHalfDigits(s) {
  return String(s || '').replace(/[０-９]/g, (d) => String.fromCharCode(d.charCodeAt(0) - 0xfee0));
}
// 把「N、」编号切成条目（编号保留）；无编号则整段为一条
function splitNumberedItems(seg) {
  const s = String(seg || '').replace(/[ \t]+/g, ' ').trim();
  if (!s) return [];
  return s
    .replace(/(^|[^\d])(\d{1,2})\s*[、.．]/g, (_m, pre, n) => `${pre}\n${n}、`)
    .split('\n')
    .map((t) => t.trim())
    .filter(Boolean);
}
// 解析提示词：拆出日块【MMDD】/【MMDD-MMDD】与下周计划
// 兼容三种常见粘贴形态：①整段无换行 ②标记不在行首（粘在上一行末尾）③条目无换行（如「1、xxx 2、yyy」）
function parseRevPrompt(text) {
  const bullets = [];
  const next = [];
  let src = toHalfDigits(String(text || '')).replace(/\r\n?/g, '\n');
  // 标记前后补换行：日期块（含半角[]兜底，非法日期不消费）与「下周重点/计划」段
  src = src.replace(/[ \t]*[【\[]\s*(\d{4}(?:-\d{4})?)\s*[】\]]/g, (m, code) => (isDateHead(code) ? `\n@@H:${code}\n` : m));
  src = src.replace(/[ \t]*下周(?:(?:重点|计划|工作|安排|任务)\s*[：:]?|[：:])/g, '\n@@NEXT@@');
  const lines = src
    .split('\n')
    .map((s) => s.replace(/^\s*[①②③④⑤⑥⑦⑧⑨⑩]\s*/, '').trim())
    .filter(Boolean);
  let cur = null;
  let phase = 'pre'; // pre=首个日块之前的前言（不并入任何区块）｜block=日块内｜next=下周计划
  for (const ln of lines) {
    if (ln.startsWith('@@H:')) {
      cur = { head: ln.slice(4).trim(), items: [] };
      bullets.push(cur);
      phase = 'block';
      continue;
    }
    if (ln.startsWith('@@NEXT@@')) {
      cur = null;
      phase = 'next';
      const rest = ln.slice(8).replace(/^[：:]\s*/, '').trim();
      if (rest) splitNumberedItems(rest).forEach((t) => next.push(t.replace(/^\d{1,2}\s*[、.．]\s*/, '')));
      continue;
    }
    // 去掉块内重复的「新媒体工作成果/计划」表头（后端会自动补该表头）
    const cleaned = ln.replace(/^新媒体工作(?:成果|计划)\s*/, '');
    for (const p of splitNumberedItems(cleaned)) {
      if (phase === 'next') next.push(p.replace(/^\d{1,2}\s*[、.．]\s*/, ''));
      else if (phase === 'block' && cur) cur.items.push(p);
    }
  }
  return { dailyBulletins: bullets, nextWeek: next };
}
function fillSample() {
  rev.value.prompt = `【0907】新媒体工作成果
1、常态化直播 5h
2、短视频案例分享
3、小红书作品巡检点评
4、项目ai 看板测试
5、主播话术调优
6、周度汇报材料（策划版）输出
【0908】新媒体工作成果
1、开盘节点直播运营 9h
2、短视频案例分享
3、小红书作品巡检点评
4、项目ai 看板测试
5、主播开盘话术调优
6、周度汇报材料（策划版）输出
7、投流计划调整/客群复盘
【0909】新媒体工作计划
1、开盘节点直播运营 9h
2、小红书/短视频作品点评
3、小红书/短视频案例分享
4、项目ai 看板测试
5、主播开盘话术持续调优
6、投流计划优化--扩大异地客群（增加东莞客群）
【0910】新媒体工作成果
1、开盘节点直播运营 9h
2、短视频、小红书案例分享
3、小红书作品巡检点评
4、项目ai 看板测试
5、主播开盘话术优化-引导 103 130，开盘倒计时
【0911】新媒体工作成果
1、开盘节点直播运营 6h
2、小红书案例分享
3、开盘话术更新 --直播间折扣转福利口径更新
4、AI销售员自动回复话术更新--已开盘
【0912-0913】新媒体工作计划
1、开盘节点支持 3-4h
2、直播间贴片更新--开盘节点、直播话术更新
下周重点
1、常态化直播 4h
2、常态化分享短视频/小红书案例、销售作品点评
3、持效期话术更新测试
4、常态化节点素材、贴片更新、直播间朋友圈素材和文案更新
5、AI 智能体搭建`;
}
async function doReview() {
  const r = rev.value;
  if (!r.periodStart || !r.periodEnd || r.periodEnd < r.periodStart) return ElMessage.warning('请选择正确的周期范围');
  const parsed = parseRevPrompt(r.prompt);
  if (!parsed.dailyBulletins.length) return ElMessage.warning('提示词未识别到日报块（如【0907】…），请检查粘贴内容');
  reviewing.value = true;
  try {
    const res = await reviewGenerate({
      period_start: r.periodStart, period_end: r.periodEnd, project_start: r.projectStart || undefined, node_date: r.nodeDate || r.periodEnd,
      prompt_payload: {
        questionNo: r.questionNo || undefined, liuV: r.liuV || 0, focus: r.focus || '',
        dailyBulletins: parsed.dailyBulletins, nextWeek: parsed.nextWeek,
      },
    });
    reviewRes.value = res;
    activeVer.value = 'leader';
    reviewTextDrawer.value = true;
  } catch (e) { ElMessage.error(e?.message || '生成失败'); }
  finally { reviewing.value = false; }
}
async function copyReviewText() {
  const t = currentReviewText.value;
  try { await navigator.clipboard.writeText(t); ElMessage.success('已复制，可直接粘贴发客户'); }
  catch { const ta = document.createElement('textarea'); ta.value = t; document.body.appendChild(ta); ta.select(); document.execCommand('copy'); document.body.removeChild(ta); ElMessage.success('已复制'); }
}
function downloadReviewText() {
  const t = currentReviewText.value;
  const blob = new Blob(['\ufeff' + t], { type: 'text/plain;charset=utf-8' });
  const a = document.createElement('a');
  a.href = URL.createObjectURL(blob);
  a.download = `【复盘】拾潮演示项目新媒体周度报告--${(rev.value.periodEnd || '').slice(5, 7)}${activeVer.value === 'leader' ? '（内）' : '（策划）'}.txt`;
  document.body.appendChild(a); a.click(); document.body.removeChild(a); URL.revokeObjectURL(a.href);
}
async function saveReview() {
  const res = reviewRes.value; if (!res) return;
  const version = activeVer.value;
  const audience = version === 'leader' ? 'leader' : 'client_plan';
  const titleSuffix = version === 'leader' ? '（内）' : '（策划）';
  const payload = {
    report_type: 'WEEKLY',
    report_audience: audience,
    report_date: undefined,
    report_year: parseInt(res.period.end.slice(0, 4), 10),
    report_week: computeWeek(res.period.start),
    period_start: res.period.start, period_end: res.period.end,
    content_json: { ...res.content, report_text: version === 'leader' ? res.leaderText : res.clientText }, metric_snapshot_json: res.summary,
    initial_note: '',
    title: `【复盘】拾潮演示项目新媒体周度报告--${res.period.end.slice(5).replace('-', '')}${titleSuffix}`,
  };
  try {
    const d = await createReport(payload);
    ElMessage.success(`已保存${version === 'leader' ? '领导版' : '策划版'}到报告列表 #${d.report_id}`);
    load();
  } catch (e) { ElMessage.error(e?.message || '保存失败'); }
}

function setChan(c) { chan.value = c; page.value = 1; load(); }

// ---- 文本 ----
async function copyText() {
  try { await navigator.clipboard.writeText(genText.value); ElMessage.success('已复制，可直接粘贴发客户'); }
  catch { const ta = document.createElement('textarea'); ta.value = genText.value; document.body.appendChild(ta); ta.select(); document.execCommand('copy'); document.body.removeChild(ta); ElMessage.success('已复制'); }
}
function openFormForGen() { textDrawer.value = false; formDrawer.value = true; }
async function viewText(row) {
  // 取完整报告（含 content_json / report_text），不依赖列表返回的字段
  try { row = await getReport(row.report_id); } catch { /* 列表行已是完整结构时忽略 */ }
  const s = row.content_json?.sections || [];
  const sec = (k) => s.find((x) => x.key === k)?.data;
  const plat = (k) => { const d = sec('douyin')?.data || sec('douyin'); return d; };
  // 从 content 重新拼文本（复用 detail 的 sections 数据）
  genText.value = renderTextFromSections(s, row);
  textTitle.value = (row.report_type === 'DAILY' ? '日报' : '周报') + '文本（复制发客户）';
  textDrawer.value = true;
}
function renderTextFromSections(sections, row) {
  const byKey = Object.fromEntries((sections || []).map((x) => [x.key, x.data]));
  const L = [];
  const N = (v) => (v == null || !isFinite(Number(v)) ? '--' : Number(v).toLocaleString());
  const corrByKey = byKey.corrections || {};
  const applyC = (base, sk) => {
    const c = corrByKey[sk] || {};
    if (!Object.keys(c).length) return base;
    const o = { ...(base || {}) };
    for (const k in c) { if (c[k] != null && c[k] !== '') o[k] = Number(c[k]); }
    return o;
  };
  // 无修正时优先用保存的完整正文（含日报/周报），有修正则走 sections 兜底渲染（叠加修正值）
  if (row?.content_json?.report_text && !Object.keys(corrByKey).length) return row.content_json.report_text;
  if (row.report_type === 'DAILY') {
    const dy = applyC(byKey.douyin || {}, 'douyin'), sp = applyC(byKey.shipinha || {}, 'shipinha');
    const line = (d, icon, label, k) => `${icon} ${label}｜${k === 'cpl' ? (d.cpl ?? '--') : N(d[k])}`;
    L.push(`上宸瑞府 | ${row.report_date?.slice(5)?.replace('-', '') || ''} | ${''} `, '');
    L.push('━━━抖音直播━━━');
    L.push(line(dy, '🔥', '曝光数', 'exposure'), line(dy, '👀', '场观数', 'viewer'), line(dy, '🔹', '曝光进入率', 'enter_rate') + '%', line(dy, '🚀', '最高在线人数', 'peak'), line(dy, '💬', '互动量', 'interact'), line(dy, '🗣️', '评论人数', 'comment_users'), line(dy, '➕', '涨粉量', 'fans'), line(dy, '🔹', '组件点击人数', 'component_clicks'), line(dy, '🎯', '留资人数', 'lead_count'), line(dy, '💰', '投流费用', 'ad_spend'), line(dy, '🔹', '单客线索成本', 'cpl'));
    L.push('', '━━━【视频号平台】━━━');
    L.push(line(sp, '🔥', '总曝光', 'exposure'), line(sp, '👀', '总场观', 'viewer'), line(sp, '💬', '互动量', 'interact'), line(sp, '🗣️', '评论人数', 'comment_users'), line(sp, '➕', '涨粉量', 'fans'), line(sp, '🔹', '组件点击人数', 'component_clicks'), line(sp, '🎯', '留资人数', 'lead_count'), line(sp, '💰', '投流费用', 'ad_spend'), line(sp, '🔹', '单客线索成本', 'cpl'));
    const cum = byKey.cumulative || {};
    L.push('', '━━━累计数据━━━', `📅累计时间｜${cum.range || cum.first_date || '--'}`, `⏰累计直播时长｜${cum.dur_h ?? '--'}h`, `📊累计总曝光｜${N(cum.total_exposure)}`, `🎯累计总线索｜${N(cum.total_lead)}`);
    const mom = byKey.mom || {};
    L.push('', `━━ 环比昨日━━`, `🎯留资 ${mom.lead ?? 0}（前${mom.lead_prev ?? 0}）`);
    const fc = byKey.forecast;
    L.push('', '━━今日直播关注━━', '1、（直播 top3 问题）', '', '━━下场直播预告━━', fc ? `开播时间：${fc.plan_date} ${fc.start}~${fc.end}` : '暂无排班');
  } else {
    // 周报兜底渲染：从 sections 拼出真实周报正文（无 report_text 的旧数据也能看）
    const wd = byKey.weekly_detail || {};
    const dy = applyC(wd.douyin || byKey.douyin || {}, 'douyin');
    const sp = applyC(wd.shipinha || byKey.shipinha || {}, 'shipinha');
    const mom = byKey.mom || {};
    L.push(`上宸瑞府 | 周度报告 ${row?.period_start || ''} ~ ${row?.period_end || ''}`, '');
    L.push('━━━【抖音平台】━━━');
    L.push(`曝光｜${N(dy.exposure)}`, `场观｜${N(dy.viewer)}`, `互动｜${N(dy.interact)}`, `涨粉｜${N(dy.fans)}`, `组件点击｜${N(dy.component_clicks)}`, `全场景线索｜${N(dy.scene_leads)}`);
    if (dy.ad_spend != null) L.push(`投流费用｜${N(dy.ad_spend)} 元`, `单客成本｜${dy.cpl ?? '--'} 元`);
    L.push('', '━━━【视频号平台】━━━');
    L.push(`曝光｜${N(sp.exposure)}`, `场观｜${N(sp.viewer)}`, `互动｜${N(sp.interact)}`, `涨粉｜${N(sp.fans)}`, `全场景线索｜${N(sp.scene_leads)}`);
    if (sp.ad_spend != null) L.push(`投流费用｜${N(sp.ad_spend)} 元`, `单客成本｜${sp.cpl ?? '--'} 元`);
    L.push('', '━━━汇总与环比━━━');
    L.push(`周期留资｜${mom.lead != null ? N(mom.lead) : N(dy.lead_count ?? 0)}`, `上周留资｜${N(mom.lead_prev)}`);
    const work = byKey.work; if (Array.isArray(work) && work.length) { L.push('', '━━ 本周工作重点 ━━'); work.forEach((b, i) => L.push(`${i + 1}. ${JSON.stringify(b)}`)); }
    const plan = byKey.plan; if (Array.isArray(plan) && plan.length) { L.push('', '━━ 下周计划 ━━'); plan.forEach((s, i) => L.push(`${i + 1}. ${s}`)); }
  }
  return L.filter((x) => x !== undefined && x !== null).join('\n');
}

function openGen() {
  gen.value = { report_type: 'DAILY', date: new Date().toISOString().slice(0, 10), period_start: '', period_end: '', platforms: [] };
  genDrawer.value = true;
}
async function doGenerate() {
  const g = gen.value;
  if (g.report_type === 'DAILY' && !g.date) return ElMessage.warning('请选择日期');
  if (g.report_type !== 'DAILY' && (!g.period_start || !g.period_end)) return ElMessage.warning('请选择周期范围');
  genning.value = true;
  try {
    const body = g.report_type === 'DAILY'
      ? { report_type: 'DAILY', date: g.date, platforms: g.platforms.length ? g.platforms : undefined }
      : { report_type: 'WEEKLY', period_start: g.period_start, period_end: g.period_end, platforms: g.platforms.length ? g.platforms : undefined };
    const r = await generateReport(body);
    genText.value = r.text || '';
    textTitle.value = (g.report_type === 'DAILY' ? '日报' : '周报') + '文本（复制发客户）';
    form.value = {
      report_type: g.report_type,
      report_date: g.report_type === 'DAILY' ? g.date : '',
      report_year: parseInt(g.period_start?.slice(0, 4) || new Date().getFullYear(), 10),
      report_week: computeWeek(g.period_start || g.date),
      report_audience: 'leader',
      period_start: g.report_type === 'DAILY' ? g.date : g.period_start,
      period_end: g.report_type === 'DAILY' ? g.date : g.period_end,
      initial_note: '',
      _content_json: { ...r.content, report_text: r.text },
      _metric_json: r.summary,
      _genPeriod: r.period,
    };
    genDrawer.value = false;
    textDrawer.value = true;
  } catch (e) { ElMessage.error(e?.message || '生成失败'); }
  finally { genning.value = false; }
}
function computeWeek(dateStr) {
  if (!dateStr) return 1;
  const d = new Date(dateStr + 'T00:00:00');
  const start = new Date(d.getFullYear(), 0, 1);
  return Math.ceil(((d - start) / 86400000 + start.getDay() + 1) / 7);
}

function stType(s) { return { DRAFT: 'info', MISSING: 'warning', FINAL: 'primary', PUBLISHED: 'success' }[s] || 'info'; }
// 缺失字段 → 中文（用户无需看表结构）
const MISS_LABEL = { metric_snapshot: '缺直播指标', lead_data: '缺线索数据', spend_data: '缺投流花费' };
const MISS_HINT = { metric_snapshot: '该周期未采集到直播场次指标，请在《数据梳理》检查并重跑场次采集', lead_data: '该周期未采集到线索，请在《数据梳理》检查并重跑线索采集', spend_data: '该周期无投流花费登记，请在《投流花费》页补充' };
function missingLabel(t) { return MISS_LABEL[t] || t; }
function statusTip(row) {
  if (row.report_status !== 'MISSING') return reportStatusLabel(row.report_status);
  const ms = (row.missing_field_tags || []).map(missingLabel).join('、');
  return `缺少：${ms}。点击「补全」查看缺失原因与入口`;
}
const MLABEL = { dur_min: '直播时长(分)', exposure: '曝光数', viewer: '场观数', enter_rate: '曝光进入率', peak: '最高在线人数', interact: '互动量', comment_users: '评论人数', fans: '涨粉数', component_clicks: '组件点击', scene_leads: '全场景线索', ad_spend: '投流费用(元)', lead_count: '留资人数', cpl: '单客成本(元)', from: '环比起', to: '环比止', lead: '留资', lead_prev: '上周留资', interact_prev: '上周互动', spend: '投流', spend_prev: '上周投流', first_date: '首场开播', dur_h: '累计直播时长(h)', total_exposure: '累计曝光', total_lead: '累计线索', plan_date: '预告日期', start: '开播时间', end: '下播时间', venue: '开播地点', platforms: '开播平台' };
function mLabel(k) { return MLABEL[k] || k; }
function fmtSec(k, v) {
  if (v === null || v === undefined || v === '') return '--';
  if (k === 'enter_rate') return (Number(v)).toFixed(1) + '%';
  if (k === 'cpl' || k === 'ad_spend' || k === 'spend' || k === 'spend_prev') return '¥' + Number(v).toLocaleString();
  if (Array.isArray(v)) return v.join('、');
  return Number.isFinite(Number(v)) && typeof v !== 'boolean' ? Number(v).toLocaleString() : String(v);
}
const manualFocus = computed(() => {
  const s = detail.value?.content_json?.sections?.find((x) => x.key === 'manual')?.data;
  return (s?.focus || []).filter(Boolean);
});
const noteData = computed(() => detail.value?.content_json?.sections?.find((s) => s.key === 'note')?.data || '');
const missingList = computed(() => (detail.value?.missing_field_tags || []).map((t) => ({ key: t, label: missingLabel(t), hint: MISS_HINT[t] || '请检查相关数据' })));

async function load() {
  const d = await listReports({
    report_type: chan.value === 'all' ? undefined : (chan.value === 'daily' ? 'DAILY' : 'WEEKLY'),
    report_status: q.value.report_status || undefined,
    missing_only: q.value.missing_only ? 'true' : undefined, page: page.value, size,
  });
  list.value = d.list; total.value = d.total;
}
async function showDetail(row) { detail.value = await getReport(row.report_id); initCorr(); drawer.value = true; }
function openCreate() {
  editId.value = null;
  form.value = { report_type: 'DAILY', report_date: new Date().toISOString().slice(0, 10), report_year: new Date().getFullYear(), report_week: 1, report_audience: 'leader', period_start: '', period_end: '', initial_note: '' };
  formDrawer.value = true;
}
async function openEdit(row) {
  editId.value = row.report_id;
  const d = await getReport(row.report_id);
  form.value = {
    report_type: d.report_type, report_date: d.report_date, report_year: d.report_year || new Date().getFullYear(),
    report_week: d.report_week || 1, report_audience: d.report_audience || 'leader',
    period_start: d.period_start, period_end: d.period_end,
    initial_note: d.content_json?.sections?.find((s) => s.key === 'note')?.data || '',
    template_id: d.template_id ?? null,
    expected_version: d.version,
  };
  formDrawer.value = true;
}
async function save() {
  saving.value = true;
  try {
    if (editId.value) {
      await updateReport(editId.value, { daily_note: form.value.initial_note, expected_version: form.value.expected_version });
      ElMessage.success('已保存（新版本已落版）');
    } else {
      const payload = { ...form.value };
      if (form.value._content_json) { payload.content_json = form.value._content_json; payload.metric_snapshot_json = form.value._metric_json; }
      delete payload._content_json; delete payload._metric_json; delete payload._genPeriod;
      const d = await createReport(payload);
      ElMessage.success(`已创建报告 #${d.report_id}（${d.report_status}）`);
    }
    formDrawer.value = false; load();
  } finally { saving.value = false; }
}
async function publish(row) { await reportStatus(row.report_id, { action: 'publish', expected_version: row.version }); ElMessage.success('已发布'); load(); }
async function del(row) { await deleteReport(row.report_id); ElMessage.success('已删除'); load(); }

// 行操作折叠：主=详情；其余(文本/补全/编辑/发布/分发/删除)收进「更多」
function rowMoreItems(row) {
  const items = [];
  items.push({ key: 'text', label: '文本' });
  if (row.report_status === 'MISSING') items.push({ key: 'fill', label: '补全' });
  if (canEdit.value && row.report_status !== 'PUBLISHED' && row.report_status !== 'MISSING') items.push({ key: 'edit', label: '编辑' });
  if (canEdit.value && row.report_status === 'FINAL') items.push({ key: 'publish', label: '发布' });
  if (row.report_status === 'PUBLISHED') items.push({ key: 'dist', label: '分发' });
  if (canEdit.value && row.report_status !== 'PUBLISHED') items.push({ key: 'del', label: '删除', danger: true });
  return items;
}
function onMoreCmd(row, k) {
  if (k === 'text') viewText(row);
  else if (k === 'fill') showDetail(row);
  else if (k === 'edit') openEdit(row);
  else if (k === 'publish') publish(row);
  else if (k === 'dist') openDist(row);
  else if (k === 'del') ElMessageBox.confirm('确认删除该报告？', '提示', { type: 'warning' }).then(() => del(row)).catch(() => {});
}
onMounted(() => { load(); loadTemplates(); });
</script>

<style scoped>
.chan-tabs { display: inline-flex; background: #f0f1f3; border-radius: 20px; padding: 3px; gap: 2px; }
.chan-tabs button { border: 0; background: transparent; color: #888; padding: 5px 16px; border-radius: 17px; font-size: 13px; cursor: pointer; }
.chan-tabs button.active { background: #7c5cc4; color: #fff; }
.sec-block { border: 1px solid #f0eaf7; border-radius: 8px; padding: 4px 12px 12px; margin-top: 12px; background: #fdfcff; }
.missing-tip { margin-top: 12px; border: 1px solid #f5e0c5; background: #fff7ec; border-radius: 8px; padding: 10px 12px; color: #8a6d3b; font-size: 13px; }
.text-pre { background: #faf8f5; border: 1px solid #eee; border-radius: 8px; padding: 12px; font-size: 13px; line-height: 1.7; white-space: pre-wrap; word-break: break-word; max-height: 70vh; overflow: auto; }
</style>