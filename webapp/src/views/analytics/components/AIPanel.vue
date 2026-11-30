<template>
  <div class="ai-panel">
    <div class="ai-head">
      <span class="ai-title">AI 分析</span>
      <span v-if="result" class="ai-time">生成于 {{ fmtTime(result.generatedAt) }}</span>
      <el-button size="small" text type="primary" :loading="loading" @click="analyze(true)">手动重新分析</el-button>
    </div>

    <!-- 加载态 -->
    <div v-if="loading" class="ai-loading">
      <el-icon class="is-loading"><Loading /></el-icon>
      <span>{{ loadingManual ? '正在手动重新分析...' : 'AI 分析中...' }}</span>
    </div>

    <!-- 空态：无数据 -->
    <div v-else-if="result && result.conclusion === '本期无有效数据，请调整筛选范围或检查采集'" class="ai-empty">
      {{ result.conclusion }}
    </div>

    <!-- 结果态 -->
    <div v-else-if="result" class="ai-body">
      <div class="ai-conclusion">{{ result.conclusion }}</div>
      <ul class="ai-suggestions">
        <li v-for="s in result.suggestions" :key="s.id">{{ s.text }}</li>
      </ul>
      <div class="ai-actions">
        <el-button size="small" @click="toggleEvidence">{{ showEvidence ? '收起依据' : '查看分析依据' }}</el-button>
        <el-button size="small" type="primary" @click="toPlan">加入投流计划</el-button>
      </div>
      <div v-if="showEvidence && result.evidence && result.evidence.length" class="ai-evidence">
        <div v-for="(e, i) in result.evidence" :key="i">· {{ e.note }}</div>
      </div>
      <div class="ai-disclaimer">{{ result.disclaimer }}</div>
    </div>
  </div>
</template>

<script setup>
import { ref, watch, onBeforeUnmount } from 'vue';
import { Loading } from '@element-plus/icons-vue';
import { anaAnalyze, workbenchAi } from '../../../api';

const props = defineProps({
  chartId: { type: String, required: true },
  params: { type: Object, required: true },
  // 数据指纹：用于自动分析去重（数值变化才重算）
  fingerprint: { type: String, default: '' },
  // 分析端点：analytics=运营总览(默认) / workbench=今日总览
  use: { type: String, default: 'analytics' },
});
const emit = defineEmits(['toPlan']);

const result = ref(null);
const loading = ref(false);
const loadingManual = ref(false);
const showEvidence = ref(false);
let lastFingerprint = '';
let seq = 0;

function fmtTime(t) { return t ? new Date(t).toLocaleString('zh-CN', { hour12: false }) : ''; }

async function analyze(manual) {
  const mySeq = ++seq;
  loading.value = true;
  loadingManual.value = !!manual;
  try {
    const r = await (props.use === 'workbench' ? workbenchAi : anaAnalyze)({ chartId: props.chartId, ...props.params });
    if (mySeq !== seq) return; // 过期响应丢弃
    result.value = r;
    showEvidence.value = false;
  } catch (e) {
    if (mySeq !== seq) return;
    result.value = { conclusion: 'AI 分析暂不可用，请稍后重试', suggestions: [], evidence: [], disclaimer: '' };
  } finally {
    if (mySeq === seq) { loading.value = false; loadingManual.value = false; }
  }
}

// 自动分析：数据指纹变化才重算（去重），首次加载与筛选变化均触发
watch(
  () => [props.params, props.fingerprint],
  ([, fp]) => {
    if (fp === lastFingerprint) return; // 数值未变，沿用结果
    lastFingerprint = fp;
    if (fp !== '') analyze(false);
  },
  { immediate: true }
);

function toggleEvidence() { showEvidence.value = !showEvidence.value; }
function toPlan() {
  if (!result.value || !result.value.plan) return;
  result.value.plan.forEach((p) => { if (p && p.action) emit('toPlan', p); });
}

onBeforeUnmount(() => { seq++; });
</script>

<style scoped>
.ai-panel { border-top: 1px dashed var(--line, #ebe9e3); padding-top: 10px; margin-top: 10px; }
.ai-head { display: flex; align-items: center; gap: 10px; }
.ai-title { font-weight: 600; color: var(--ink-1); }
.ai-time { font-size: 12px; color: var(--ink-3); flex: 1; }
.ai-loading { display: flex; align-items: center; gap: 8px; color: #999; padding: 12px 0; font-size: 13px; }
.ai-empty { color: var(--ink-3); font-size: 13px; padding: 10px 0; }
.ai-body { font-size: 13px; }
.ai-conclusion { font-weight: 600; color: var(--ink-1); line-height: 1.6; }
.ai-suggestions { margin: 8px 0 0; padding-left: 18px; color: var(--ink-2); line-height: 1.7; }
.ai-actions { margin-top: 10px; display: flex; gap: 8px; }
.ai-evidence { margin-top: 8px; padding: 8px 10px; background: #f6f5f2; border-radius: 6px; color: #777; font-size: 12px; line-height: 1.7; }
.ai-disclaimer { margin-top: 8px; font-size: 12px; color: #b26a5b; }
</style>