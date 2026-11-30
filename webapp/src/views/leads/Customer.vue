<template>
  <div>
    <PageHeader title="客户档案" :back="true" @back="goBack">
        <template #actions>
          <el-tag v-if="c.is_important" type="warning" size="small">重要客户</el-tag>
          <el-button size="small" type="warning" plain @click="tagDialog = true">打标签</el-button>
          <el-button v-if="canMerge" size="small" type="danger" plain @click="mergeDialog = true">客户合并</el-button>
        </template>
      </PageHeader>
      <el-descriptions :column="4" border>
        <el-descriptions-item label="姓名">{{ c.primary_name }}</el-descriptions-item>
        <el-descriptions-item label="手机号">{{ c.primary_phone }}</el-descriptions-item>
        <el-descriptions-item label="平台">{{ (c.platform_names || []).join(' / ') || '--' }}</el-descriptions-item>
        <el-descriptions-item label="线索数">{{ c.lead_count }}</el-descriptions-item>
        <el-descriptions-item label="跟进次数">{{ c.total_follow_count }}</el-descriptions-item>
        <el-descriptions-item label="累计成交">{{ c.total_turnover_amount ?? '--' }}</el-descriptions-item>
        <el-descriptions-item label="备注">{{ c.remark || '--' }}</el-descriptions-item>
        <el-descriptions-item label="标签">
          <el-tag v-for="t in c.tags || []" :key="t" size="small" style="margin-right: 4px">{{ t }}</el-tag>
        </el-descriptions-item>
      </el-descriptions>

    <div style="display: grid; grid-template-columns: 1fr 1.2fr; gap: 14px">
      <div class="page-card">
        <h3 class="page-title">关联线索</h3>
        <el-table :data="c.leads || []" size="small">
          <el-table-column type="index" label="序号" width="70" />
          <el-table-column prop="customer_name" label="客户" min-width="80" />
          <el-table-column label="状态" width="100"><template #default="{ row }">{{ leadStatus(row.lead_status) }}</template></el-table-column>
          <el-table-column label="平台" width="90"><template #default="{ row }">{{ plat(row.platform) }}</template></el-table-column>
        </el-table>
        <el-empty v-if="!(c.leads || []).length" description="无关联线索" :image-size="60" />
      </div>
      <div class="page-card">
        <h3 class="page-title">沟通时间线</h3>
        <el-timeline>
          <el-timeline-item v-for="f in c.timeline || []" :key="f.id" :timestamp="fmtDateTime(f.follow_time)" placement="top">
            <b>{{ f.follow_type }}</b> · {{ f.followed_by_name }}<div>{{ f.follow_content }}</div>
          </el-timeline-item>
        </el-timeline>
        <el-empty v-if="!(c.timeline || []).length" description="暂无沟通记录" :image-size="60" />
      </div>
    </div>

    <el-dialog v-model="tagDialog" title="打标签" width="420px">
      <el-form label-width="70px">
        <el-form-item label="标签"><el-input v-model="newTag" @keyup.enter="addTag" placeholder="输入后回车添加" /></el-form-item>
        <el-form-item label="现有">
          <el-tag v-for="t in c.tags || []" :key="t" closable @close="removeTag(t)" style="margin-right: 6px">{{ t }}</el-tag>
        </el-form-item>
      </el-form>
      <template #footer><el-button @click="tagDialog = false">关闭</el-button><el-button type="primary" @click="saveTags">保存</el-button></template>
    </el-dialog>

    <el-dialog v-model="mergeDialog" title="客户合并" width="420px">
      <el-form label-width="90px">
        <el-form-item label="被合并客户ID"><el-input-number v-model="slaveId" :min="1" style="width: 100%" /></el-form-item>
        <el-form-item label="合并依据"><el-input v-model="mergeReason" type="textarea" /></el-form-item>
      </el-form>
      <template #footer><el-button type="danger" plain @click="mergeDialog = false">取消</el-button><el-button type="danger" @click="doMerge">确认合并</el-button></template>
    </el-dialog>
  </div>
</template>

<script setup>
import { ref, onMounted, computed } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import PageHeader from '../../components/PageHeader.vue';
import { useAuthStore } from '../../stores/auth';
import { getCustomer, customerTags, mergeCustomer } from '../../api';
import { fmtDateTime } from '../../utils/datetime';
import { plat, leadStatus } from '../../utils/plat';
import { ElMessage, ElMessageBox } from 'element-plus';

const route = useRoute();
const router = useRouter();
const auth = useAuthStore();
const id = route.params.id;
const c = ref({});
const canMerge = computed(() => auth.roleCodes.some((r) => ['SUPER_ADMIN', 'OP_MANAGER'].includes(r)));
const tagDialog = ref(false);
const newTag = ref('');
const mergeDialog = ref(false);
const slaveId = ref(null);
const mergeReason = ref('');

async function load() { c.value = await getCustomer(id); }
function addTag() {
  if (!newTag.value) return;
  c.value.tags = [...(c.value.tags || []), newTag.value];
  newTag.value = '';
}
async function removeTag(t) { c.value.tags = (c.value.tags || []).filter((x) => x !== t); }
async function saveTags() {
  await customerTags(id, { tags_add: c.value.tags || [] });
  ElMessage.success('已保存');
  tagDialog.value = false;
}
async function doMerge() {
  await ElMessageBox.confirm('合并后 slave 客户将归档，确认？', '二次确认', { type: 'warning' });
  await mergeCustomer(id, { slave_customer_id: slaveId.value, merge_reason: mergeReason.value, confirm: true });
  ElMessage.success('已合并');
  mergeDialog.value = false;
  load();
}
function goBack() { router.back(); }
onMounted(load);
</script>
