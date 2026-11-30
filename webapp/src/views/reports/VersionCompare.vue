<template>
  <div>
    <PageHeader :title="'版本对比'" :back="true" @back="goBack">
      <template #toolbar>
        <el-input-number v-model="reportId" :min="1" placeholder="报告ID" style="width: var(--ctl-sm)" />
        <el-button type="primary" @click="loadVersions">加载版本</el-button>
        <template v-if="versions.length">
          <el-select v-model="fromV" style="width: var(--ctl-sm)" placeholder="基准版本">
            <el-option v-for="v in versions" :key="'f'+v.version_no" :label="'v' + v.version_no" :value="v.version_no" />
          </el-select>
          <el-select v-model="toV" style="width: var(--ctl-sm)" placeholder="目标版本">
            <el-option v-for="v in versions" :key="'t'+v.version_no" :label="'v' + v.version_no" :value="v.version_no" />
          </el-select>
          <el-button type="primary" @click="compare">对比</el-button>
        </template>
      </template>
    </PageHeader>
    <div class="page-card">
      <div v-if="versions.length" style="font-size:13px;color:#6E6680;margin-bottom:8px">报告 #{{ reportId }} · 版本历史：{{ versions.map((v) => 'v' + v.version_no).join(' / ') }}</div>
      <el-table :data="diff" size="default">
        <el-table-column label="差异类型" width="100">
          <template #default="{ row }">
            <el-tag :type="{ added: 'success', removed: 'danger', modified: 'warning' }[row.type] || 'info'" size="small">{{ row.type }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column prop="field" label="指标" width="140" />
        <el-table-column label="旧值" min-width="130"><template #default="{ row }">{{ fmt(row.old) }}</template></el-table-column>
        <el-table-column label="新值" min-width="130"><template #default="{ row }">{{ fmt(row.new) }}</template></el-table-column>
      </el-table>
      <el-empty v-if="!diff.length && compared" description="两个版本无差异" :image-size="70" />
      <el-empty v-if="!versions.length" description="输入报告ID并按「加载版本」查看版本历史" :image-size="70" />
    </div>
  </div>
</template>

<script setup>
import { ref, onMounted } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import PageHeader from '../../components/PageHeader.vue';
import { reportDiff, reportVersions } from '../../api';

const router = useRouter();
const route = useRoute();
const goBack = () => router.back();

const reportId = ref(Number(route.query.reportId) || 1);
const versions = ref([]);
const fromV = ref(0);
const toV = ref(0);
const diff = ref([]);
const compared = ref(false);

function fmt(v) { return (v === null || v === undefined) ? '--' : (typeof v === 'object' ? JSON.stringify(v) : v); }
async function loadVersions() {
  if (!reportId.value) return;
  const d = await reportVersions(reportId.value, { size: 100 });
  versions.value = d.list || [];
  compared.value = false;
  diff.value = [];
  if (versions.value.length >= 2) {
    // 列表按版本号降序，基准取较旧、目标取最新
    const sorted = [...versions.value].sort((a, b) => a.version_no - b.version_no);
    fromV.value = sorted[0].version_no;
    toV.value = sorted[sorted.length - 1].version_no;
  } else if (versions.value.length === 1) {
    fromV.value = versions.value[0].version_no;
    toV.value = versions.value[0].version_no;
  }
}
async function compare() {
  if (!fromV.value || !toV.value || fromV.value >= toV.value) return;
  const d = await reportDiff(reportId.value, toV.value, { from: fromV.value });
  diff.value = d.diff || [];
  compared.value = true;
}
onMounted(() => { if (route.query.reportId) loadVersions(); });
</script>