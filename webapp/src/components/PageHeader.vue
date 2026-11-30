<template>
  <div class="page-header">
    <!-- 标题行 -->
    <div class="ph-row">
      <div class="ph-title">
        <span v-if="back" class="ph-back" @click.stop="$emit('back')"><el-icon><ArrowLeft /></el-icon></span>
        <span class="ph-crumb" v-if="breadcrumb.length">
          <template v-for="(b, i) in breadcrumb" :key="i">
            <span v-if="i" class="ph-sep">/</span><span class="ph-crumb-item">{{ b }}</span>
          </template>
          <span class="ph-sep">/</span>
        </span>
        <span class="ph-current">{{ title }}</span>
        <slot name="title-extra" />
      </div>
      <div class="ph-actions"><slot name="actions" /></div>
    </div>
    <!-- 可选副标题/说明 -->
    <div v-if="$slots.desc" class="ph-desc"><slot name="desc" /></div>
    <!-- 可选筛选工具栏（有内容时显示，与标题行用分隔线隔开） -->
    <div v-if="$slots.toolbar" class="ph-toolbar"><slot name="toolbar" /></div>
  </div>
</template>

<script setup>
import { ArrowLeft } from '@element-plus/icons-vue';
defineProps({
  title: { type: String, default: '' },
  breadcrumb: { type: Array, default: () => [] },
  back: { type: Boolean, default: false },
});
defineEmits(['back']);
</script>