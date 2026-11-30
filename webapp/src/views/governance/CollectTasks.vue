<template>
  <div>
    <PageHeader :title="'采集任务'">
      <template #actions><el-button v-if="isSuper" type="primary" @click="openDialog()">新建任务</el-button></template>
      <template #toolbar>
        <el-select v-model="q.platform" placeholder="平台" clearable style="width: var(--ctl-sm)" @change="load">
          <el-option v-for="p in PLATFORM_OPTIONS" :key="p" :label="plat(p)" :value="p" />
        </el-select>
        <el-select v-model="q.collect_task_status" placeholder="任务状态" clearable style="width: var(--ctl-sm)" @change="load">
          <el-option v-for="s in ['IDLE','RUNNING','SUCCESS','PARTIAL','FAILED','WAIT_VERIFY']" :key="s" :label="taskLabel(s)" :value="s" />
        </el-select>
        <el-button type="primary" @click="load">查询</el-button>
      </template>
    </PageHeader>
    <div class="page-card">
    <el-table :data="list" size="default">
      <el-table-column type="index" label="序号" width="70" />
      <el-table-column prop="task_name" label="任务名" min-width="150" />
      <el-table-column label="平台" min-width="130">
        <template #default="{ row }">
          <el-tag v-for="(p, i) in (row.platforms && row.platforms.length ? row.platforms : [row.platform])" :key="i" size="small" effect="plain" style="margin-right: 4px">{{ plat(p) }}</el-tag>
        </template>
      </el-table-column>
      <el-table-column prop="collect_object" label="对象" width="90" />
      <el-table-column label="调度" min-width="130">
        <template #default="{ row }">{{ schedText(row) }}</template>
      </el-table-column>
      <el-table-column label="周期" min-width="110">
        <template #default="{ row }">{{ schedPeriod(row) }}</template>
      </el-table-column>
      <el-table-column prop="schedule_status" label="启停" width="90">
        <template #default="{ row }"><el-tag :type="schedType(row.schedule_status)" size="small">{{ schedLabel(row.schedule_status) }}</el-tag></template>
      </el-table-column>
      <el-table-column prop="collect_task_status" label="任务状态" width="110">
        <template #default="{ row }"><el-tag :type="taskType(row.collect_task_status)" size="small">{{ taskLabel(row.collect_task_status) }}</el-tag></template>
      </el-table-column>
      <el-table-column prop="last_fetched" label="本次抓取" width="90" />
      <el-table-column prop="last_inserted" label="本次入库" width="90" />
      <el-table-column prop="last_dedup" label="本次去重" width="90" />
      <el-table-column label="抓取时间" min-width="150"><template #default="{ row }">{{ fmtTime(row.last_fetch_time) }}</template></el-table-column>
      <el-table-column label="异常原因" min-width="180">
        <template #default="{ row }">
          <el-tooltip :disabled="!row.last_error && !row.last_result" placement="top" :content="(row.last_error || row.last_result || statusExplain(row))">
            <span :class="{ 'err-text': row.last_batch_status === 'FAILED' }">{{ statusExplain(row) }}</span>
          </el-tooltip>
        </template>
      </el-table-column>
      <el-table-column label="操作" width="180" fixed="right">
        <template #default="{ row }">
          <div class="tbl-ops">
            <template v-if="isSuper">
              <el-button class="op-primary" size="small" @click="run(row)">立即执行</el-button>
              <RowMore :items="rowMoreItems(row)" @command="(k) => onMoreCmd(row, k)" />
            </template>
            <el-button v-else size="small" text disabled>只读</el-button>
          </div>
        </template>
      </el-table-column>
    </el-table>
    <el-empty v-if="!list.length" description="暂无采集任务" :image-size="70" />
    </div>

    <el-drawer v-model="dialog" :title="editId ? '编辑采集任务' : '新建采集任务'" size="520px" direction="rtl" destroy-on-close>
      <el-form :model="form" label-width="110px">
        <el-form-item label="连接器ID" required><el-input-number v-model="form.connector_id" :min="1" style="width: 100%" /></el-form-item>
        <el-form-item label="任务名" required><el-input v-model="form.task_name" /></el-form-item>
        <el-form-item label="平台" required>
          <el-select v-model="form.platforms" multiple collapse-tags placeholder="选择平台（可多选，一个场次多平台同时直播）" style="width: 100%">
            <el-option v-for="p in PLATFORM_OPTIONS" :key="p" :label="plat(p)" :value="p" />
          </el-select>
        </el-form-item>
        <el-form-item label="采集对象" required>
          <el-select v-model="form.collect_object" style="width: 100%"><el-option label="线索" value="LEAD" /><el-option label="场次指标" value="SESSION" /></el-select>
        </el-form-item>
        <el-form-item label="采集规则" required>
          <el-select v-model="form.collect_rule" style="width: 100%" @change="onRuleChange">
            <el-option label="即时触发" value="IMMEDIATE" />
            <el-option label="定时触发" value="SCHEDULED" />
            <el-option label="按每场直播的计划结束时间延后触发" value="AFTER_SESSION_END" />
          </el-select>
        </el-form-item>
        <template v-if="form.collect_rule === 'SCHEDULED'">
          <el-form-item label="调度类型" required>
            <el-select v-model="form.schedule_type" style="width: 100%"><el-option label="间隔(分钟)" value="INTERVAL" /><el-option label="Cron" value="CRON" /></el-select>
          </el-form-item>
          <el-form-item v-if="form.schedule_type === 'INTERVAL'" label="间隔分钟" required><el-input-number v-model="form.schedule_interval_min" :min="10" style="width: 100%" /></el-form-item>
          <el-form-item v-else label="Cron" required><el-input v-model="form.schedule_cron" placeholder="如 0 */30 * * * ?" /></el-form-item>
        </template>
        <el-form-item v-else-if="form.collect_rule === 'AFTER_SESSION_END'" label="延后分钟数" required>
          <el-input-number v-model="form.delay_min" :min="1" style="width: 100%" />
          <div style="color: var(--ink-3); font-size: 12px; line-height: 18px; margin-top: 4px; width: 100%">每场直播按「计划结束时间」延后该分钟数后自动抓取一次</div>
        </el-form-item>
        <el-form-item v-else label="执行方式">
          <span style="color: var(--ink-2)">保存后立即抓取一次，后续由「立即执行」按钮手动触发</span>
        </el-form-item>
      </el-form>
      <template #footer><el-button @click="dialog = false">取消</el-button><el-button type="primary" :loading="saving" @click="save">保存</el-button></template>
    </el-drawer>

    <el-drawer v-model="histDrawer" title="采集批次历史" size="600px">
      <el-table :data="history" size="small">
        <el-table-column prop="batch_id" label="批次" width="80" />
        <el-table-column prop="batch_status" label="状态" width="100"><template #default="{ row }"><el-tag :type="taskType(row.batch_status)" size="small">{{ taskLabel(row.batch_status) }}</el-tag></template></el-table-column>
        <el-table-column prop="fetched_count" label="本次抓取" width="80" />
        <el-table-column prop="inserted_count" label="本次入库" width="80" />
        <el-table-column prop="dedup_count" label="本次去重" width="80" />
        <el-table-column prop="batch_started_at" label="抓取时间" min-width="150"><template #default="{ row }">{{ fmtTime(row.batch_started_at) }}</template></el-table-column>
        <el-table-column label="异常原因" min-width="180">
          <template #default="{ row }">
            <el-tooltip :disabled="!row.error_log" placement="top" :content="(row.error_log || statusExplain(row))">
              <span :class="{ 'err-text': row.batch_status === 'FAILED' }">{{ statusExplain(row) }}</span>
            </el-tooltip>
          </template>
        </el-table-column>
      </el-table>
    </el-drawer>
  </div>
