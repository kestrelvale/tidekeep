/**
 * 动效编排：路由切换后把指标卡里的数字从 0 滚到目标值。
 * 只在进入页面时跑一次，页面后续的局部刷新不重跑，避免数字乱跳。
 */

const prefersReduced = () =>
  typeof window !== 'undefined' &&
  window.matchMedia &&
  window.matchMedia('(prefers-reduced-motion: reduce)').matches;

const NUMBER_RE = /(-?\d[\d,]*\.?\d*)/;

function animateNumber(el, from, to, text, dur) {
  const start = performance.now();
  const step = (now) => {
    const p = Math.min(1, (now - start) / dur);
    const eased = 1 - Math.pow(1 - p, 3);
    const val = from + (to - from) * eased;
    const decimals = (text.split('.')[1] || '').replace(/[^\d]/g, '').length;
    const shown = val.toLocaleString('zh-CN', {
      minimumFractionDigits: decimals,
      maximumFractionDigits: decimals,
    });
    el.textContent = text.replace(NUMBER_RE, shown);
    if (p < 1) requestAnimationFrame(step);
    else el.textContent = text;
  };
  requestAnimationFrame(step);
}

function countUp(root = document) {
  if (prefersReduced()) return;
  const nodes = root.querySelectorAll('.metric-card .value, .metric-card .v');
  nodes.forEach((el) => {
    if (el.dataset.counted === '1') return;
    const text = (el.textContent || '').trim();
    const m = text.match(NUMBER_RE);
    if (!m) return;
    const target = parseFloat(m[0].replace(/,/g, ''));
    if (!isFinite(target) || target === 0) return;
    el.dataset.counted = '1';
    animateNumber(el, 0, target, text, 620);
  });
}

/** 每次路由进入后触发一次数字滚动；等 DOM 渲染完再取节点 */
export function installMotion(router) {
  router.afterEach(() => {
    if (prefersReduced()) return;
    requestAnimationFrame(() => setTimeout(() => countUp(), 40));
  });
}
