<template>
  <el-dropdown v-if="items.length" trigger="click" teleported placement="bottom-end" popper-class="rowmore-popper" @command="onCmd">
    <el-button class="op-view" size="small">
      更多<el-icon style="margin-left:2px"><ArrowDown /></el-icon>
    </el-button>
    <template #dropdown>
      <el-dropdown-menu>
        <el-dropdown-item v-for="it in items" :key="it.key" :command="it.key" :class="{ 'more-danger': it.danger }">
          {{ it.label }}
        </el-dropdown-item>
      </el-dropdown-menu>
    </template>
  </el-dropdown>
</template>

<script setup>
import { ArrowDown } from '@element-plus/icons-vue';
const props = defineProps({
  items: { type: Array, required: true }, // [{key,label,danger?}]
});
const emit = defineEmits(['command']);
function onCmd(key) { emit('command', key); }
</script>

<style scoped>
.more-danger { color: #f56c6c; }
.more-danger:hover { background: #fef0f0; color: #f56c6c; }
/* el-table 内下拉浮层提升层级，避免被表格/分页遮挡无法点击 */
:global(.rowmore-popper) { z-index: 5000 !important; }
</style>