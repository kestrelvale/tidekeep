<template>
  <div>
    <PageHeader :title="'旧数据对比'">
      <template #actions><el-tag type="warning" size="small">历史数据 · 仅供参考</el-tag></template>
      <template #toolbar>
        <el-input v-model="q.keyword" placeholder="姓名/场次搜索" clearable @keyup.enter="load" />
        <el-select v-model="q.source_platform" placeholder="来源平台" clearable style="width: var(--ctl-sm)" @change="load">
          <el-option v-for="p in PLATFORM_OPTIONS" :key="p" :label="plat(p)" :value="p" />
        </el-select>
        <el-date-picker v-model="range" type="daterange" value-format="YYYY-MM-DD" @change="load" />
        <el-button type="primary" @click="load">查询</el-button>
        <span style="color: var(--ink-3); font-size: 12px">共 {{ total }} 条 · 只读归档 · 不进统计口径</span>
      </template>
    </PageHeader>
    <div class="page-card">
    <el-table :data="list" size="default" :row-class-name="rowClass">
      <el-table-column prop="legacy_lead_id" label="归档ID" width="90" />
      <el-table-column prop="source_platform" label="平台" width="100" :formatter="pfm" />
      <el-table-column prop="legacy_status" label="旧状态" width="120" />
      <el-table-column prop="lead_name" label="姓名" width="100" />
      <el-table-column prop="depart_phone" label="手机号" width="130" />
      <el-table-column label="已抓取并核对" width="120">
        <template #default="{ row }">
          <el-tag :type="row.verify_status === '成功' ? 'success' : 'danger'" size="small">{{ row.verify_status }}</el-tag>
        </template>
      </el-table-column>
      <el-table-column label="留资时间" width="160"><template #default="{ row }">{{ fmtDateTime(row.leave_time) }}</template></el-table-column>
      <el-table-column prop="belong_session" label="所属场次" min-width="140" />
      <el-table-column prop="source_remark" label="备注" min-width="180" />
      <el-table-column label="脏数据" width="80">
        <template #default="{ row }"><el-tag v-if="row.is_dirty" type="danger" size="small">脏</el-tag></template>
      </el-table-column>
    </el-table>
    <el-empty v-if="!list.length" description="暂无旧数据（423 条待一次性迁移灌入）" :image-size="70" />
    <el-pagination v-model:current-page="page" :page-size="size" :total="total" layout="total, prev, pager, next" @current-change="load" />
    </div>
  </div>
</template>

<script setup>
import { ref, onMounted } from 'vue';
import PageHeader from '../../components/PageHeader.vue';
import { listLegacy } from '../../api';
import { plat, PLATFORM_OPTIONS } from '../../utils/plat';
import { fmtDateTime } from '../../utils/datetime';

const pfm = (r, c, v) => plat(v);
const q = ref({ keyword: '', source_platform: '' });
const range = ref(null);
const list = ref([]);
const total = ref(0);
const page = ref(1);
const size = 20;

function rowClass({ row }) { return row.is_dirty ? 'legacy-dirty-row' : ''; }
async function load() {
  const d = await listLegacy({
    keyword: q.value.keyword || undefined, source_platform: q.value.source_platform || undefined,
    dateFrom: range.value && range.value[0], dateTo: range.value && range.value[1], page: page.value, size,
  });
  list.value = d.list; total.value = d.total;
}
onMounted(load);
</script>

<style>
.legacy-dirty-row { background: #fdf3f2 !important; }
</style>
