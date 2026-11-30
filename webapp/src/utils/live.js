// 直播/场次通用展示工具：状态中文化、按时间自动卡点判断、本地时间格式化
export const STATUS_LABEL = { DRAFT: '草稿', LIVE: '直播中', ENDED: '已结束', CANCELLED: '已取消' };
export const STATUS_TYPE = { DRAFT: 'info', LIVE: 'success', ENDED: 'warning', CANCELLED: 'danger' };

const STATUS_ORDER = { CANCELLED: 4, LIVE: 3, ENDED: 2, DRAFT: 1 };

/**
 * 按开始/结束时间自动推断状态（展示层，不改数据库）
 * - 取消 优先（人工取消锁定）
 * - 未到开始 → 草稿；开始~结束区间 → 直播中；已过结束 → 已结束
 * @param row 含 status / start / end 时间字段（start_at|planned_start_at, end_at|planned_end_at）
 */
export function statusByTime(row) {
  const store = row.status || 'DRAFT';
  const start = new Date(row.start_at || row.planned_start_at).getTime();
  const end = new Date(row.end_at || row.planned_end_at).getTime();
  if (!Number.isFinite(start) || !Number.isFinite(end)) return store;
  const now = Date.now();
  let inferred;
  if (now < start) inferred = 'DRAFT';
  else if (now <= end) inferred = 'LIVE';
  else inferred = 'ENDED';
  // 存储状态为人工终态(CANCELLED)时优先；否则取时间推断且不高于人工态优先级
  if (store === 'CANCELLED') return 'CANCELLED';
  if (STATUS_ORDER[inferred] >= STATUS_ORDER[store]) return inferred;
  return store;
}

const pad = (n) => String(n).padStart(2, '0');

/** 后端时间为 UTC(Date/ISO)，转本地时区显示 YYYY-MM-DD HH:MM */
export function loc(d) {
  if (d == null || d === '') return '--';
  const dt = new Date(d);
  if (Number.isNaN(dt.getTime())) return String(d).slice(0, 16).replace('T', ' ');
  return `${dt.getFullYear()}-${pad(dt.getMonth() + 1)}-${pad(dt.getDate())} ${pad(dt.getHours())}:${pad(dt.getMinutes())}`;
}

/** 仅本地 HH:MM */
export function hm(d) {
  if (d == null || d === '') return '--';
  const dt = new Date(d);
  if (Number.isNaN(dt.getTime())) return String(d).slice(0, 16).replace('T', ' ');
  return `${pad(dt.getHours())}:${pad(dt.getMinutes())}`;
}