</template>

<script setup>
import { ref, onMounted, computed } from 'vue';
import PageHeader from '../../components/PageHeader.vue';
import RowMore from '../../components/RowMore.vue';
import { useAuthStore } from '../../stores/auth';
import { listCollectTasks, createCollectTask, updateCollectTask, runCollectTask, collectTaskHistory } from '../../api';
import { plat, PLATFORM_OPTIONS, scheduleType } from '../../utils/plat';
import { fmtDateTime } from '../../utils/datetime';
import { ElMessage } from 'element-plus';

const auth = useAuthStore();
const isSuper = computed(() => auth.isSuper);
const q = ref({ platform: '', collect_task_status: '' });
const list = ref([]);
const dialog = ref(false);
const editId = ref(null);
const saving = ref(false);
const form = ref({});
const histDrawer = ref(false);
const history = ref([]);

function taskType(s) { return { IDLE: 'info', RUNNING: 'primary', SUCCESS: 'success', PARTIAL: 'warning', FAILED: 'danger', WAIT_VERIFY: 'warning' }[s] || 'info'; }
// 启停/任务状态 中文映射。数据库 CHECK 仅允许 ENABLED/PAUSED，『停用』即 PAUSED。
const SCHED_LABEL = { ENABLED: '启用', PAUSED: '停用' };
const TASK_LABEL = { IDLE: '空闲', RUNNING: '运行中', SUCCESS: '成功', PARTIAL: '部分成功', FAILED: '失败', WAIT_VERIFY: '待验证' };
const schedLabel = (s) => SCHED_LABEL[s] || s || '--';
const schedType = (s) => ({ ENABLED: 'success', PAUSED: 'info' }[s] || 'info');
// 采集规则展示：调度方式 + 周期（按场次计划结束延后 / 即时触发）
function schedText(row) {
  const rule = row.collect_rule || 'SCHEDULED';
  if (rule === 'IMMEDIATE') return '即时触发';
  if (rule === 'AFTER_SESSION_END') return `场次结束后 ${row.delay_min ?? 0} 分钟`;
  return scheduleType(row.schedule_type);
}
function schedPeriod(row) {
  const rule = row.collect_rule || 'SCHEDULED';
  if (rule === 'IMMEDIATE') return '手动触发';
  if (rule === 'AFTER_SESSION_END') return `延后 ${row.delay_min ?? 0} 分钟`;
  return row.schedule_cron || (row.schedule_interval_min ? `${row.schedule_interval_min}min` : '—');
}
function onRuleChange() {
  if (form.value.collect_rule === 'AFTER_SESSION_END' && !form.value.delay_min) form.value.delay_min = 30;
  if (form.value.collect_rule === 'SCHEDULED' && !form.value.schedule_type) form.value.schedule_type = 'INTERVAL';
}
const taskLabel = (s) => TASK_LABEL[s] || s || '--';
// 异常原因/结果展示：失败显示错误原因；成功/部分成功显示本次批次结果摘要（便于判断数据是否真正入库）
function statusExplain(row) {
  const st = row.last_batch_status || row.batch_status;
  if (st === 'FAILED') return row.last_error || row.error_log ? String(row.last_error || row.error_log).slice(0, 60) : '采集失败（详见下方）';
  if (st === 'WAIT_VERIFY') return '遇验证码，待人工录入';
  const brief = row.last_result || row.summary;
  if (st === 'PARTIAL') return brief ? String(brief).slice(0, 60) : '抓取成功但无新增或更新（数据已是最新）';
  if (st === 'SUCCESS') return brief ? String(brief).slice(0, 60) : '抓取成功';
  if (st === 'RUNNING') return '执行中..';
  return '—';
}
const fmtTime = (v) => fmtDateTime(v);
async function load() {
  const d = await listCollectTasks({ platform: q.value.platform || undefined, collect_task_status: q.value.collect_task_status || undefined });
  list.value = d.list;
}
function openDialog() {
  editId.value = null;
  form.value = { connector_id: 1, task_name: '', platforms: ['DOUYIN'], collect_object: 'LEAD', collect_rule: 'SCHEDULED', schedule_type: 'INTERVAL', schedule_interval_min: 30, schedule_cron: '', delay_min: 30 };
  dialog.value = true;
}
function openEdit(row) {
  editId.value = row.id;
  form.value = {
    connector_id: row.connector_id, task_name: row.task_name,
    platforms: row.platforms && row.platforms.length ? [...row.platforms] : [row.platform],
    collect_object: row.collect_object, collect_rule: row.collect_rule || 'SCHEDULED',
    schedule_type: row.schedule_type, schedule_interval_min: row.schedule_interval_min,
    schedule_cron: row.schedule_cron, delay_min: row.delay_min ?? 30,
    schedule_status: row.schedule_status, version: row.version
  };
  dialog.value = true;
}
async function save() {
  saving.value = true;
  try {
    if (editId.value) {
      await updateCollectTask(editId.value, form.value);
      ElMessage.success('已更新');
    } else {
      await createCollectTask(form.value);
      ElMessage.success('已创建，调度器将自动拾取');
    }
    dialog.value = false;
    load();
  } finally { saving.value = false; }
}
async function run(row) {
  const d = await runCollectTask(row.id);
  ElMessage.success(d.hint || `已触发执行：${d.task_status}`);
  load();
}
async function toggleSched(row) {
  const next = row.schedule_status === 'ENABLED' ? 'PAUSED' : 'ENABLED';
  await updateCollectTask(row.id, { schedule_status: next, version: row.version });
  ElMessage.success(next === 'ENABLED' ? '已启用（恢复定时轮询）' : '已停用（暂停定时轮询）');
  load();
}
async function showHistory(row) {
  const d = await collectTaskHistory(row.id);
  history.value = d.list;
  histDrawer.value = true;
}
// 行操作折叠：主=立即执行；其余(停用/启用/编辑/历史)收进「更多」
function rowMoreItems(row) {
  const items = [];
  items.push({ key: 'toggle', label: row.schedule_status === 'ENABLED' ? '停用' : '启用', danger: row.schedule_status === 'ENABLED' });
  items.push({ key: 'edit', label: '编辑' });
  items.push({ key: 'history', label: '历史' });
  return items;
}
function onMoreCmd(row, k) {
  if (k === 'toggle') toggleSched(row);
  else if (k === 'edit') openEdit(row);
  else if (k === 'history') showHistory(row);
}
onMounted(load);
</script>

<style scoped>
.err-text { color: #f56c6c; }
</style>
