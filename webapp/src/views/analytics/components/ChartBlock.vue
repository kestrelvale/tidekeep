<template>
  <div class="page-card chart-block">
    <div class="block-head">
      <div>
        <h3 class="page-title" style="margin: 0">{{ title }}</h3>
        <div v-if="subtitle" class="block-subtitle">{{ subtitle }}</div>
      </div>
      <slot name="extra" />
    </div>
    <div class="block-body">
      <slot />
    </div>
    <AIPanel :chart-id="chartId" :params="params" :fingerprint="fingerprint" :use="use" @to-plan="toPlan" />
  </div>
</template>

<script setup>
import AIPanel from './AIPanel.vue';
const props = defineProps({
  title: { type: String, required: true },
  subtitle: { type: String, default: '' },
  chartId: { type: String, required: true },
  params: { type: Object, required: true },
  fingerprint: { type: String, default: '' },
  use: { type: String, default: 'analytics' },
});
const emit = defineEmits(['toPlan']);
function toPlan(p) { emit('toPlan', p); }
</script>

<style scoped>
.chart-block { padding: 16px 18px; }
.block-head { display: flex; align-items: flex-start; justify-content: space-between; margin-bottom: 12px; }
.block-subtitle { font-size: 12px; color: var(--ink-3); margin-top: 2px; }
.block-body { width: 100%; }
</style>