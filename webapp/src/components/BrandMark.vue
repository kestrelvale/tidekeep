<template>
  <!-- 潮汐 VI：深海方块里两道浪 + 一道上扬潮线；配色全部走主题变量，换肤自动跟随 -->
  <svg :width="size" :height="size" viewBox="0 0 40 40" fill="none" class="brand-mark">
    <rect x="0" y="0" width="40" height="40" rx="11" fill="var(--brand)" />
    <path
      d="M8 26c4-4.6 8-4.6 12 0s8 4.6 12 0"
      stroke="#fff"
      stroke-opacity=".95"
      stroke-width="2.2"
      stroke-linecap="round"
    />
    <path
      d="M8 32c4-4.6 8-4.6 12 0s8 4.6 12 0"
      stroke="#fff"
      stroke-opacity=".4"
      stroke-width="1.8"
      stroke-linecap="round"
    />
    <path
      d="M11 20 20 10.5 29 20"
      stroke="#fff"
      stroke-width="2.4"
      stroke-linecap="round"
      stroke-linejoin="round"
    />
  </svg>
</template>

<script setup>
defineProps({ size: { type: Number, default: 32 } });
</script>


<style scoped>
.brand-mark {
  display: block;
  flex: none;
  filter: drop-shadow(0 4px 10px rgba(14, 110, 126, 0.26));
}
</style>
