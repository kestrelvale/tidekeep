<template>
  <div>
    <PageHeader :title="'知识库'">
      <template #actions><el-button v-if="canWrite" type="primary" @click="openDialog()">新建文档</el-button></template>
      <template #toolbar>
        <el-input v-model="q.keyword" placeholder="标题/内容搜索" clearable style="width: var(--ctl-md)" @keyup.enter="load" />
        <el-select v-model="q.knowledge_type" placeholder="类型" clearable style="width: var(--ctl-sm)" @change="load">
          <el-option label="FAQ" value="FAQ" />
          <el-option label="话术" value="TALK_SCRIPT" />
        </el-select>
        <el-button type="primary" @click="load">查询</el-button>
      </template>
    </PageHeader>
    <div class="page-card">
    <el-table :data="list" size="default">
      <el-table-column type="index" label="序号" width="70" />
      <el-table-column prop="knowledge_type" label="类型" width="120">
        <template #default="{ row }"><el-tag size="small" effect="plain">{{ row.knowledge_type }}</el-tag></template>
      </el-table-column>
      <el-table-column prop="title" label="标题" min-width="160" />
      <el-table-column prop="content" label="内容摘要" min-width="220" />
      <el-table-column prop="knowledge_status" label="状态" width="100">
        <template #default="{ row }"><el-tag :type="row.knowledge_status === 'PUBLISHED' ? 'success' : 'info'" size="small">{{ knowledgeStatus(row.knowledge_status) }}</el-tag></template>
      </el-table-column>
      <el-table-column prop="published_at" label="发布时间" width="160"><template #default="{ row }">{{ fmtDateTime(row.published_at) }}</template></el-table-column>
    </el-table>
    <el-empty v-if="!list.length" description="暂无知识文档" :image-size="70" />
    </div>

    <el-drawer v-model="dialog" title="新建知识文档" size="560px" direction="rtl" destroy-on-close>
      <el-form :model="form" label-width="90px">
        <el-form-item label="类型" required>
          <el-select v-model="form.knowledge_type" style="width: 100%"><el-option label="FAQ" value="FAQ" /><el-option label="话术" value="TALK_SCRIPT" /></el-select>
        </el-form-item>
        <el-form-item label="标题" required><el-input v-model="form.title" /></el-form-item>
        <el-form-item label="正文" required><el-input v-model="form.content" type="textarea" :rows="5" /></el-form-item>
        <el-form-item label="状态">
          <el-select v-model="form.knowledge_status" style="width: 100%"><el-option label="草稿" value="DRAFT" /><el-option label="发布" value="PUBLISHED" /></el-select>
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
import { listKnowledge, createKnowledge } from '../../api';
import { knowledgeStatus } from '../../utils/plat';
import { fmtDateTime } from '../../utils/datetime';
import { ElMessage } from 'element-plus';

const auth = useAuthStore();
const canWrite = computed(() => auth.roleCodes.some((r) => ['SUPER_ADMIN', 'OP_MANAGER', 'OPERATOR'].includes(r)));
const q = ref({ keyword: '', knowledge_type: '' });
const list = ref([]);
const dialog = ref(false);
const saving = ref(false);
const form = ref({});

async function load() {
  const d = await listKnowledge({ keyword: q.value.keyword || undefined, knowledge_type: q.value.knowledge_type || undefined });
  list.value = d.list;
}
function openDialog() { form.value = { knowledge_type: 'FAQ', title: '', content: '', knowledge_status: 'DRAFT' }; dialog.value = true; }
async function save() {
  saving.value = true;
  try {
    await createKnowledge(form.value);
    ElMessage.success('已保存');
    dialog.value = false;
    load();
  } finally { saving.value = false; }
}
onMounted(load);
</script>
