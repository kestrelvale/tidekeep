<template>
  <div>
    <PageHeader :title="'采集健康看板'">
      <template #actions><el-tag :type="heartbeat === 'ALIVE' ? 'success' : 'danger'" size="small">调度心跳 {{ heartbeat }}</el-tag></template>
    </PageHeader>
    <div class="page-card" style="margin-bottom: 14px">
      <div class="metric-cards" style="grid-template-columns: repeat(4, 1fr)">
        <div class="metric-card"><div class="label">连接器</div><div class="value">{{ h.total_connectors }}</div><div class="sub">正常 {{ cbs.ACTIVE }} / 错误 {{ cbs.ERROR }}</div></div>
        <div class="metric-card"><div class="label">采集任务</div><div class="value">{{ h.total_tasks }}</div><div class="sub">运行中 {{ tbs.RUNNING }} / 失败 {{ tbs.FAILED }}</div></div>
        <div class="metric-card"><div class="label">今日成功</div><div class="value">{{ today.success }}</div><div class="sub">成功率 {{ today.success_rate != null ? (today.success_rate * 100).toFixed(1) + '%' : '--' }}</div></div>
        <div class="metric-card"><div class="label">验证码队列</div><div class="value">{{ tbs.WAIT_VERIFY }}</div><div class="sub">待人工处理</div></div>
      </div>
    </div>
    <div class="page-card">
      <PageHeader :title="'今日批次统计'" />
      <el-descriptions :column="4" border>
        <el-descriptions-item label="成功">{{ today.success }}</el-descriptions-item>
        <el-descriptions-item label="失败">{{ today.failed }}</el-descriptions-item>
        <el-descriptions-item label="待处理">{{ today.pending }}</el-descriptions-item>
        <el-descriptions-item label="阈值告警">{{ h.over_threshold_alert ? '触发' : '正常' }}</el-descriptions-item>
      </el-descriptions>
    </div>
  </div>
</template>

<script setup>
import { ref, onMounted, computed } from 'vue';
import PageHeader from '../../components/PageHeader.vue';
import { collectHealth } from '../../api';

const h = ref({});
const heartbeat = computed(() => h.value.schedule_heartbeat || 'UNKNOWN');
const cbs = computed(() => h.value.connector_by_status || {});
const tbs = computed(() => h.value.tasks_by_status || {});
const today = computed(() => h.value.today || {});

async function load() { h.value = await collectHealth(); }
onMounted(load);
</script>
