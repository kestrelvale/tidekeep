<template>
  <div class="page-card ai-summary">
    <div class="sum-head">
      <span class="sum-badge">AI 核心结论</span>
      <span v-if="result && result.generatedAt" class="sum-time">生成于 {{ fmtTime(result.generatedAt) }}</span>
      <el-button size="small" text type="primary" :loading="loading" @click="analyze">刷新</el-button>
    </div>
    <div v-if="loading" class="sum-loading">AI 汇总中...</div>
    <div v-else-if="result" class="sum-body">
      <div class="sum-conclusion">{{ result.conclusion }}</div>
      <ul v-if="result.suggestions && result.suggestions.length" class="sum-suggestions">
        <li v-for="s in result.suggestions" :key="s.id">
          <b>建议{{ s.id }}：</b>{{ s.text }}
        </li>
      </ul>
    </div>
    <div v-else class="sum-loading">AI 汇总中...</div>
  </div>
</template>

<script setup>
import { ref, watch, onBeforeUnmount } from 'vue';
import { anaAnalyze, workbenchAi } from '../../../api';

const props = defineProps({ params: { type: Object, required: true }, fingerprint: { type: String, default: '' }, use: { type: String, default: 'analytics' } });
const result = ref(null);
const loading = ref(true);
let lastFp = '';
let seq = 0;
function fmtTime(t) { return t ? new Date(t).toLocaleString('zh-CN', { hour12: false }) : ''; }

async function analyze() {
  const my = ++seq;
  loading.value = true;
  try {
    const r = await (props.use === 'workbench' ? workbenchAi : anaAnalyze)({ chartId: 'summary', ...props.params });
    if (my !== seq) return;
    result.value = r;
  } catch (e) { if (my === seq) result.value = { conclusion: 'AI 摘要暂不可用', suggestions: [] }; }
  finally { if (my === seq) loading.value = false; }
}
watch(
  () => [props.params, props.fingerprint],
  ([, fp]) => {
    if (fp === lastFp && result.value) return;
    lastFp = fp;
    analyze();
  },
  { immediate: true }
);
onBeforeUnmount(() => { seq++; });
</script>

<style scoped>
.ai-summary { padding: 16px 18px; margin-bottom: 14px; background: var(--panel);
  border-left: 3px solid var(--brand); }
.sum-head { display: flex; align-items: center; gap: 12px; }
.sum-badge { font-weight: 700; color: #6a5acd; }
.sum-time { font-size: 12px; color: var(--ink-3); flex: 1; }
.sum-loading { color: #999; font-size: 13px; padding: 10px 0; }
.sum-conclusion { font-size: 15px; font-weight: 600; color: var(--ink-1); line-height: 1.6; margin-top: 6px; }
.sum-suggestions { margin: 8px 0 0; padding-left: 18px; color: var(--ink-2); line-height: 1.8; font-size: 13.5px; }
</style>