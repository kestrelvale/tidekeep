<template>
  <div>
    <PageHeader :back="true" :title="'场次详情 #' + id" @back="goBack" />
    <div class="page-card" style="margin-bottom: 14px">
      <el-descriptions :column="4" border>
        <el-descriptions-item label="平台">{{ plat(s.platform) }}</el-descriptions-item>
        <el-descriptions-item label="主播">{{ s.anchor_name }}</el-descriptions-item>
        <el-descriptions-item label="状态">
          <el-tag :type="STATUS_TYPE[statusByTime(s)]" size="small">{{ STATUS_LABEL[statusByTime(s)] }}</el-tag>
        </el-descriptions-item>
        <el-descriptions-item label="时间">{{ loc(s.start_at) }} ~ {{ loc(s.end_at) }}</el-descriptions-item>
      </el-descriptions>
    </div>

    <div class="metric-cards">
      <div class="metric-card"><div class="label">观看人次</div><div class="value">{{ s.kpis?.watch_count ?? '--' }}</div></div>
      <div class="metric-card"><div class="label">观看人数</div><div class="value">{{ s.kpis?.viewer_count ?? '--' }}</div></div>
      <div class="metric-card"><div class="label">新增粉丝</div><div class="value">{{ s.kpis?.add_fans ?? '--' }}</div></div>
      <div class="metric-card"><div class="label">峰值在线</div><div class="value">{{ s.kpis?.peak_online ?? '--' }}</div></div>
      <div class="metric-card"><div class="label">留资 / 转化</div><div class="value">{{ s.derived?.lead_count ?? 0 }}</div><div class="sub">转化 {{ s.derived?.conversion_count ?? 0 }}</div></div>
      <div class="metric-card"><div class="label">单客成本 / ROI</div><div class="value">{{ s.derived?.cpl ?? '--' }}</div><div class="sub">ROI {{ s.derived?.roi ?? '--' }}</div></div>
    </div>

    <div style="display: grid; grid-template-columns: 1fr 1fr; gap: 14px">
      <div class="page-card">
        <h3 class="page-title">留资列表</h3>
        <el-table :data="s.leads || []" size="small">
          <el-table-column type="index" label="序号" width="70" />
          <el-table-column prop="lead_name" label="客户" min-width="90" />
          <el-table-column prop="phone" label="手机号" width="120" />
          <el-table-column prop="lead_status" label="状态" width="110">
            <template #default="{ row }">{{ leadStatus(row.lead_status) }}</template>
          </el-table-column>
        </el-table>
        <el-empty v-if="!(s.leads || []).length" description="暂无留资" :image-size="60" />
      </div>
      <div class="page-card">
        <h3 class="page-title">
          花费明细
          <el-button v-if="canManager && s.status === 'ENDED'" size="small" type="primary" style="margin-left: auto" @click="openSpend">登记花费</el-button>
        </h3>
        <el-table :data="s.spend || []" size="small">
          <el-table-column prop="channel" label="渠道" width="110" />
          <el-table-column prop="amount" label="应付" width="100" />
          <el-table-column prop="paid_amount" label="实付" width="100">
            <template #default="{ row }">{{ row.paid_amount ?? '--' }}</template>
          </el-table-column>
          <el-table-column prop="spend_status" label="状态" width="110">
            <template #default="{ row }">{{ spendStatus(row.spend_status) }}</template>
          </el-table-column>
        </el-table>
        <el-empty v-if="!(s.spend || []).length" description="暂无花费单" :image-size="60" />
      </div>
    </div>

    <div v-if="canWrite && s.status === 'ENDED'" class="page-card" style="margin-top: 14px">
      <h3 class="page-title">缺失指标回填</h3>
      <el-form inline>
        <el-form-item label="观看人次"><el-input-number v-model="fill.watch_count" :min="0" /></el-form-item>
        <el-form-item label="观看人数"><el-input-number v-model="fill.viewer_count" :min="0" /></el-form-item>
        <el-form-item label="新增粉丝"><el-input-number v-model="fill.add_fans" :min="0" /></el-form-item>
        <el-form-item label="峰值在线"><el-input-number v-model="fill.peak_online" :min="0" /></el-form-item>
        <el-form-item label="评论数"><el-input-number v-model="fill.comment_count" :min="0" /></el-form-item>
        <el-button type="primary" @click="doFill">提交回填</el-button>
      </el-form>
    </div>

    <el-dialog v-model="spendDialog" title="登记花费" width="460px">
      <el-form :model="spForm" label-width="90px">
        <el-form-item label="平台"><el-select v-model="spForm.platform" style="width: 100%"><el-option v-for="p in PLATFORM_OPTIONS" :key="p" :label="plat(p)" :value="p" /></el-select></el-form-item>
        <el-form-item label="应付金额" required><el-input-number v-model="spForm.receivable_amount" :min="0.01" :precision="2" style="width: 100%" /></el-form-item>
        <el-form-item label="实付金额"><el-input-number v-model="spForm.paid_amount" :min="0" :precision="2" style="width: 100%" /></el-form-item>
        <el-form-item label="渠道"><el-input v-model="spForm.channel" placeholder="千川 / ADQ / 其他" /></el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="spendDialog = false">取消</el-button>
        <el-button type="primary" @click="saveSpend">保存</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup>
import { ref, onMounted, computed } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import PageHeader from '../../components/PageHeader.vue';
import { useAuthStore } from '../../stores/auth';
import { getSession, sessionFill, createSpend } from '../../api';
import { STATUS_LABEL, STATUS_TYPE, statusByTime, loc } from '../../utils/live';
import { plat, PLATFORM_OPTIONS, leadStatus, spendStatus } from '../../utils/plat';
import { ElMessage } from 'element-plus';

const route = useRoute();
const router = useRouter();
const auth = useAuthStore();
const id = route.params.id;
const s = ref({});
const canWrite = computed(() => auth.roleCodes.some((r) => ['SUPER_ADMIN', 'OP_MANAGER', 'OPERATOR'].includes(r)));
const canManager = computed(() => auth.roleCodes.some((r) => ['SUPER_ADMIN', 'OP_MANAGER'].includes(r)));
const fill = ref({ watch_count: undefined, viewer_count: undefined, add_fans: undefined, peak_online: undefined, comment_count: undefined });
const spendDialog = ref(false);
const spForm = ref({ platform: 'DOUYIN', receivable_amount: undefined, paid_amount: undefined, channel: '' });

function goBack() { router.back(); }
async function load() { s.value = await getSession(id); }
async function doFill() {
  await sessionFill(id, { filled_fields: { ...fill.value }, version: s.value.version });
  ElMessage.success('回填成功');
  load();
}
function openSpend() { spendDialog.value = true; }
async function saveSpend() {
  await createSpend({ ...spForm.value, campaign_id: s.value.campaign_id, session_id: Number(id) });
  ElMessage.success('已登记');
  spendDialog.value = false;
  load();
}
onMounted(load);
</script>
