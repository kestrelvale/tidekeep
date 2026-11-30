<template>
  <div class="page-card plan-sheet">
    <div class="plan-head">
      <h3 class="page-title" style="margin: 0">AI 投流计划单</h3>
      <span class="plan-tag">草稿 · 人工执行</span>
      <div class="plan-actions">
        <el-button size="small" @click="clearAll">清空</el-button>
        <el-button size="small" @click="exportCsv">导出</el-button>
        <el-button size="small" type="primary" @click="saveDraft">保存草稿</el-button>
      </div>
    </div>
    <el-table v-if="rows.length" :data="rows" size="default" style="margin-top: 10px">
      <el-table-column label="平台" width="90"><template #default="{ row }">{{ row.platform || '--' }}</template></el-table-column>
      <el-table-column prop="action" label="建议动作" min-width="260" />
      <el-table-column label="建议预算" width="110"><template #default="{ row }">{{ row.budget || '--' }}</template></el-table-column>
      <el-table-column label="建议时段" width="110"><template #default="{ row }">{{ row.slot || '--' }}</template></el-table-column>
      <el-table-column label="建议主播" width="110"><template #default="{ row }">{{ row.anchor || '--' }}</template></el-table-column>
      <el-table-column label="" width="60"><template #default="{ $index }"><el-button text size="small" type="danger" @click="removeRow($index)">删</el-button></template></el-table-column>
    </el-table>
    <el-empty v-else description="从各图表的「AI分析 → 加入投流计划」汇总到这里" :image-size="60" />
    <div class="plan-note">以上仅为 AI 建议，投流动作请由人工在第三方后台执行，系统不自动投流。</div>
  </div>
</template>

<script setup>
import { ref } from 'vue';
import { ElMessage } from 'element-plus';

const rows = ref([]);
function add(p) {
  rows.value.push({ ...p, platform: p.platform || '', action: p.action || '', budget: p.budget || '', slot: p.slot || '', anchor: p.anchor || '' });
}
function removeRow(i) { rows.value.splice(i, 1); }
function clearAll() { rows.value = []; }
function exportCsv() {
  if (!rows.value.length) { ElMessage.warning('暂无可导出的计划'); return; }
  const head = ['平台', '建议动作', '建议预算', '建议时段', '建议主播'];
  const lines = [head.join(',')].concat(rows.value.map((r) => [r.platform, r.action, r.budget, r.slot, r.anchor].map((c) => `"${(c || '').replace(/"/g, '""')}"`).join(',')));
  const blob = new Blob([lines.join('\n')], { type: 'text/csv;charset=utf-8;' });
  const a = document.createElement('a');
  a.href = URL.createObjectURL(blob);
  a.download = `AI投流计划单_${Date.now()}.csv`;
  a.click();
  URL.revokeObjectURL(a.href);
}
function saveDraft() {
  localStorage.setItem('ai-plan-draft', JSON.stringify(rows.value));
  ElMessage.success('草稿已保存到本地');
}
defineExpose({ add, list: rows });
</script>

<style scoped>
.plan-sheet { padding: 16px 18px; }
.plan-head { display: flex; align-items: center; gap: 10px; }
.plan-tag { font-size: 12px; color: #b26a5b; background: #fdf2ef; padding: 2px 8px; border-radius: 10px; }
.plan-actions { margin-left: auto; }
.plan-note { margin-top: 8px; font-size: 12px; color: #b26a5b; }
</style>