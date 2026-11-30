<template>
  <div>
    <PageHeader title="待分配池">
      <template #actions>
        <el-tag v-if="overdueCount > 0" type="danger">超过 48 小时未分配 {{ overdueCount }} 条</el-tag>
      </template>
    <template #toolbar>
        <el-select v-model="q.platform" placeholder="平台" clearable style="width: var(--ctl-sm)" @change="load">
          <el-option v-for="p in PLATFORM_OPTIONS" :key="p" :label="plat(p)" :value="p" />
        </el-select>
        <el-checkbox v-model="q.overdueOnly" @change="load">仅看超时</el-checkbox>
        <el-button type="primary" @click="load">查询</el-button>
      </template>
    </PageHeader>
    <div class="page-card">
    <el-table :data="list" size="default" @selection-change="sel = $event">
      <el-table-column type="selection" width="46" />
      <el-table-column type="index" label="序号" width="70" :index="seq" />
      <el-table-column prop="customer_name" label="客户" min-width="90" />
      <el-table-column prop="phone_normal" label="手机号" width="130" />
      <el-table-column prop="platform" label="平台" width="100" :formatter="pfm" />
      <el-table-column prop="lead_source" label="来源" width="130">
        <template #default="{ row }">{{ leadSource(row.lead_source) }}</template>
      </el-table-column>
      <el-table-column label="停留" width="90">
        <template #default="{ row }">{{ row.stay_minutes > 60 ? Math.round(row.stay_minutes / 60) + 'h' : row.stay_minutes + 'min' }}</template>
      </el-table-column>
      <el-table-column label="操作" width="110" fixed="right">
        <template #default="{ row }">
          <div class="tbl-ops">
            <el-button class="op-edit" size="small" @click="openAssign(row)">分配</el-button>
          </div>
        </template>
      </el-table-column>
    </el-table>
    <div class="toolbar" style="margin-top: 12px">
      <el-button v-if="canAssign" type="primary" :disabled="!sel.length" @click="openAssignBatch">批量分配（{{ sel.length }}）</el-button>
      <el-pagination v-model:current-page="page" :page-size="size" :total="total" layout="total, prev, pager, next" @current-change="load" />
      </div>
    </div>

    <el-dialog v-model="assignDialog" title="分配线索" width="420px">
      <el-form label-width="80px">
        <el-form-item label="负责人">
          <el-select v-model="target" filterable style="width: 100%">
            <el-option v-for="c in consultants" :key="c.account_id" :label="`${c.display_name}（${c.role_code}）`" :value="c.account_id" />
          </el-select>
        </el-form-item>
      </el-form>
      <template #footer><el-button type="danger" plain @click="assignDialog = false">取消</el-button><el-button type="primary" @click="doAssign">确认分配</el-button></template>
    </el-dialog>
  </div>
</template>

<script setup>
import { ref, onMounted, computed } from 'vue';
import { useAuthStore } from '../../stores/auth';
import PageHeader from '../../components/PageHeader.vue';
import { leadsQueue, assignLead, batchAssign, optionsConsultants } from '../../api';
import { plat, PLATFORM_OPTIONS, leadSource } from '../../utils/plat';
import { ElMessage } from 'element-plus';

const pfm = (r, c, v) => plat(v);
const auth = useAuthStore();
const canAssign = computed(() => auth.roleCodes.some((r) => ['SUPER_ADMIN', 'OP_MANAGER', 'OPERATOR'].includes(r)));
const q = ref({ platform: '', overdueOnly: false });
const list = ref([]);
const total = ref(0);
const overdueCount = ref(0);
const page = ref(1);
const seq = (i) => (page.value - 1) * size + i + 1;
const size = 20;
const sel = ref([]);
const consultants = ref([]);
const assignDialog = ref(false);
const target = ref(null);
let mode = null; let singleRow = null;

async function load() {
  const d = await leadsQueue({ platform: q.value.platform || undefined, overdueOnly: q.value.overdueOnly ? 'true' : undefined, page: page.value, size });
  list.value = d.list; total.value = d.total; overdueCount.value = d.overdueCount || 0;
}
function openAssign(row) { mode = 'single'; singleRow = row; target.value = null; assignDialog.value = true; }
function openAssignBatch() { mode = 'batch'; target.value = null; assignDialog.value = true; }
async function doAssign() {
  if (!target.value) return ElMessage.warning('请选择负责人');
  if (mode === 'single') {
    await assignLead(singleRow.lead_id, { assignee_id: target.value, assign_way: 'MANUAL' });
  } else {
    const d = await batchAssign({ lead_ids: sel.value.map((r) => r.lead_id), assignee_id: target.value });
    ElMessage.success(`已分配 ${d.assigned.length} 条，跳过 ${d.skipped.length} 条`);
  }
  assignDialog.value = false;
  load();
}
onMounted(async () => { consultants.value = (await optionsConsultants()).list; load(); });
</script>
