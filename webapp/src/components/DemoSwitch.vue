<template>
  <button
    class="demo-btn"
    :class="{ on: demo }"
    :title="demo ? '脱敏已开启：姓名/手机/账号已打码，点击关闭' : '开启脱敏：对外演示时隐藏敏感信息'"
    @click="toggle"
  >
    <el-icon><Hide v-if="demo" /><View v-else /></el-icon>
    <span>{{ demo ? '脱敏中' : '脱敏' }}</span>
  </button>
</template>

<script setup>
import { onMounted, ref } from 'vue';
import { isDemo, setDemo } from '../utils/demo';
import { getSettings, saveSettings } from '../api';

const demo = ref(isDemo());

// 进入页面就以服务端全局设置为准（设置页与顶栏开关保持同一份真相）
onMounted(async () => {
  try {
    const d = await getSettings();
    setDemo(!!d.demo_mode);
    demo.value = !!d.demo_mode;
  } catch { /* 忽略：跟随默认 */ }
});

async function toggle() {
  const next = !demo.value;
  setDemo(next);
  // 顶栏开关同时写全局设置，避免「设置页显示开启、顶栏却显示关闭」
  try { await saveSettings({ demo_mode: next }); } catch { /* 离线时只改本地 */ }
  demo.value = next;
  // 用 ?demo=1 进来的，关掉时把参数摘掉，否则地址栏会一直强制脱敏
  try {
    const url = new URL(window.location.href);
    if (url.searchParams.has('demo')) {
      url.searchParams.delete('demo');
      window.history.replaceState({}, '', url.toString());
    }
  } catch (e) {
    /* ignore */
  }
  // 重新拉一遍所有数据，保证整站一致（服务端按请求头决定是否打码）
  setTimeout(() => window.location.reload(), 140);
}
</script>

<style scoped>
.demo-btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 30px;
  padding: 0 11px;
  border-radius: 999px;
  border: 1px solid var(--line);
  background: var(--panel);
  color: var(--ink-2);
  font-size: 12px;
  cursor: pointer;
  transition: all 0.2s ease;
}
.demo-btn:hover {
  border-color: var(--brand);
  color: var(--ink);
  transform: translateY(-1px);
}
.demo-btn.on {
  border-color: transparent;
  background: var(--accent);
  color: #fff;
  box-shadow: 0 6px 16px -10px var(--accent);
}
</style>
