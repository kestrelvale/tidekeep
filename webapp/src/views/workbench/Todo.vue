<template>
  <div>
    <PageHeader title="我的待办">
      <template #actions><el-button type="primary" @click="load">刷新</el-button></template>
      <template #toolbar>
        <el-radio-group v-model="tab" @change="load">
          <el-radio-button value="FOLLOW">待跟进</el-radio-button>
          <el-radio-button value="REPORT">待回填</el-radio-button>
          <el-radio-button value="APPROVE" v-if="canApprove">待审批</el-radio-button>
          <el-radio-button value="REMIND">提醒</el-radio-button>
        </el-radio-group>
        <el-select v-model="q.status" placeholder="状态" clearable style="width: var(--ctl-sm)" @change="load">
          <el-option label="待处理" value="PENDING" />
          <el-option label="已完成" value="DONE" />
        </el-select>
      </template>
    </PageHeader>
    <div class="page-card">
    <el-table :data="list" size="default">
      <el-table-column type="index" label="序号" width="80" :index="seq" />
      <el-table-column prop="todo_type" label="类型" width="90">
        <template #default="{ row }"><el-tag size="small" effect="plain">{{ row.todo_type || tab }}</el-tag></template>
      </el-table-column>
      <el-table-column label="事项" min-width="200">
        <template #default="{ row }">
          <template v-if="tab === 'FOLLOW'">{{ row.lead_name }}（{{ row.lead_phone }}）</template>
          <template v-else-if="tab === 'APPROVE'">{{ row.applicant_name }} 的开通申请</template>
          <template v-else-if="tab === 'REPORT'">{{ row.title || `报告 ${row.todo_id}` }}</template>
          <template v-else>{{ row.lead_name }} 已逾期</template>
        </template>
      </el-table-column>
      <el-table-column label="到期时间" width="180">
        <template #default="{ row }">{{ fmt(row.due_at) }} <el-tag v-if="row.overdue_flag" type="danger" size="small">逾期</el-tag></template>
      </el-table-column>
      <el-table-column label="操作" width="140">
        <template #default="{ row }">
          <el-button v-if="tab === 'FOLLOW'" size="small" type="primary" @click="goFollow(row)">去跟进</el-button>
          <el-button v-if="tab === 'APPROVE'" size="small" type="primary" @click="goApprove(row)">审批</el-button>
        </template>
      </el-table-column>
    </el-table>
    <el-empty v-if="!list.length" description="暂无待办" :image-size="70" />
    <el-pagination v-model:current-page="page" :page-size="size" :total="total" layout="total, prev, pager, next" @current-change="load" />
    </div>
  </div>
</template>

<script setup>
import { ref, onMounted, computed } from 'vue';
import { useRouter } from 'vue-router';
import { useAuthStore } from '../../stores/auth';
import { fmtDateTime } from '../../utils/datetime';
import { workbenchTodo } from '../../api';
import PageHeader from '../../components/PageHeader.vue';

const router = useRouter();
const auth = useAuthStore();
const tab = ref('FOLLOW');
const q = ref({ status: '' });
const list = ref([]);
const total = ref(0);
const page = ref(1);
const seq = (i) => (page.value - 1) * size + i + 1;
const size = 20;
const canApprove = computed(() => auth.roleCodes.some((r) => ['SUPER_ADMIN', 'OP_MANAGER'].includes(r)));

function fmt(d) { return fmtDateTime(d); }
function goFollow(row) { router.push({ path: `/leads/ledger`, query: { focus: row.lead_id } }); }
function goApprove() { router.push('/governance/users'); }

async function load() {
  const d = await workbenchTodo({ tab: tab.value, status: q.value.status || undefined, page: page.value, size });
  list.value = d.list;
  total.value = d.total;
}
onMounted(load);
</script>
