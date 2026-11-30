<template>
  <div>
    <PageHeader :title="'主播管理'">
      <template #actions>
        <el-button v-if="canWrite" type="primary" @click="openDialog()">新增主播</el-button>
      </template>
      <template #toolbar>
        <el-input v-model="q.keyword" placeholder="姓名/代号/手机号" clearable style="width: var(--ctl-md)" @keyup.enter="load" />
        <el-select v-model="q.anchor_status" placeholder="状态" clearable style="width: var(--ctl-sm)" @change="load">
          <el-option label="启用" value="ACTIVE" />
          <el-option label="停用" value="INACTIVE" />
        </el-select>
        <el-button type="primary" @click="load">查询</el-button>
      </template>
    </PageHeader>
    <div class="page-card">
    <el-table :data="list" size="default">
      <el-table-column prop="anchor_code" label="代号" width="100" />
      <el-table-column prop="anchor_name" label="姓名" min-width="100" />
      <el-table-column prop="nickname" label="昵称" width="100" />
      <el-table-column prop="phone" label="手机号" width="130" />
      <el-table-column prop="remark" label="备注" min-width="120" show-overflow-tooltip />
      <el-table-column prop="anchor_status" label="状态" width="90">
        <template #default="{ row }">
          <el-tag :type="row.anchor_status === 'ACTIVE' ? 'success' : 'info'" size="small">{{ anchorStatusLabel(row.anchor_status) }}</el-tag>
        </template>
      </el-table-column>
      <el-table-column prop="total_sessions" label="场次" width="70" />
      <el-table-column prop="total_lead" label="留资" width="70" />
      <el-table-column prop="total_spend" label="花费" width="100" />
      <el-table-column prop="cpl" label="单客成本" width="80">
        <template #default="{ row }">{{ row.cpl ?? '--' }}</template>
      </el-table-column>
      <el-table-column label="操作" width="170" fixed="right">
        <template #default="{ row }">
          <div class="tbl-ops">
            <el-button v-if="canWrite" class="op-edit" size="small" @click="openEdit(row)">编辑</el-button>
            <RowMore :items="rowMoreItems(row)" @command="(k) => onMoreCmd(row, k)" />
          </div>
        </template>
      </el-table-column>
    </el-table>
    <el-pagination v-model:current-page="page" :page-size="size" :total="total" layout="total, prev, pager, next" @current-change="load" />
    </div>

    <el-drawer v-model="dialog" :title="editId ? '编辑主播' : '新增主播'" size="520px" direction="rtl" destroy-on-close>
      <el-form :model="form" label-width="90px">
        <el-form-item label="代号" required><el-input v-model="form.anchor_code" /></el-form-item>
        <el-form-item label="姓名" required><el-input v-model="form.anchor_name" /></el-form-item>
        <el-form-item label="昵称"><el-input v-model="form.nickname" /></el-form-item>
        <el-form-item label="手机号" required><el-input v-model="form.phone" maxlength="11" /></el-form-item>
        <el-form-item label="备注"><el-input v-model="form.remark" type="textarea" :rows="3" /></el-form-item>
        <el-form-item v-if="!editId" label="平台"><el-select v-model="form.platform" style="width: 100%"><el-option v-for="p in PLATFORM_OPTIONS" :key="p" :label="plat(p)" :value="p" /></el-select></el-form-item>
        <el-form-item v-if="!editId" label="平台句柄"><el-input v-model="form.platform_handle" /></el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="dialog = false">取消</el-button>
        <el-button type="primary" :loading="saving" @click="save">保存</el-button>
      </template>
    </el-drawer>

    <el-drawer v-model="perfDrawer" title="主播绩效" size="560px">
      <div v-if="perf" class="metric-cards" style="grid-template-columns: repeat(3, 1fr)">
        <div class="metric-card"><div class="label">总场次</div><div class="value">{{ perf.total_sessions }}</div></div>
        <div class="metric-card"><div class="label">总留资</div><div class="value">{{ perf.total_lead }}</div></div>
        <div class="metric-card"><div class="label">总花费</div><div class="value">{{ perf.total_spend }}</div></div>
        <div class="metric-card"><div class="label">观看</div><div class="value">{{ perf.total_watch }}</div></div>
        <div class="metric-card"><div class="label">单客成本</div><div class="value">{{ perf.cpl ?? '--' }}</div></div>
      </div>
      <el-table :data="perf?.sessions || []" size="small">
        <el-table-column prop="session_id" label="场次" width="70" />
        <el-table-column prop="platform" label="平台" width="90" :formatter="pfm" />
        <el-table-column prop="start_at" label="时间" min-width="150"><template #default="{ row }">{{ fmtDateTime(row.start_at) }}</template></el-table-column>
        <el-table-column prop="lead_count" label="留资" width="70" />
        <el-table-column prop="spend_amount" label="花费" width="90" />
      </el-table>
    </el-drawer>
  </div>
