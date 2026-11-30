// 版本热更新工具：构建版本注入、新版本探测、部署后资源失效自愈
// 构建期由 vite.config.js 注入 __APP_VERSION__ / __BUILD_TIME__

export const APP_VERSION = typeof __APP_VERSION__ === 'undefined' ? 'dev' : __APP_VERSION__;
export const BUILD_TIME = typeof __BUILD_TIME__ === 'undefined' ? '' : __BUILD_TIME__;

// 子路径部署（GitHub Pages）时 BASE_URL 形如 /tidekeep/，拼接后仍可取到 version.json
const BASE = import.meta.env.BASE_URL || '/';
export const VERSION_URL = `${BASE.replace(/\/$/, '')}/version.json`;

const RELOAD_GUARD_KEY = '__dl_reload_at__';
const RELOAD_VERSION_KEY = '__dl_reload_ver__';
const RELOAD_GUARD_MS = 30 * 1000; // 30 秒内只允许自动刷新一次，避免刷新循环

function readSession(key) {
  try { return sessionStorage.getItem(key) || ''; } catch { return ''; }
}
function writeSession(key, val) {
  try { sessionStorage.setItem(key, val); } catch { /* 隐私模式下忽略 */ }
}

// 刷新页面；targetVersion 记录本次要切换到的版本，用于判断刷新是否真正生效
// force=true 用于用户主动点击「立即刷新」，跳过防循环限制
export function reloadApp(targetVersion = '', force = false) {
  const last = Number(readSession(RELOAD_GUARD_KEY) || 0);
  if (!force && Date.now() - last < RELOAD_GUARD_MS) return false;
  writeSession(RELOAD_GUARD_KEY, String(Date.now()));
  if (targetVersion) writeSession(RELOAD_VERSION_KEY, String(targetVersion));
  window.location.reload();
  return true;
}

// 同一目标版本此前已触发过刷新 → 说明刷新未生效（多半是缓存未更新），不再重复提示
export function alreadyReloadedFor(serverVersion) {
  const v = readSession(RELOAD_VERSION_KEY);
  return !!v && v === String(serverVersion || '');
}

// 拉取服务端版本文件（绕开缓存）
export async function fetchServerVersion() {
  const res = await fetch(`${VERSION_URL}?t=${Date.now()}`, { cache: 'no-store' });
  if (!res.ok) throw new Error(`version.json HTTP ${res.status}`);
  const data = await res.json();
  return data && data.version ? String(data.version) : '';
}

// 服务端版本非空且与当前运行版本不一致 → 有新版本
export function isNewVersion(serverVersion, currentVersion = APP_VERSION) {
  return !!serverVersion && String(serverVersion) !== String(currentVersion);
}

const CHUNK_ERROR_RE = /Failed to fetch dynamically imported module|Importing a module script failed|error loading dynamically imported module|Loading chunk \S+ failed|Loading CSS chunk \S+ failed/i;

export function isChunkLoadError(message) {
  return typeof message === 'string' && CHUNK_ERROR_RE.test(message);
}

// 用户是否正在编辑：聚焦在输入框，或存在打开中的弹窗/抽屉
// 此类状态不静默刷新，避免丢失未保存内容
export function isEditingNow(doc = document) {
  const el = doc.activeElement;
  if (el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.isContentEditable)) return true;
  const overlays = doc.querySelectorAll('.el-overlay, .el-dialog__wrapper, .el-drawer__wrapper');
  for (const o of overlays) {
    const st = doc.defaultView.getComputedStyle(o);
    if (st.display !== 'none' && st.visibility !== 'hidden') return true;
  }
  return false;
}

// 部署替换 dist 后，旧页面按旧清单加载新 chunk 会 404（白屏）→ 捕获后自动刷新一次自愈
export function installChunkErrorHandler() {
  window.addEventListener('error', (e) => {
    const target = e && e.target;
    if (target && target !== window && target.tagName === 'SCRIPT') { reloadApp(); return; }
    if (isChunkLoadError(e && e.message)) reloadApp();
  }, true);
  window.addEventListener('unhandledrejection', (e) => {
    const reason = e && e.reason;
    const msg = (reason && reason.message) || String(reason || '');
    if (isChunkLoadError(msg)) reloadApp();
  });
}