<template>
  <transition name="upd-fade">
    <div v-if="visible" class="update-bar">
      <el-icon class="upd-ico"><Refresh /></el-icon>
      <span class="upd-txt">
        系统已发布新版本<template v-if="auto">，{{ countdown }} 秒后自动刷新</template><template v-else>，建议处理完当前操作后刷新</template>
      </span>
      <el-button size="small" type="primary" @click="refreshNow">立即刷新</el-button>
      <el-button size="small" link @click="later">稍后</el-button>
    </div>
  </transition>
</template>

<script setup>
import { ref, onMounted, onUnmounted } from 'vue';
import { fetchServerVersion, isNewVersion, alreadyReloadedFor, reloadApp, isEditingNow } from '../utils/version';

const POLL_MS = 30000; // 版本探测节奏，与页面数据刷新（15s）同量级
const FIRST_CHECK_MS = 8000; // 首次进入后延迟探测，避开启动期
const AUTO_RELOAD_DELAY_MS = 2000; // 无编辑操作时，提示后自动刷新
const SNOOZE_MS = 5 * 60 * 1000; // 用户点「稍后」后静默时长

const visible = ref(false);
const auto = ref(false);
const countdown = ref(0);

let pollTimer = null;
let autoTimer = null;
let countdownTimer = null;
let snoozeUntil = 0;
let currentServerVersion = '';

const isBusy = isEditingNow;

function clearAutoTimers() {
  if (autoTimer) { clearTimeout(autoTimer); autoTimer = null; }
  if (countdownTimer) { clearInterval(countdownTimer); countdownTimer = null; }
}

function show(serverVersion) {
  currentServerVersion = serverVersion;
  visible.value = true;
  if (isBusy()) { auto.value = false; return; }
  auto.value = true;
  countdown.value = Math.ceil(AUTO_RELOAD_DELAY_MS / 1000);
  countdownTimer = setInterval(() => { countdown.value = Math.max(0, countdown.value - 1); }, 1000);
  autoTimer = setTimeout(() => {
    clearAutoTimers();
    if (isBusy()) { auto.value = false; return; } // 等待期间用户开始编辑 → 转手动
    reloadApp(currentServerVersion);
  }, AUTO_RELOAD_DELAY_MS);
}

async function check() {
  if (visible.value) return;
  if (Date.now() < snoozeUntil) return;
  let serverVersion = '';
  try { serverVersion = await fetchServerVersion(); } catch { return; }
  if (!isNewVersion(serverVersion) || alreadyReloadedFor(serverVersion)) return;
  show(serverVersion);
}

function refreshNow() {
  clearAutoTimers();
  reloadApp(currentServerVersion, true);
}

function later() {
  clearAutoTimers();
  visible.value = false;
  auto.value = false;
  snoozeUntil = Date.now() + SNOOZE_MS;
}

function onVisibilityChange() {
  if (!document.hidden) check();
}

onMounted(() => {
  pollTimer = setInterval(check, POLL_MS);
  // 切回标签页立即再探一次，避免等待下一个轮询周期
  document.addEventListener('visibilitychange', onVisibilityChange);
  setTimeout(check, FIRST_CHECK_MS);
});

onUnmounted(() => {
  clearInterval(pollTimer);
  clearAutoTimers();
  document.removeEventListener('visibilitychange', onVisibilityChange);
});
</script>

<style scoped>
.update-bar {
  position: fixed;
  right: 24px;
  bottom: 24px;
  z-index: 3000;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 10px 14px;
  border-radius: 8px;
  background: #fff;
  border: 1px solid var(--line, #E4DAF0);
  box-shadow: 0 8px 24px rgba(93, 58, 142, .18);
}
.upd-ico { color: var(--brand, #5D3A8E); font-size: 16px; }
.upd-txt { font-size: 13px; color: var(--ink, #2B2440); }
.upd-fade-enter-active, .upd-fade-leave-active { transition: opacity .2s ease, transform .2s ease; }
.upd-fade-enter-from, .upd-fade-leave-to { opacity: 0; transform: translateY(8px); }
</style>