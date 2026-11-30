<template>
  <div>
    <PageHeader title="我的跟进">
      <template #toolbar>
        <el-select v-model="q.lead_status" placeholder="状态" clearable style="width: var(--ctl-sm)" @change="load">
          <el-option v-for="s in ['NEW','ASSIGNED','FOLLOWING','CONVERTED','LOST','INVALID']" :key="s" :label="leadStatusLabel(s)" :value="s" />
        </el-select>
        <el-select v-model="q.timeFilter" placeholder="时间" clearable style="width: var(--ctl-sm)" @change="load">
          <el-option label="今日" value="today" />
          <el-option label="已逾期" value="overdue" />
        </el-select>
        <el-button type="primary" @click="load">查询</el-button>
      </template>
    </PageHeader>
    <div class="metric-cards">
      <div class="metric-card"><div class="label">今日待跟进</div><div class="value">{{ cnt.today }}</div></div>
      <div class="metric-card"><div class="label">已逾期</div><div class="value">{{ cnt.overdue }}</div></div>
      <div class="metric-card"><div class="label">跟进中</div><div class="value">{{ cnt.following }}</div></div>
    </div>
    <div class="page-card">
    <el-table :data="list" size="default">
      <el-table-column type="index" label="序号" width="70" :index="seq" />
      <el-table-column prop="customer_name" label="客户" min-width="90" />
      <el-table-column prop="phone_normal" label="手机号" width="130" />
      <el-table-column prop="status" label="状态" width="100">
        <template #default="{ row }"><el-tag :type="stType(row.status)" size="small">{{ leadStatusLabel(row.status) }}</el-tag></template>
      </el-table-column>
      <el-table-column label="下次跟进" min-width="170">
        <template #default="{ row }">
          <span :style="{ color: row.overdueDays > 0 ? '#c0392b' : 'inherit' }">{{ fmt(row.next_follow_time) }}</span>
          <el-tag v-if="row.overdueDays > 0" type="danger" size="small" style="margin-left: 4px">逾期 {{ row.overdueDays }}d</el-tag>
        </template>
      </el-table-column>
      <el-table-column prop="follow_count" label="次数" width="70" />
      <el-table-column label="操作" width="200" fixed="right">
        <template #default="{ row }">
          <div class="tbl-ops">
            <el-button class="op-edit" size="small" @click="show(row)">跟进</el-button>
            <el-button class="op-edit" size="small" @click="showConvert(row)">转化</el-button>
          </div>
        </template>
      </el-table-column>
    </el-table>
    <el-pagination v-model:current-page="page" :page-size="size" :total="total" layout="total, prev, pager, next" @current-change="load" />
    </div>

    <el-dialog v-model="dialog" title="记跟进" width="480px">
      <el-form label-width="80px">
        <el-form-item label="方式">
          <el-select v-model="form.follow_type" style="width: 100%"><el-option v-for="s in ['CALL','WECHAT','MESSAGE','VISIT','OTHER']" :key="s" :label="s" :value="s" /></el-select>
        </el-form-item>
        <el-form-item label="内容" required><el-input v-model="form.content" type="textarea" /></el-form-item>
        <el-form-item label="下次跟进"><el-date-picker v-model="form.next_follow_time" type="datetime" value-format="YYYY-MM-DDTHH:mm:ss" style="width: 100%" /></el-form-item>
      </el-form>
      <template #footer><el-button type="danger" plain @click="dialog = false">取消</el-button><el-button type="primary" @click="save">提交</el-button></template>
    </el-dialog>

    <el-dialog v-model="convDialog" title="转化上报" width="460px">
      <el-form label-width="90px">
        <el-form-item label="成交金额" required><el-input-number v-model="convForm.turnover_amount" :min="0" :precision="2" style="width: 100%" /></el-form-item>
        <el-form-item label="成交日期" required><el-date-picker v-model="convForm.turnover_date" type="date" value-format="YYYY-MM-DD" style="width: 100%" /></el-form-item>
      </el-form>
      <template #footer><el-button type="danger" plain @click="convDialog = false">取消</el-button><el-button type="primary" @click="saveConvert">确认</el-button></template>
    </el-dialog>
  </div>
</template>

<script setup>
import { ref, onMounted } from 'vue';
import PageHeader from '../../components/PageHeader.vue';
import { leadsMine, getLead, addFollowup, leadStatus } from '../../api';
import { leadStatus as leadStatusLabel } from '../../utils/plat';
import { fmtDateTime } from '../../utils/datetime';
import { ElMessage } from 'element-plus';

const q = ref({ lead_status: '', timeFilter: '' });
const list = ref([]);
const total = ref(0);
const cnt = ref({ today: 0, overdue: 0, following: 0 });
const page = ref(1);
const seq = (i) => (page.value - 1) * size + i + 1;
const size = 20;
const dialog = ref(false);
const convDialog = ref(false);
const form = ref({ follow_type: 'CALL', content: '', next_follow_time: null });
const convForm = ref({ turnover_amount: 0, turnover_date: '' });
let cur = null;

function stType(s) { return { NEW: 'info', ASSIGNED: 'primary', FOLLOWING: 'warning', CONVERTED: 'success', LOST: 'danger', INVALID: 'danger' }[s] || 'info'; }
function fmt(d) { return fmtDateTime(d); }

async function load() {
  const d = await leadsMine({ lead_status: q.value.lead_status || undefined, timeFilter: q.value.timeFilter || undefined, page: page.value, size });
  list.value = d.list; total.value = d.total;
  cnt.value = d.count || { today: 0, overdue: 0, following: 0 };
}
async function show(row) {
  cur = await getLead(row.id);
  form.value = { follow_type: 'CALL', content: '', next_follow_time: null };
  dialog.value = true;
}
async function save() {
  await addFollowup(cur.id, { ...form.value, version: cur.version });
  ElMessage.success('已记录');
  dialog.value = false;
  load();
}
function showConvert(row) { cur = row; convForm.value = { turnover_amount: 0, turnover_date: new Date().toISOString().slice(0, 10) }; convDialog.value = true; }
async function saveConvert() {
  await leadStatus(cur.id, { lead_status: 'CONVERTED', version: cur.version, ...convForm.value });
  ElMessage.success('已上报转化');
  convDialog.value = false;
  load();
}
onMounted(load);
</script>
