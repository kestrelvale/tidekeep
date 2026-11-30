<template>
  <div>
    <PageHeader :title="'数据源接入'">
      <template #actions><el-button v-if="isSuper" type="primary" @click="openDialog()">注册连接器</el-button></template>
      <template #toolbar>
        <el-select v-model="q.platform" placeholder="平台" clearable style="width: var(--ctl-sm)" @change="load">
          <el-option v-for="p in PLATFORM_OPTIONS" :key="p" :label="plat(p)" :value="p" />
        </el-select>
        <el-input v-model="q.keyword" placeholder="名称搜索" clearable style="width: var(--ctl-sm)" @keyup.enter="load" />
        <el-select v-model="q.connector_status" placeholder="状态" clearable style="width: var(--ctl-sm)" @change="load">
          <el-option v-for="s in ['ACTIVE','DISABLED','AUTH_EXPIRED','ERROR']" :key="s" :label="connectorStatus(s)" :value="s" />
        </el-select>
        <el-button type="primary" @click="load">查询</el-button>
      </template>
    </PageHeader>
    <div class="page-card">
    <el-table :data="list" size="default">
      <el-table-column type="index" label="序号" width="70" />
      <el-table-column prop="platform" label="平台" width="100" :formatter="pfm" />
      <el-table-column prop="connector_name" label="名称" min-width="140" />
      <el-table-column prop="connector_type" label="类型" width="130" />
      <el-table-column prop="connector_status" label="状态" width="110">
        <template #default="{ row }"><el-tag :type="stType(row.connector_status)" size="small">{{ connectorStatus(row.connector_status) }}</el-tag></template>
      </el-table-column>
      <el-table-column prop="credential_account" label="账号(掩码)" width="130" />
      <el-table-column prop="last_check_error" label="最近检查" min-width="120">
        <template #default="{ row }">{{ row.last_check_error || '--' }}</template>
      </el-table-column>
      <el-table-column label="操作" width="170" fixed="right">
        <template #default="{ row }">
          <div class="tbl-ops">
            <template v-if="isSuper">
              <el-button class="op-edit" size="small" @click="test(row)">测试</el-button>
              <RowMore :items="rowMoreItems(row)" @command="(k) => onMoreCmd(row, k)" />
            </template>
            <el-button v-else size="small" text disabled>只读</el-button>
          </div>
        </template>
      </el-table-column>
    </el-table>
    <el-empty v-if="!list.length" description="暂无连接器" :image-size="70" />
    </div>

    <el-drawer v-model="dialog" title="注册连接器" size="520px" direction="rtl" destroy-on-close>
      <el-form :model="form" label-width="100px">
        <el-form-item label="平台" required>
          <el-select v-model="form.platform" style="width: 100%"><el-option v-for="p in PLATFORM_OPTIONS" :key="p" :label="plat(p)" :value="p" /></el-select>
        </el-form-item>
        <el-form-item label="名称" required><el-input v-model="form.connector_name" /></el-form-item>
        <el-form-item label="类型" required>
          <el-select v-model="form.connector_type" style="width: 100%"><el-option label="明源线索" value="MINGYUAN_LEAD" /><el-option label="明源直播" value="MINGYUAN_LIVE" /></el-select>
        </el-form-item>
        <el-form-item label="租户" required><el-input v-model="form.tenant_code" /></el-form-item>
        <el-form-item label="账号" required><el-input v-model="form.credential_account" /></el-form-item>
        <el-form-item label="密码" required><el-input v-model="form.credential_password" type="password" show-password /></el-form-item>
      </el-form>
      <template #footer><el-button @click="dialog = false">取消</el-button><el-button type="primary" :loading="saving" @click="save">保存（凭据加密入库）</el-button></template>
    </el-drawer>
  </div>
</template>

<script setup>
import { ref, onMounted, computed } from 'vue';
import PageHeader from '../../components/PageHeader.vue';
import RowMore from '../../components/RowMore.vue';
import { useAuthStore } from '../../stores/auth';
import { listConnectors, createConnector, testConnector, enableConnector, disableConnector, revealCredential } from '../../api';
import { plat, PLATFORM_OPTIONS, connectorStatus } from '../../utils/plat';
import { ElMessage } from 'element-plus';

const pfm = (r, c, v) => plat(v);
const auth = useAuthStore();
const isSuper = computed(() => auth.isSuper);
const q = ref({ platform: '', keyword: '', connector_status: '' });
const list = ref([]);
const dialog = ref(false);
const saving = ref(false);
const form = ref({});

function stType(s) { return { ACTIVE: 'success', DISABLED: 'info', ERROR: 'danger', AUTH_EXPIRED: 'warning' }[s] || 'info'; }
async function load() {
  const d = await listConnectors({ platform: q.value.platform || undefined, keyword: q.value.keyword || undefined, connector_status: q.value.connector_status || undefined });
  list.value = d.list;
}
function openDialog() { form.value = { platform: 'DOUYIN', connector_name: '', connector_type: 'MINGYUAN_LEAD', tenant_code: '', credential_account: '', credential_password: '' }; dialog.value = true; }
async function save() {
  saving.value = true;
  try {
    await createConnector(form.value);
    ElMessage.success('已注册（凭据 AES-256-GCM 加密）');
    dialog.value = false;
    load();
  } finally { saving.value = false; }
}
async function test(row) {
  const d = await testConnector(row.id);
  ElMessage[d.success ? 'success' : 'error'](d.success ? '连接正常' : (d.last_check_error || '连接失败'));
  load();
}
async function toggle(row) {
  if (row.enabled) await disableConnector(row.id); else await enableConnector(row.id);
  ElMessage.success('已更新');
  load();
}
async function reveal(row) {
  const d = await revealCredential(row.id);
  ElMessageBoxAlert(`账号：${d.account}\n租户：${d.tenant_code}`, '凭据（8 秒后自动掩码）');
}
function ElMessageBoxAlert(msg, title) {
  import('element-plus').then(({ ElMessageBox }) => ElMessageBox.alert(msg, title, { confirmButtonText: '我已知晓' }));
}
// 行操作折叠：主=测试；其余(停用/启用、解密查看)收进「更多」
function rowMoreItems(row) {
  const items = [];
  items.push({ key: 'toggle', label: row.enabled ? '停用' : '启用', danger: row.enabled });
  items.push({ key: 'reveal', label: '解密查看' });
  return items;
}
function onMoreCmd(row, k) {
  if (k === 'toggle') toggle(row);
  else if (k === 'reveal') reveal(row);
}
onMounted(load);
</script>
