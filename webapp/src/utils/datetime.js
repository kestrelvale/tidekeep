// 统一时间格式化（修复“显示 UTC 差 8h”问题）
// 后端返回的是 timestamptz 序列化成的 UTC ISO 串（如 2026-09-10T14:52:00.000Z），
// 直接用 slice 截会显示成 UTC（比北京时间慢 8 小时）。本工具统一转本地时区显示。

function toDate(v) {
  if (v == null || v === '') return null;
  const d = new Date(v);
  return Number.isNaN(d.getTime()) ? null : d;
}
const p2 = (n) => String(n).padStart(2, '0');

/** 本地时间：YYYY-MM-DD HH:mm */
export function fmtDateTime(v) {
  const d = toDate(v);
  if (!d) return String(v || '').slice(0, 16).replace('T', ' ') || '--';
  return `${d.getFullYear()}-${p2(d.getMonth() + 1)}-${p2(d.getDate())} ${p2(d.getHours())}:${p2(d.getMinutes())}`;
}

/** 本地时区下的 HH:mm（不含日期） */
export function fmtTimeOnly(v) {
  const d = toDate(v);
  if (!d) return String(v || '').slice(-2) || '--';
  return `${p2(d.getHours())}:${p2(d.getMinutes())}`;
}