</template>

<script setup>
import { ref, onMounted, computed } from 'vue';
import PageHeader from '../../components/PageHeader.vue';
import RowMore from '../../components/RowMore.vue';
import { useAuthStore } from '../../stores/auth';
import { listAnchors, createAnchor, updateAnchor, anchorStatus, anchorPerformance } from '../../api';
import { plat, PLATFORM_OPTIONS, anchorStatus as anchorStatusLabel } from '../../utils/plat';
import { fmtDateTime } from '../../utils/datetime';
import { ElMessage } from 'element-plus';

const pfm = (r, c, v) => plat(v);
const auth = useAuthStore();
const canWrite = computed(() => auth.roleCodes.some((r) => ['SUPER_ADMIN', 'OP_MANAGER', 'OPERATOR'].includes(r)));
const canManager = computed(() => auth.roleCodes.some((r) => ['SUPER_ADMIN', 'OP_MANAGER'].includes(r)));
const q = ref({ keyword: '', anchor_status: '' });
const list = ref([]);
const total = ref(0);
const page = ref(1);
const size = 20;
const dialog = ref(false);
const editId = ref(null);
const saving = ref(false);
const form = ref({});
const perfDrawer = ref(false);
const perf = ref(null);

async function load() {
  const d = await listAnchors({ ...q.value, page: page.value, size });
  list.value = d.list; total.value = d.total;
}
function openDialog() { editId.value = null; form.value = { anchor_code: '', anchor_name: '', nickname: '', phone: '', remark: '', platform: 'DOUYIN', platform_handle: '' }; dialog.value = true; }
function openEdit(row) {
  editId.value = row.id;
  form.value = {
    anchor_code: row.anchor_code, anchor_name: row.anchor_name, nickname: row.nickname || '',
    phone: row.phone, remark: row.remark || '', version: row.version,
  };
  dialog.value = true;
}
async function save() {
  saving.value = true;
  try {
    if (editId.value) {
      await updateAnchor(editId.value, { ...form.value, version: form.value.version });
      ElMessage.success('已更新');
    } else {
      await createAnchor(form.value);
      ElMessage.success('已新增');
    }
    dialog.value = false;
    load();
  } finally { saving.value = false; }
}
async function toggle(row) {
  await anchorStatus(row.id, { anchor_status: row.anchor_status === 'ACTIVE' ? 'INACTIVE' : 'ACTIVE', version: row.version });
  ElMessage.success('已更新');
  load();
}
async function showPerf(row) {
  perf.value = await anchorPerformance(row.id);
  perfDrawer.value = true;
}
// 行操作折叠：主=编辑；其余(绩效/停用启用)收进「更多」
function rowMoreItems(row) {
  const items = [];
  items.push({ key: 'perf', label: '绩效' });
  if (canManager.value) items.push({ key: 'toggle', label: row.anchor_status === 'ACTIVE' ? '停用' : '启用', danger: row.anchor_status === 'ACTIVE' });
  return items;
}
function onMoreCmd(row, k) {
  if (k === 'perf') showPerf(row);
  else if (k === 'toggle') toggle(row);
}
onMounted(load);
</script>
