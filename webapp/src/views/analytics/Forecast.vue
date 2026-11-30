<template>
  <div>
    <PageHeader title="趋势预测">
      <template #toolbar>
        <el-date-picker v-model="range" type="daterange" value-format="YYYY-MM-DD" :clearable="false" @change="load" />
        <el-select v-model="platform" placeholder="平台" clearable style="width: var(--ctl-sm)" @change="load">
          <el-option v-for="p in PLATFORM_OPTIONS" :key="p" :label="plat(p)" :value="p" />
        </el-select>
        <el-button type="primary" @click="load">查询</el-button>
        <el-tag v-if="insufficient > 0" type="warning">历史数据不足（&lt;3 日），暂不预测</el-tag>
      </template>
    </PageHeader>

    <div style="display: grid; grid-template-columns: 1.2fr 1fr; gap: 14px">
      <div class="page-card">
        <h3 class="page-title">留资趋势与预测（虚线为预测）</h3>
        <el-table :data="series" size="small" max-height="420">
          <el-table-column label="日期" width="120"><template #default="{ row }">{{ row.snapshot_date }}</template></el-table-column>
          <el-table-column prop="platform" label="平台" width="100" :formatter="pfm" />
          <el-table-column prop="lead_count" label="留资" width="90" />
          <el-table-column label="类型" width="90">
            <template #default="{ row }">
              <el-tag :type="row.forecast_flag === 'HISTORY' ? 'info' : 'warning'" size="small">{{ row.forecast_flag === 'HISTORY' ? '历史' : '预测' }}</el-tag>
            </template>
          </el-table-column>
        </el-table>
        <el-empty v-if="!series.length" description="暂无趋势数据" :image-size="60" />
      </div>
      <div class="page-card">
        <h3 class="page-title">拐点检测</h3>
        <el-timeline>
          <el-timeline-item v-for="tp in turningPoints" :key="tp.date" :timestamp="tp.date" type="warning" placement="top">{{ tp.note }}</el-timeline-item>
        </el-timeline>
        <el-empty v-if="!turningPoints.length" description="未检测到拐点" :image-size="60" />
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, onMounted, computed } from 'vue';
import PageHeader from '../../components/PageHeader.vue';
import { anaForecast } from '../../api';
import { plat, PLATFORM_OPTIONS } from '../../utils/plat';

const pfm = (r, c, v) => plat(v);
const range = ref([dateOffset(-27), dateOffset(0)]);
const platform = ref('');
const data = ref({ trend: [], forecast: [], turningPoints: [], insufficient: 0 });
const series = computed(() => [...(data.value.trend || []), ...(data.value.forecast || [])]);
const turningPoints = computed(() => data.value.turningPoints || []);
const insufficient = computed(() => data.value.insufficient || 0);

function dateOffset(n) { const d = new Date(); d.setDate(d.getDate() + n); return d.toISOString().slice(0, 10); }
async function load() {
  data.value = await anaForecast({ dateFrom: range.value[0], dateTo: range.value[1], platform: platform.value || undefined });
}
onMounted(load);
</script>
