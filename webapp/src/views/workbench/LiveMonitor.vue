<template>
  <div>
    <PageHeader title="直播监控">
      <template #actions><el-button type="primary" @click="load">刷新</el-button></template>
      <template #toolbar>
        <el-radio-group v-model="platform" @change="load">
          <el-radio-button value="ALL">全部</el-radio-button>
          <el-radio-button value="DOUYIN">抖音</el-radio-button>
          <el-radio-button value="SHIPINHAO">视频号</el-radio-button>
          <el-radio-button value="XIAOHONGSHU">小红书</el-radio-button>
        </el-radio-group>
        <span style="color: var(--ink-3); font-size: 12px">10 秒自动刷新 · 数据采集自明源云客</span>
      </template>
    </PageHeader>

    <div style="display: grid; grid-template-columns: 1.4fr 1fr; gap: 14px">
      <div class="page-card">
        <h3 class="page-title">直播矩阵 <el-tag v-if="signalLost" type="danger" size="small">信号中断</el-tag></h3>
        <el-table :data="matrix" size="default">
          <el-table-column prop="session_id" label="场次ID" width="80" />
          <el-table-column prop="platform" label="平台" width="90">
            <template #default="{ row }"><el-tag size="small" effect="plain">{{ plat(row.platform) }}</el-tag></template>
          </el-table-column>
          <el-table-column prop="live_stream_status" label="直播状态" width="100">
            <template #default="{ row }">
              <el-tag :type="row.live_stream_status === 'LIVE' ? 'success' : 'info'" size="small">{{ sessionStatus(row.live_stream_status) }}</el-tag>
            </template>
          </el-table-column>
          <el-table-column prop="online_count" label="在线" width="80" />
          <el-table-column label="敏感数据" min-width="110">
            <template #default="{ row }">{{ row.current_spend == null ? '仅管理层可见' : `花费 ${row.current_spend}` }}</template>
          </el-table-column>
        </el-table>
        <el-empty v-if="!matrix.length" description="暂无直播中场次" :image-size="70" />
      </div>

      <div class="page-card">
        <h3 class="page-title">实时留资</h3>
        <el-table :data="leadStream" size="default" max-height="420">
          <el-table-column prop="lead_name" label="客户" min-width="90" />
          <el-table-column prop="lead_phone" label="手机号" width="120" />
          <el-table-column label="重复" width="70">
            <template #default="{ row }">
              <el-tag v-if="row.lead_duplicate_flag" type="warning" size="small">重复</el-tag>
            </template>
          </el-table-column>
          <el-table-column prop="entered_at" label="时间" width="150">
            <template #default="{ row }">{{ fmtDateTime(row.entered_at) }}</template>
          </el-table-column>
        </el-table>
        <el-empty v-if="!leadStream.length" description="暂无实时留资" :image-size="70" />
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, onMounted, onUnmounted, computed } from 'vue';
import { workbenchMonitor } from '../../api';
import { plat, sessionStatus } from '../../utils/plat';
import { fmtDateTime } from '../../utils/datetime';
import PageHeader from '../../components/PageHeader.vue';

const platform = ref('ALL');
const data = ref({ live_matrix: [], lead_stream: [], signal_lost: false });
const matrix = computed(() => data.value.live_matrix || []);
const leadStream = computed(() => data.value.lead_stream || []);
const signalLost = computed(() => !!data.value.signal_lost);
let timer = null;

async function load() {
  data.value = await workbenchMonitor({ platform: platform.value === 'ALL' ? undefined : platform.value });
}
onMounted(() => { load(); timer = setInterval(load, 10000); });
onUnmounted(() => clearInterval(timer));
</script>
