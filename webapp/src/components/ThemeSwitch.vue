<template>
  <el-popover placement="bottom-end" :width="212" trigger="click">
    <template #reference>
      <button class="theme-btn" :title="`当前皮肤：${active.name}`">
        <span class="dots">
          <i v-for="c in active.swatches" :key="c" :style="{ background: c }" />
        </span>
        <span class="name">{{ active.name }}</span>
      </button>
    </template>
    <div class="theme-list">
      <button
        v-for="t in themes"
        :key="t.key"
        :class="['theme-item', { on: t.key === current }]"
        @click="pick(t.key)"
      >
        <span class="dots">
          <i v-for="c in t.swatches" :key="c" :style="{ background: c }" />
        </span>
        <span class="txt">
          <b>{{ t.name }}</b>
          <em>{{ t.desc }}</em>
        </span>
        <el-icon v-if="t.key === current" class="tick"><Select /></el-icon>
      </button>
    </div>
  </el-popover>
</template>

<script setup>
import { computed, ref } from 'vue';
import { THEMES, applyTheme, currentTheme } from '../theme';

const themes = THEMES;
const current = ref(currentTheme());
const active = computed(() => themes.find((t) => t.key === current.value) || themes[0]);

function pick(key) {
  current.value = key;
  applyTheme(key);
}
</script>

<style scoped>
.theme-btn {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  height: 30px;
  padding: 0 10px;
  border-radius: 999px;
  border: 1px solid var(--line);
  background: var(--panel);
  color: var(--ink-2);
  font-size: 12px;
  cursor: pointer;
  transition: border-color 0.2s ease, transform 0.18s ease, box-shadow 0.2s ease;
}
.theme-btn:hover {
  border-color: var(--brand);
  color: var(--ink);
  transform: translateY(-1px);
  box-shadow: var(--shadow-sm);
}
.dots {
  display: inline-flex;
  gap: 2px;
}
.dots i {
  width: 9px;
  height: 9px;
  border-radius: 50%;
  border: 1px solid rgba(0, 0, 0, 0.08);
}
.theme-list {
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.theme-item {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 8px 9px;
  border: 1px solid transparent;
  border-radius: 8px;
  background: transparent;
  cursor: pointer;
  text-align: left;
  transition: background-color 0.18s ease, border-color 0.18s ease;
}
.theme-item:hover {
  background: var(--brand-soft);
}
.theme-item.on {
  border-color: var(--brand);
  background: var(--brand-soft);
}
.theme-item .txt {
  display: flex;
  flex-direction: column;
  line-height: 1.35;
}
.theme-item b {
  font-size: 13px;
  color: var(--ink);
  font-weight: 600;
}
.theme-item em {
  font-size: 11px;
  color: var(--ink-3);
  font-style: normal;
}
.tick {
  margin-left: auto;
  color: var(--brand);
  font-size: 14px;
}
</style>
