// 主题注册表：新增皮肤只要在这里加一项 + theme.css 里补一组变量
export const THEMES = [
  { key: 'tide', name: '潮汐', desc: '深海青 · 珊瑚', swatches: ['#0e6e7e', '#ff7a59', '#f2f6f8'] },
  { key: 'dusk', name: '暮色', desc: '深色 · 暖琥珀', swatches: ['#0b1116', '#35b3a6', '#ffb86b'] },
  { key: 'paper', name: '素纸', desc: '极简亮 · 单蓝', swatches: ['#faf9f6', '#2f6fed', '#141414'] },
];

const KEY = 'tide.theme';

export function currentTheme() {
  return localStorage.getItem(KEY) || 'tide';
}

export function applyTheme(key, animate = true) {
  const root = document.documentElement;
  if (animate) {
    root.classList.add('theme-switching');
    setTimeout(() => root.classList.remove('theme-switching'), 340);
  }
  root.dataset.theme = key;
  localStorage.setItem(KEY, key);
  // 图表是 canvas，跟着主题重绘一次
  window.dispatchEvent(new CustomEvent('themechange', { detail: { key } }));
}

export function initTheme() {
  applyTheme(currentTheme(), false);
}
