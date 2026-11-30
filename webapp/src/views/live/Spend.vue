<template>
  <div>
    <PageHeader :title="'投流花费'">
      <template #actions>
        <el-button v-if="canManager" type="primary" @click="openDialog()">登记花费</el-button>
      </template>
      <template #toolbar>
        <el-input v-model="q.keyword" placeholder="场次关键字" clearable style="width: var(--ctl-sm)" @keyup.enter="load" />
        <el-select v-model="q.platform" multiple collapse-tags placeholder="平台（多选）" clearable style="width: var(--ctl-sm)" @change="load">
          <el-option v-for="p in PLATFORM_OPTIONS" :key="p" :label="plat(p)" :value="p" />
        </el-select>
        <el-select v-model="q.reconcile_status" multiple collapse-tags placeholder="对账状态（多选）" clearable style="width: var(--ctl-sm)" @change="load">
          <el-option v-for="s in ['PENDING','CONFIRMED','ADJUSTED','SETTLED']" :key="s" :label="spendStatus(s)" :value="s" />
        </el-select>
        <el-date-picker v-model="range" type="daterange" value-format="YYYY-MM-DD" @change="load" />
        <el-button type="primary" @click="load">查询</el-button>
      </template>
    </PageHeader>
    <div class="page-card">
    <el-table :data="list" size="default">
      <el-table-column type="index" label="序号" width="70" :index="seq" />
      <el-table-column label="日期" width="110"><template #default="{ row }">{{ String(row.spend_date || '').slice(0, 10) }}</template></el-table-column>
      <el-table-column label="实际开始时间" width="110"><template #default="{ row }">{{ hm(row.actual_start_at) }}</template></el-table-column>
      <el-table-column label="实际结束时间" width="110"><template #default="{ row }">{{ hm(row.actual_end_at) }}</template></el-table-column>
      <el-table-column prop="campaign_title" label="场次" min-width="140" show-overflow-tooltip />
      <el-table-column prop="platform" label="平台" width="90" :formatter="pfm" />
      <el-table-column prop="channel" label="渠道" width="100" />
      <el-table-column prop="receivable_amount" label="应付" width="100" />
      <el-table-column prop="paid_amount" label="实付" width="100"><template #default="{ row }">{{ row.paid_amount ?? '--' }}</template></el-table-column>
      <el-table-column prop="reconcile_status" label="对账状态" width="100">
        <template #default="{ row }"><el-tag :type="stType(row.reconcile_status)" size="small">{{ spendStatus(row.reconcile_status) }}</el-tag></template>
      </el-table-column>
      <el-table-column label="操作" width="200" fixed="right">
        <template #default="{ row }">
          <div class="tbl-ops">
            <template v-if="row.reconcile_status === 'SETTLED'">
              <el-button v-if="canManager" class="op-danger" size="small" @click="unsettle(row)">反核销</el-button>
              <el-button v-else size="small" text disabled>已锁账</el-button>
            </template>
            <template v-else>
              <el-button v-if="canManager" class="op-edit" size="small" @click="openEdit(row)">编辑</el-button>
              <el-button v-if="canManager" class="op-view" size="small" @click="settle(row)">核销</el-button>
            </template>
          </div>
        </template>
      </el-table-column>
    </el-table>
    <el-empty v-if="!list.length" description="暂无花费记录" :image-size="70" />
    <el-pagination v-model:current-page="page" :page-size="size" :total="total" layout="total, prev, pager, next" @current-change="load" />
    </div>

    <!-- 登记 / 编辑 花费抽屉 -->
    <el-drawer v-model="dialog" :title="editId ? '编辑花费' : '登记花费'" size="520px" direction="rtl" destroy-on-close>
      <el-form :model="form" label-width="110px">
        <el-form-item label="日期" required>
          <el-date-picker v-model="form.spend_date" type="date" value-format="YYYY-MM-DD" style="width: 100%" />
        </el-form-item>
        <el-form-item label="场次" required>
          <el-select v-model="form.session_id" filterable style="width: 100%" placeholder="选择场次（带出实际开播/下播时间）" @change="onPickSession">
            <el-option v-for="s in sessionOpts" :key="s.id" :label="sessLabel(s)" :value="s.id" />
          </el-select>
        </el-form-item>
        <el-form-item label="实际开始时间" required><el-time-picker v-model="form.actual_start_at" format="HH:mm" value-format="HH:mm" placeholder="选择时间" style="width: 100%" :clearable="false" /></el-form-item>
        <el-form-item label="实际结束时间" required><el-time-picker v-model="form.actual_end_at" format="HH:mm" value-format="HH:mm" placeholder="选择时间" style="width: 100%" :clearable="false" /></el-form-item>
        <el-form-item label="平台" required>
          <el-select v-model="form.platform" style="width: 100%"><el-option v-for="p in PLATFORM_OPTIONS" :key="p" :label="plat(p)" :value="p" /></el-select>
        </el-form-item>
        <el-form-item label="应付金额" required><el-input-number v-model="form.receivable_amount" :min="0.01" :precision="2" style="width: 100%" /></el-form-item>
        <el-form-item label="实付金额"><el-input-number v-model="form.paid_amount" :min="0" :precision="2" style="width: 100%" /></el-form-item>
        <el-form-item label="渠道"><el-input v-model="form.channel" placeholder="千川 / ADQ / 其他" /></el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="dialog = false">取消</el-button>
        <el-button type="primary" :loading="saving" @click="save">保存</el-button>
      </template>
    </el-drawer>
  </div>
</template>

