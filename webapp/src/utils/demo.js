/**
 * 脱敏（演示）模式：
 * - 开关存在 localStorage，也可用 URL 强制：?demo=1
 * - 打开后所有请求带 X-Demo-Mode: 1，服务端在响应出口统一打码
 * - 前端只负责开关与标识，不在页面里逐字段处理
 */
const KEY = 'tide.demo';

export function isDemo() {
  try {
    const q = new URLSearchParams(window.location.search);
    if (q.get('demo') === '1') return true;
    if (q.get('demo') === '0') return false;
    const v = localStorage.getItem(KEY);
    return v === null ? true : v === '1';
  } catch {
    return false;
  }
}

export function setDemo(on) {
  localStorage.setItem(KEY, on ? '1' : '0');
}

/** 只有用户显式选择过才带请求头；没选过让服务端用全局默认（sys_config.demo.mode） */
export function demoHeader() {
  if (isDemo()) return '1';
  return '0';
}
