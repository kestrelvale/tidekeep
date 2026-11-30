<template>
  <div>
    <PageHeader :title="'分发记录'">
      <template #toolbar>
        <el-radio-group v-model="tab">
          <el-radio-button value="logs">分发日志</el-radio-button>
          <el-radio-button value="configs">分发配置</el-radio-button>
        </el-radio-group>
        <el-button v-if="tab === 'configs'" type="primary" @click="openEditor()">＋ 新建分发配置</el-button>
      </template>
    </PageHeader>

    <!-- ============ Tab 1 分发日志 ============ -->
    <div v-if="tab === 'logs'" class="page-card">
      <div class="filter-bar">
        <el-select v-model="q.event_type" placeholder="事件类型" clearable @change="loadLogs">
          <el-option v-for="(label, key) in EVENT_CN" :key="key" :label="label" :value="key" />
        </el-select>
        <el-select v-model="q.trigger_type" placeholder="触发方式" clearable @change="loadLogs">
          <el-option v-for="(label, key) in TRIGGER_CN" :key="key" :label="label" :value="key" />
        </el-select>
        <el-select v-model="q.notify_status" placeholder="状态" clearable @change="loadLogs">
          <el-option v-for="(label, key) in DISTRIB_STATUS" :key="key" :label="label" :value="key" />
        </el-select>
        <el-input v-model="q.receiver" placeholder="接收对象" clearable @keyup.enter="loadLogs" />
        <el-date-picker v-model="q.range" type="daterange" value-format="YYYY-MM-DD" start-placeholder="开始日期" end-placeholder="结束日期" style="width: 300px" />
        <el-button type="primary" @click="loadLogs">查询</el-button>
        <el-button @click="resetLogs">重置</el-button>
      </div>
      <el-table :data="logs" size="default" v-loading="logLoading">
        <el-table-column type="index" label="序号" width="70" />
        <el-table-column label="事件" width="110">
          <template #default="{ row }">{{ eventCn(row.event_type) }}</template>
        </el-table-column>
        <el-table-column prop="receiver" label="接收对象" min-width="190" show-overflow-tooltip />
        <el-table-column prop="subject" label="主题" min-width="180" show-overflow-tooltip />
        <el-table-column label="触发" width="80">
          <template #default="{ row }">{{ triggerCn(row.trigger_type) }}</template>
        </el-table-column>
        <el-table-column prop="config_name" label="来源配置" min-width="130" show-overflow-tooltip>
          <template #default="{ row }">{{ row.config_name || '默认模板' }}</template>
        </el-table-column>
        <el-table-column label="状态" width="100">
          <template #default="{ row }">
            <el-tag :type="stType(row.notify_status)" size="small">{{ distribStatus(row.notify_status) }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column prop="retry_count" label="重试" width="70" />
        <el-table-column prop="sent_at" label="分发时间" width="160">
          <template #default="{ row }">{{ fmtDateTime(row.sent_at) }}</template>
        </el-table-column>
        <el-table-column label="操作" width="130" fixed="right">
          <template #default="{ row }">
            <el-button link type="primary" @click="openDetail(row)">详情</el-button>
            <el-button v-if="['FAILED', 'SKIPPED'].includes(row.notify_status)" link type="warning" @click="resend(row)">重发</el-button>
          </template>
        </el-table-column>
      </el-table>
      <el-empty v-if="!logs.length && !logLoading" description="暂无分发记录" :image-size="70" />
      <el-pagination v-if="logTotal > 0" v-model:current-page="q.page" :page-size="q.size" :total="logTotal" layout="total, prev, pager, next" @current-change="loadLogs" style="justify-content: flex-end; margin-top: 12px" />
    </div>

    <!-- ============ Tab 2 分发配置 ============ -->
    <div v-if="tab === 'configs'" class="page-card">
      <div class="filter-bar">
        <el-select v-model="cfgQ.event_type" placeholder="事件类型" clearable @change="loadConfigs">
          <el-option v-for="(label, key) in EVENT_CN" :key="key" :label="label" :value="key" />
        </el-select>
        <el-button @click="loadConfigs">查询</el-button>
      </div>
      <div v-loading="cfgLoading">
        <el-empty v-if="!configs.length && !cfgLoading" description="暂无分发配置，点击「＋ 新建分发配置」创建" :image-size="70" />
        <div v-for="c in configs" :key="c.id" class="cfg-card">
          <div class="cfg-row1">
            <span class="cfg-name">{{ c.name }}</span>
            <el-tag :type="c.enabled ? 'success' : 'info'" size="small">{{ c.enabled ? '启用' : '停用' }}</el-tag>
            <span class="cfg-meta">
              事件：{{ eventCn(c.event_type) }} ｜ 接收对象：{{ receiverCn(c) }} ｜ 字段 {{ visibleCount(c) }} 项
              <template v-if="c.last_status"> ｜ 最近分发：{{ fmtDateTime(c.last_sent_at) }} {{ distribStatus(c.last_status) }}</template>
            </span>
          </div>
          <div class="cfg-ops">
            <el-button link type="primary" @click="openEditor(c)">编辑</el-button>
            <el-button link type="warning" @click="testConfig(c)">测试</el-button>
            <el-button link :type="c.enabled ? 'danger' : 'success'" @click="toggleConfig(c)">{{ c.enabled ? '停用' : '启用' }}</el-button>
            <el-button link type="danger" @click="removeConfig(c)">删除</el-button>
          </div>
        </div>
      </div>
    </div>

    <!-- ============ 分发详情抽屉 ============ -->
    <el-drawer v-model="detail.show" title="分发详情" size="500px">
      <template v-if="detail.row">
        <div class="d-item"><span class="d-k">来源配置</span>{{ detail.row.config_name || '默认模板（未绑定配置）' }}</div>
        <div class="d-item"><span class="d-k">接收对象</span>{{ detail.row.receiver }}</div>
        <div class="d-item"><span class="d-k">触发方式</span>{{ triggerCn(detail.row.trigger_type) }}</div>
        <div class="d-item"><span class="d-k">分发时间</span>{{ fmtDateTime(detail.row.sent_at) }}</div>
        <div class="d-item"><span class="d-k">状态</span>
          <el-tag :type="stType(detail.row.notify_status)" size="small">{{ distribStatus(detail.row.notify_status) }}</el-tag>
        </div>
        <div v-if="detail.row.error_msg" class="d-item"><span class="d-k">错误信息</span><span style="color:#B23A3A">{{ detail.row.error_msg }}</span></div>
        <div class="d-block">
          <div class="d-head">
            <b>推送原文快照</b>
            <el-button link type="primary" size="small" @click="copy(detail.row.content)">复制原文</el-button>
          </div>
          <pre class="d-pre">{{ detail.row.content }}</pre>
        </div>
      </template>
    </el-drawer>

    <!-- ============ 配置编辑器抽屉 ============ -->
    <el-drawer v-model="editor.show" :title="editor.id ? '编辑分发配置' : '新建分发配置'" size="920px">
      <el-steps :active="editor.step" finish-status="success" align-center style="margin-bottom: 18px">
        <el-step title="① 基本信息" />
        <el-step title="② 数据字段" />
        <el-step title="③ 样式模板" />
      </el-steps>

      <!-- 步骤1 基本信息 -->
      <el-form v-if="editor.step === 0" :model="editor.form" label-width="100px" @submit.prevent>
        <el-form-item label="配置名称" required>
          <el-input v-model="editor.form.name" placeholder="如：直播线索推送 / 日报分发" style="max-width: 420px" />
        </el-form-item>
        <el-form-item label="事件类型" required>
          <el-select v-model="editor.form.event_type" :disabled="!!editor.id" style="width: 260px" @change="onEventChange">
            <el-option v-for="(label, key) in EVENT_CN" :key="key" :label="label" :value="key" />
          </el-select>
        </el-form-item>
        <el-form-item label="Webhook">
          <el-input v-model="editor.form.webhook" placeholder="留空 = 使用全局「企微直播线索推送」配置" style="max-width: 560px" />
        </el-form-item>
        <el-form-item label="启用">
          <el-switch v-model="editor.form.enabled" />
          <span class="tip">自动触发时仅命中「启用」的配置</span>
        </el-form-item>
      </el-form>

      <!-- 步骤2 数据字段 -->
      <div v-if="editor.step === 1">
        <div class="field-toolbar">
          <span class="tip">勾选 = 推送显示；拖动行可排序；别名可改显示名；空值统一占位「{{ editor.form.style_config.placeholder || '--' }}」</span>
          <span>
            <el-button link type="primary" size="small" @click="setFieldsAll(true)">全选</el-button>
            <el-button link size="small" @click="setFieldsAll(false)">清空</el-button>
            <el-button link type="primary" size="small" @click="resetFields">恢复默认</el-button>
          </span>
        </div>
        <div class="field-list">
          <div v-for="(f, i) in editor.fields" :key="f.key" class="field-row" draggable="true" @dragstart="onDragStart(i)" @dragover.prevent @drop="onDrop(i)">
            <span class="drag-handle">⠿</span>
            <el-checkbox v-model="editor.checked" :value="f.key" @change="refreshPreview">
              <span class="f-label">{{ f.label }}</span>
            </el-checkbox>
            <el-input v-model="f.alias" :placeholder="`别名（默认「${f.label}」）`" size="small" style="width: 220px" @input="refreshPreview" />
          </div>
        </div>
      </div>

      <!-- 步骤3 样式模板 -->
      <el-form v-if="editor.step === 2" :model="editor.form.style_config" label-width="100px" @submit.prevent>
        <el-form-item label="标题">
          <el-input v-model="editor.form.style_config.title" placeholder="首行加粗，留空不发标题（如：新增1条直播线索）" style="max-width: 560px" />
        </el-form-item>
        <el-form-item label="开场语">
          <el-input v-model="editor.form.style_config.opening" placeholder="标题下方的一段说明文字，可留空" style="max-width: 560px" />
        </el-form-item>
        <el-form-item label="字段装饰">
          <el-radio-group v-model="editor.form.style_config.decor">
            <el-radio value="BRACKET">【字段名】：值</el-radio>
            <el-radio value="BOLD">加粗 字段名：值</el-radio>
          </el-radio-group>
        </el-form-item>
        <el-form-item label="空值占位">
          <el-input v-model="editor.form.style_config.placeholder" style="width: 120px" />
        </el-form-item>
        <el-form-item label="落款">
          <el-input v-model="editor.form.style_config.footer" placeholder="如：—— 深业直播运营团队 ——" style="max-width: 560px" />
        </el-form-item>
        <el-form-item label="分隔线">
          <el-switch v-model="editor.form.style_config.divider" />
          <span class="tip">落款前插入一条分隔线</span>
        </el-form-item>
      </el-form>

      <template #footer>
        <div class="editor-footer">
          <div class="preview-box" v-loading="previewLoading">
            <div class="preview-title">实时预览（样例数据）</div>
            <pre class="d-pre preview-pre">{{ previewText || '（编辑字段 / 样式后自动生成预览）' }}</pre>
          </div>
          <div class="footer-btns">
            <el-button :disabled="editor.step === 0" @click="editor.step--">上一步</el-button>
            <el-button v-if="editor.step < 2" type="primary" @click="nextStep">下一步</el-button>
            <el-button v-else type="primary" :loading="editor.saving" @click="saveConfig">保存配置</el-button>
          </div>
        </div>
      </template>
    </el-drawer>
  </div>
</template>

<script setup>
import { ref, reactive, watch, onMounted } from 'vue';
import { ElMessage, ElMessageBox } from 'element-plus';
import PageHeader from '../../components/PageHeader.vue';
import {
  notifyLogs, notifyLogDetail, notifyResend,
  listDispatchConfigs, createDispatchConfig, updateDispatchConfig, deleteDispatchConfig,
  testDispatchConfig, getDispatchFields, previewDispatch,
} from '../../api';
import { DISTRIB_STATUS, DISTRIB_STATUS_TYPE, distribStatus } from '../../utils/plat';
import { fmtDateTime } from '../../utils/datetime';

const EVENT_CN = { LEAD_NEW: '线索新增', REPORT_SEND: '报告分发' };
const TRIGGER_CN = { AUTO: '自动', MANUAL: '手动', TEST: '测试' };
const DEFAULT_STYLE = { title: '', opening: '', decor: 'BRACKET', placeholder: '--', footer: '—— 深业直播运营团队 ——', divider: true };
const eventCn = (t) => EVENT_CN[t] || t || '--';
const triggerCn = (t) => TRIGGER_CN[t] || t || '--';
const stType = (s) => DISTRIB_STATUS_TYPE[s] || 'info';

const tab = ref('logs');

// ==================== 分发日志 ====================
const q = reactive({ event_type: '', trigger_type: '', notify_status: '', receiver: '', range: null, page: 1, size: 20 });
const logs = ref([]);
const logTotal = ref(0);
const logLoading = ref(false);

async function loadLogs() {
  logLoading.value = true;
  try {
    const d = await notifyLogs({
      event_type: q.event_type || undefined,
      trigger_type: q.trigger_type || undefined,
      notify_status: q.notify_status || undefined,
      receiver: q.receiver || undefined,
      sent_from: q.range && q.range[0] ? q.range[0] : undefined,
      sent_to: q.range && q.range[1] ? q.range[1] : undefined,
      page: q.page,
      size: q.size,
    });
    logs.value = d.list;
    logTotal.value = Number(d.total) || 0;
  } finally { logLoading.value = false; }
}
function resetLogs() {
  q.event_type = ''; q.trigger_type = ''; q.notify_status = ''; q.receiver = ''; q.range = null; q.page = 1;
  loadLogs();
}

// 详情抽屉
const detail = reactive({ show: false, row: null });
async function openDetail(row) {
  const d = await notifyLogDetail(row.id);
  detail.row = d;
  detail.show = true;
}
function copy(text) {
  navigator.clipboard.writeText(text || '')
    .then(() => ElMessage.success('已复制原文'))
    .catch(() => ElMessage.warning('复制失败，请手动选择复制'));
}
async function resend(row) {
  await ElMessageBox.confirm('确认按原文快照重发该条分发？重试次数 +1。', '重发确认', { type: 'warning' }).catch(() => {});
  try {
    await notifyResend(row.id);
    ElMessage.success('已重发');
    loadLogs();
    if (detail.show && detail.row && detail.row.id === row.id) openDetail(row);
  } catch (e) { /* 错误已由拦截器提示 */ }
}

// ==================== 分发配置 ====================
const cfgQ = reactive({ event_type: '' });
const configs = ref([]);
const cfgLoading = ref(false);

async function loadConfigs() {
  cfgLoading.value = true;
  try {
    const d = await listDispatchConfigs({ event_type: cfgQ.event_type || undefined });
    configs.value = d.list;
  } finally { cfgLoading.value = false; }
}
function visibleCount(c) { return (c.field_config || []).filter((f) => f.visible).length; }
function receiverCn(c) {
  if (!c.webhook) return '全局默认（企微直播线索推送）';
  return `自定义（webhook…${c.webhook.slice(-6)}）`;
}
async function toggleConfig(c) {
  await updateDispatchConfig(c.id, { enabled: !c.enabled, version: c.version });
  ElMessage.success(c.enabled ? '已停用' : '已启用');
  loadConfigs();
}
async function removeConfig(c) {
  await ElMessageBox.confirm(`确认删除分发配置「${c.name}」？历史分发日志将保留。`, '删除确认', { type: 'warning' }).catch(() => {});
  try {
    await deleteDispatchConfig(c.id);
    ElMessage.success('已删除');
    loadConfigs();
  } catch (e) { /* 错误已由拦截器提示 */ }
}
async function testConfig(c) {
  const d = await testDispatchConfig(c.id);
  if (d.status === 'SENT') ElMessage.success(`测试推送成功，已发送到「${d.receiver}」`);
  else if (d.status === 'SKIPPED') ElMessage.warning('未配置 Webhook，测试已跳过（已落日志）');
  else ElMessage.error(`测试推送失败：${d.error || '未知错误'}`);
  loadConfigs();
}

// ==================== 配置编辑器 ====================
const editor = reactive({
  show: false, id: null, step: 0, saving: false,
  form: { name: '', event_type: 'LEAD_NEW', webhook: '', enabled: true, version: 0, style_config: { ...DEFAULT_STYLE } },
  fields: [],
  checked: [],
});
const previewText = ref('');
const previewLoading = ref(false);
let catalog = [];

function normalizeEditorFields(cfgFields, catalogList) {
  const list = (cfgFields || []).map((f) => ({ key: f.key, label: f.label, visible: f.visible !== false, order: f.order ?? 0, alias: f.alias || '' }));
  const seen = new Set(list.map((f) => f.key));
  for (const f of catalogList) {
    if (!seen.has(f.key)) list.push({ key: f.key, label: f.label, visible: false, order: list.length, alias: '' });
  }
  return list;
}

async function openEditor(c) {
  editor.id = c ? c.id : null;
  editor.step = 0;
  editor.saving = false;
  if (c) {
    editor.form = {
      ...c,
      field_config: undefined,
      style_config: { ...DEFAULT_STYLE, ...(c.style_config || {}) },
    };
  } else {
    editor.form = { name: '', event_type: 'LEAD_NEW', webhook: '', enabled: true, version: 0, style_config: { ...DEFAULT_STYLE } };
  }
  const d = await getDispatchFields(editor.form.event_type);
  catalog = d.list;
  editor.fields = c ? normalizeEditorFields(c.field_config, d.list) : d.list.map((f, i) => ({ key: f.key, label: f.label, visible: true, order: i, alias: '' }));
  editor.checked = editor.fields.filter((f) => f.visible).map((f) => f.key);
  editor.show = true;
  refreshPreview();
}

async function onEventChange(et) {
  const d = await getDispatchFields(et);
  catalog = d.list;
  editor.fields = d.list.map((f, i) => ({ key: f.key, label: f.label, visible: true, order: i, alias: '' }));
  editor.checked = editor.fields.map((f) => f.key);
  refreshPreview();
}

function setFieldsAll(v) {
  editor.checked = v ? editor.fields.map((f) => f.key) : [];
  refreshPreview();
}
function resetFields() {
  editor.fields = catalog.map((f, i) => ({ key: f.key, label: f.label, visible: true, order: i, alias: '' }));
  editor.checked = editor.fields.map((f) => f.key);
  refreshPreview();
}

function nextStep() {
  if (editor.step === 0 && !editor.form.name.trim()) { ElMessage.warning('请填写配置名称'); return; }
  editor.step++;
}

function fieldConfigPayload() {
  return editor.fields.map((f, i) => ({ key: f.key, label: f.label, visible: editor.checked.includes(f.key), order: i, alias: f.alias || '' }));
}

async function saveConfig() {
  if (!editor.form.name.trim()) { editor.step = 0; ElMessage.warning('请填写配置名称'); return; }
  editor.saving = true;
  try {
    const body = {
      name: editor.form.name.trim(),
      event_type: editor.form.event_type,
      webhook: editor.form.webhook || '',
      enabled: editor.form.enabled,
      field_config: fieldConfigPayload(),
      style_config: editor.form.style_config,
      version: editor.form.version,
    };
    if (editor.id) await updateDispatchConfig(editor.id, body);
    else await createDispatchConfig(body);
    ElMessage.success(editor.id ? '配置已保存' : '配置已创建');
    editor.show = false;
    loadConfigs();
  } catch (e) { /* 错误已由拦截器提示 */ } finally { editor.saving = false; }
}

// 拖拽排序
let dragIdx = null;
function onDragStart(i) { dragIdx = i; }
function onDrop(i) {
  if (dragIdx == null || dragIdx === i) { dragIdx = null; return; }
  const arr = [...editor.fields];
  const [m] = arr.splice(dragIdx, 1);
  arr.splice(i, 0, m);
  editor.fields = arr.map((f, idx) => ({ ...f, order: idx }));
  dragIdx = null;
  refreshPreview();
}

// 实时预览（防抖）
let previewTimer = null;
function refreshPreview() {
  if (!editor.show) return;
  clearTimeout(previewTimer);
  previewTimer = setTimeout(async () => {
    previewLoading.value = true;
    try {
      const d = await previewDispatch({ event_type: editor.form.event_type, field_config: fieldConfigPayload(), style_config: editor.form.style_config });
      previewText.value = d.markdown;
    } catch (e) { previewText.value = ''; } finally { previewLoading.value = false; }
  }, 300);
}
watch(() => [editor.form.name, editor.form.event_type, editor.form.style_config, editor.checked, editor.fields], refreshPreview, { deep: true });
// 切换 Tab 自动刷新对应列表
watch(tab, (v) => { if (v === 'logs') loadLogs(); else if (v === 'configs') loadConfigs(); });

onMounted(() => { loadLogs(); loadConfigs(); });
</script>

<style scoped>
.cfg-card {
  border: 1px solid var(--line);
  border-radius: 10px;
  background: #FCFBFE;
  padding: 14px 16px;
  margin-bottom: 12px;
}
.cfg-row1 { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
.cfg-name { font-weight: 600; color: var(--brand); font-size: 15px; }
.cfg-meta { color: #6E6680; font-size: 12.5px; }
.cfg-ops { margin-top: 10px; border-top: 1px dashed #E4DEEB; padding-top: 8px; }
.d-item { display: flex; gap: 10px; margin-bottom: 10px; font-size: 13px; align-items: baseline; }
.d-k { color: #6E6680; flex-shrink: 0; width: 74px; }
.d-block { margin-top: 14px; }
.d-head { display: flex; justify-content: space-between; align-items: center; margin-bottom: 6px; color: #0e6e7e; }
.d-pre {
  background: #F4F1F7; border-radius: 8px; padding: 12px 14px; font-family: Consolas, monospace;
  font-size: 12.5px; color: #4A3B5E; white-space: pre-wrap; word-break: break-all; max-height: 320px; overflow: auto;
}
.tip { color: #6E6680; font-size: 12px; margin-left: 10px; }
.field-toolbar { display: flex; justify-content: space-between; align-items: center; margin-bottom: 10px; }
.field-list { display: grid; grid-template-columns: 1fr 1fr; gap: 8px 18px; }
.field-row {
  display: flex; align-items: center; gap: 8px; border: 1px solid #E4DEEB; border-radius: 8px;
  padding: 6px 10px; background: #fff; cursor: grab;
}
.field-row:active { cursor: grabbing; }
.drag-handle { color: #A29AAE; font-size: 14px; user-select: none; }
.f-label { color: #2B2333; min-width: 96px; display: inline-block; }
.editor-footer { display: flex; gap: 16px; align-items: stretch; }
.preview-box {
  flex: 1; background: #F4F1F7; border-radius: 10px; padding: 12px 14px;
  max-height: 300px; overflow: auto; min-height: 120px;
}
.preview-title { font-weight: 600; color: #0e6e7e; margin-bottom: 8px; font-size: 13px; }
.preview-pre { max-height: none; }
.footer-btns { display: flex; align-items: flex-end; gap: 8px; padding-bottom: 4px; }
</style>
