<template>
  <div>
    <PageHeader :title="'模板管理'">
      <template #actions><el-button v-if="canManage" type="primary" @click="openDialog()">新建模板</el-button></template>
      <template #toolbar>
        <el-select v-model="q.template_type" placeholder="类型" clearable style="width: var(--ctl-sm)" @change="load">
          <el-option v-for="t in ['DAILY','WEEKLY','WEEKLY_LEADER','WEEKLY_CLIENT']" :key="t" :label="reportType(t)" :value="t" />
        </el-select>
        <el-button type="primary" @click="load">查询</el-button>
      </template>
    </PageHeader>
    <div class="page-card">
    <el-table :data="list" size="default">
      <el-table-column type="index" label="序号" width="70" />
      <el-table-column prop="template_name" label="模板名" min-width="160" />
      <el-table-column prop="template_type" label="类型" width="130">
        <template #default="{ row }"><el-tag size="small" effect="plain">{{ reportType(row.template_type) }}</el-tag></template>
      </el-table-column>
      <el-table-column prop="template_version" label="版本" width="70" />
      <el-table-column prop="template_status" label="状态" width="90">
        <template #default="{ row }"><el-tag :type="row.template_status === 'active' ? 'success' : 'info'" size="small">{{ row.template_status }}</el-tag></template>
      </el-table-column>
      <el-table-column prop="section_count" label="段落数" width="80" />
      <el-table-column prop="ref_count" label="引用数" width="80" />
      <el-table-column prop="missing_policy" label="缺值策略" width="100">
        <template #default="{ row }">{{ missingPolicy(row.missing_policy) }}</template>
      </el-table-column>
      <el-table-column label="操作" width="120" fixed="right">
        <template #default="{ row }">
          <div class="tbl-ops" v-if="canManage">
            <el-button class="op-edit" size="small" @click="openDialog(row)">编辑</el-button>
            <el-popconfirm title="确认删除该模板？" confirm-button-text="确认删除" cancel-button-text="取消" @confirm="del(row)">
              <template #reference><el-button class="op-danger" size="small">删除</el-button></template>
            </el-popconfirm>
          </div>
        </template>
      </el-table-column>
    </el-table>
    <el-empty v-if="!list.length" description="暂无模板" :image-size="70" />
    </div>

    <el-drawer v-model="dialog" :title="editId ? '编辑模板' : '新建模板'" size="520px" direction="rtl" destroy-on-close>
      <el-form :model="form" label-width="100px">
        <el-form-item label="模板名" required><el-input v-model="form.template_name" /></el-form-item>
        <el-form-item label="类型" required>
          <el-select v-model="form.template_type" style="width: 100%"><el-option v-for="t in ['DAILY','WEEKLY','WEEKLY_LEADER','WEEKLY_CLIENT']" :key="t" :label="t" :value="t" /></el-select>
        </el-form-item>
        <el-form-item label="缺值策略">
          <el-select v-model="form.missing_policy" style="width: 100%"><el-option v-for="s in ['NONE','USE_LAST','ZERO']" :key="s" :label="s" :value="s" /></el-select>
        </el-form-item>
      </el-form>
      <template #footer><el-button @click="dialog = false">取消</el-button><el-button type="primary" :loading="saving" @click="save">保存</el-button></template>
    </el-drawer>
  </div>
</template>

<script setup>
import { ref, onMounted, computed } from 'vue';
import PageHeader from '../../components/PageHeader.vue';
import { useAuthStore } from '../../stores/auth';
import { listTemplates, createTemplate, updateTemplate, deleteTemplate } from '../../api';
import { reportType, missingPolicy } from '../../utils/plat';
import { ElMessage } from 'element-plus';

const auth = useAuthStore();
const canManage = computed(() => auth.roleCodes.some((r) => ['SUPER_ADMIN', 'OP_MANAGER'].includes(r)));
const q = ref({ template_type: '' });
const list = ref([]);
const dialog = ref(false);
const editId = ref(null);
const saving = ref(false);
const form = ref({});

async function load() {
  const d = await listTemplates({ template_type: q.value.template_type || undefined });
  list.value = d.list;
}
function openDialog(row) {
  editId.value = row ? row.template_id : null;
  form.value = row
    ? { template_name: row.template_name, template_type: row.template_type, missing_policy: row.missing_policy || 'NONE', version: row.version, template_version: row.template_version }
    : { template_name: '', template_type: 'DAILY', missing_policy: 'NONE', section_list: [{ key: 'metrics', type: 'metric' }, { key: 'note', type: 'text' }], metric_config: {} };
  dialog.value = true;
}
async function save() {
  saving.value = true;
  try {
    if (editId.value) {
      await updateTemplate(editId.value, { template_name: form.value.template_name, template_type: form.value.template_type, missing_policy: form.value.missing_policy, expected_version: form.value.version });
      ElMessage.success('已更新');
    } else {
      await createTemplate(form.value);
      ElMessage.success('已创建');
    }
    dialog.value = false;
    load();
  } finally { saving.value = false; }
}
async function del(row) {
  await deleteTemplate(row.template_id);
  ElMessage.success('已删除');
  load();
}
onMounted(load);
</script>