<script setup>
import { ref, onMounted, computed } from 'vue';
import PageHeader from '../../components/PageHeader.vue';
import { useAuthStore } from '../../stores/auth';
import { listSpend, createSpend, updateSpend, spendSettle, spendUnsettle, listSessions } from '../../api';
import { plat, PLATFORM_OPTIONS, spendStatus } from '../../utils/plat';
import { ElMessage, ElMessageBox } from 'element-plus';

const pfm = (r, c, v) => plat(v);
const auth = useAuthStore();
const canManager = computed(() => auth.roleCodes.some((r) => ['SUPER_ADMIN', 'OP_MANAGER'].includes(r)));
const q = ref({ keyword: '', platform: [], reconcile_status: [] });
const range = ref(null);
const list = ref([]);
const total = ref(0);
const page = ref(1);
const seq = (i) => (page.value - 1) * size + i + 1;
const size = 20;
const dialog = ref(false);
const saving = ref(false);
const editId = ref(null);
const form = ref({});
const sessionOpts = ref([]);

function stType(s) { return { PENDING: 'warning', CONFIRMED: 'success', ADJUSTED: 'danger', SETTLED: 'primary' }[s] || 'info'; }
function hm(d) {
  if (!d) return '--';
  const dt = new Date(d);
  if (Number.isNaN(dt.getTime())) return String(d).slice(0, 16).replace('T', ' ');
  return `${String(dt.getHours()).padStart(2, '0')}:${String(dt.getMinutes()).padStart(2, '0')}`;
}
function dateOnly(d) {
  if (!d) return '';
  const dt = new Date(d);
  if (Number.isNaN(dt.getTime())) return String(d).slice(0, 10);
  return `${dt.getFullYear()}-${String(dt.getMonth() + 1).padStart(2, '0')}-${String(dt.getDate()).padStart(2, '0')}`;
}
const toFull = (d, h) => (h && d ? `${dateOnly(d)}T${h}:00` : null);
function sessLabel(s) {
  return `${dateOnly(s.start_at)} ${s.platform ? plat(s.platform) : ''} ${s.anchor_name || ''} ${s.campaign_title ? '·' + s.campaign_title : ''}`;
}
function onPickSession() {
  const s = sessionOpts.value.find((x) => x.id === form.value.session_id);
  if (!s) return;
  form.value.actual_start_at = hm(s.actual_start_at) === '--' ? hm(s.start_at) : hm(s.actual_start_at);
  form.value.actual_end_at = hm(s.actual_end_at) === '--' ? hm(s.end_at) : hm(s.actual_end_at);
  if (!form.value.platform) form.value.platform = s.platform || 'DOUYIN';
  if (!form.value.spend_date) form.value.spend_date = dateOnly(s.start_at) || dateOnly(s.actual_start_at);
}
async function load() {
  const d = await listSpend({
    keyword: q.value.keyword || undefined,
    platform: q.value.platform.length ? q.value.platform.join(',') : undefined,
    reconcile_status: q.value.reconcile_status.length ? q.value.reconcile_status.join(',') : undefined,
    dateFrom: range.value && range.value[0], dateTo: range.value && range.value[1], page: page.value, size,
  });
  list.value = d.list; total.value = d.total;
}
async function loadSessions() {
  try {
    const d = await listSessions({ page: 1, size: 200 });
    sessionOpts.value = d.list || [];
  } catch { sessionOpts.value = []; }
}
function openDialog() {
  editId.value = null;
  form.value = { spend_date: new Date().toISOString().slice(0, 10), session_id: undefined, actual_start_at: null, actual_end_at: null, platform: '', receivable_amount: undefined, paid_amount: undefined, channel: '' };
  dialog.value = true;
  loadSessions();
}
function openEdit(row) {
  editId.value = row.id;
  form.value = {
    spend_date: String(row.spend_date || '').slice(0, 10),
    session_id: row.session_id || undefined,
    actual_start_at: hm(row.actual_start_at) === '--' ? null : hm(row.actual_start_at),
    actual_end_at: hm(row.actual_end_at) === '--' ? null : hm(row.actual_end_at),
    platform: row.platform,
    receivable_amount: row.receivable_amount,
    paid_amount: row.paid_amount,
    channel: row.channel || '',
    version: row.version,
  };
  dialog.value = true;
  loadSessions();
}
async function save() {
  saving.value = true;
  try {
    const d = form.value.spend_date;
    const payload = {
      spend_date: d,
      session_id: form.value.session_id || undefined,
      actual_start_at: toFull(d, form.value.actual_start_at),
      actual_end_at: toFull(d, form.value.actual_end_at),
      platform: form.value.platform,
      receivable_amount: form.value.receivable_amount,
      paid_amount: form.value.paid_amount != null ? form.value.paid_amount : undefined,
      channel: form.value.channel || undefined,
    };
    if (editId.value) {
      await updateSpend(editId.value, { ...payload, version: form.value.version });
      ElMessage.success('已更新');
    } else {
      await createSpend(payload);
      ElMessage.success('已登记');
    }
    dialog.value = false;
    load();
  } finally { saving.value = false; }
}
async function settle(row) {
  const { value } = await ElMessageBox.confirm(`确认核销该笔花费？核销后将锁定金额不可再修改。`, '核销确认', { confirmButtonText: '核销', cancelButtonText: '取消', type: 'warning' }).catch(() => ({}));
  if (!value) return;
  await spendSettle(row.id);
  ElMessage.success('已核销（锁账）');
  load();
}
async function unsettle(row) {
  const { value } = await ElMessageBox.confirm(`确认反核销？反核销后该单可再次编辑。仅管理员可操作。`, '反核销确认', { confirmButtonText: '反核销', cancelButtonText: '取消', type: 'warning' }).catch(() => ({}));
  if (!value) return;
  await spendUnsettle(row.id);
  ElMessage.success('已反核销');
  load();
}
onMounted(load);
</script>
