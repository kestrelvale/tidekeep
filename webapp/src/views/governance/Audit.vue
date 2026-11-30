<template>
  <div>
    <PageHeader :title="'审计日志'">
      <template #actions><el-tag type="info" size="small">append-only 只读</el-tag></template>
      <template #toolbar>
        <el-select v-model="q.action_type" placeholder="动作" clearable style="width: var(--ctl-md)" @change="load">
          <el-option v-for="a in ['LOGIN','LOGOUT','EXPORT','DELETE','RBAC_CHANGE','CREDENTIAL_ACCESS','CONFIG_CHANGE','APPROVE','REJECT','SEND']" :key="a" :label="auditAction(a)" :value="a" />
        </el-select>
        <el-checkbox v-model="q.is_sensitive" @change="load">仅敏感</el-checkbox>
        <el-date-picker v-model="range" type="daterange" value-format="YYYY-MM-DD" @change="load" />
        <el-button type="primary" @click="load">查询</el-button>
      </template>
    </PageHeader>
    <div class="page-card">
    <el-table :data="list" size="default">
      <el-table-column type="index" label="序号" width="80" :index="seq" />
      <el-table-column prop="operator_name" label="操作人" width="100" />
      <el-table-column prop="action_type" label="动作" width="150">
        <template #default="{ row }"><el-tag :type="row.is_sensitive ? 'danger' : 'info'" size="small">{{ auditAction(row.action_type) }}</el-tag></template>
      </el-table-column>
      <el-table-column prop="target_object" label="对象" width="140" />
      <el-table-column prop="target_id" label="对象ID" width="90" />
      <el-table-column label="详情" min-width="220"><template #default="{ row }">{{ trunc(row.action_detail) }}</template></el-table-column>
      <el-table-column prop="result_status" label="结果" width="100">
        <template #default="{ row }"><el-tag :type="row.result_status === 'SUCCESS' ? 'success' : 'danger'" size="small">{{ row.result_status }}</el-tag></template>
      </el-table-column>
      <el-table-column prop="source_ip" label="IP" width="130" />
      <el-table-column prop="action_time" label="时间" width="160"><template #default="{ row }">{{ fmtDateTime(row.action_time) }}</template></el-table-column>
    </el-table>
    <el-pagination v-model:current-page="page" :page-size="size" :total="total" layout="total, prev, pager, next" @current-change="load" />
    </div>
  </div>
</template>

<script setup>
import { ref, onMounted } from 'vue';
import PageHeader from '../../components/PageHeader.vue';
import { listAudit } from '../../api';
import { auditAction } from '../../utils/plat';
import { fmtDateTime } from '../../utils/datetime';

const q = ref({ action_type: '', is_sensitive: false });
const range = ref(null);
const list = ref([]);
const total = ref(0);
const page = ref(1);
const seq = (i) => (page.value - 1) * size + i + 1;
const size = 20;

function trunc(d) {
  if (d == null) return '--';
  const s = typeof d === 'string' ? d : JSON.stringify(d);
  return s.length > 60 ? s.slice(0, 60) + '…' : s;
}
async function load() {
  const d = await listAudit({
    action_type: q.value.action_type || undefined, is_sensitive: q.value.is_sensitive ? 'true' : undefined,
    dateFrom: range.value && range.value[0], dateTo: range.value && range.value[1], page: page.value, size,
  });
  list.value = d.list; total.value = d.total;
}
onMounted(load);
</script>
