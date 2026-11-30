// 全站枚举值 → 中文标签统一出口
// 平台（直播域）
export const PLATFORM_MAP = { DOUYIN: '抖音', SHIPINHAO: '视频号', XIAOHONGSHU: '小红书' };
export const PLATFORM_OPTIONS = ['DOUYIN', 'SHIPINHAO', 'XIAOHONGSHU'];
export const plat = (p) => PLATFORM_MAP[p] || p || '--';

// 直播场次状态
export const SESSION_STATUS = { DRAFT: '未开播', LIVE: '直播中', ENDED: '已结束', CANCELLED: '已取消' };
export const SESSION_STATUS_TYPE = { DRAFT: 'info', LIVE: 'success', ENDED: 'warning', CANCELLED: 'danger' };
export const sessionStatus = (s) => SESSION_STATUS[s] || s || '--';

// 线索状态
export const LEAD_STATUS = { NEW: '新线索', ASSIGNED: '已分配', FOLLOWING: '跟进中', CONVERTED: '已转化', LOST: '已流失', INVALID: '无效' };
export const LEAD_STATUS_TYPE = { NEW: 'info', ASSIGNED: 'primary', FOLLOWING: 'warning', CONVERTED: 'success', LOST: 'danger', INVALID: 'danger' };
export const leadStatus = (s) => LEAD_STATUS[s] || s || '--';

// 线索来源
export const LEAD_SOURCE = { DOUYIN_LIVE: '抖音直播', SHIPINHAO_LIVE: '视频号直播', XIAOHONGSHU_LIVE: '小红书直播', MANUAL: '手工录入', IMPORT: '批量导入' };
export const leadSource = (s) => LEAD_SOURCE[s] || s || '--';

// 花费对账状态
export const SPEND_STATUS = { PENDING: '待对账', CONFIRMED: '已对账', ADJUSTED: '已调整', SETTLED: '已核销' };
export const SPEND_STATUS_TYPE = { PENDING: 'warning', CONFIRMED: 'success', ADJUSTED: 'danger', SETTLED: 'primary' };
export const spendStatus = (s) => SPEND_STATUS[s] || s || '--';

// 主播状态
export const ANCHOR_STATUS = { ACTIVE: '启用', INACTIVE: '停用' };
export const ANCHOR_STATUS_TYPE = { ACTIVE: 'success', INACTIVE: 'info' };
export const anchorStatus = (s) => ANCHOR_STATUS[s] || s || '--';

// 连接器状态
export const CONNECTOR_STATUS = { ACTIVE: '正常', DISABLED: '已禁用', ERROR: '异常', AUTH_EXPIRED: '凭据过期' };
export const CONNECTOR_STATUS_TYPE = { ACTIVE: 'success', DISABLED: 'info', ERROR: 'danger', AUTH_EXPIRED: 'warning' };
export const connectorStatus = (s) => CONNECTOR_STATUS[s] || s || '--';

// 用户状态
export const USER_STATUS = { ACTIVE: '正常', DISABLED: '已禁用', PENDING: '待审批', LOCKED: '已锁定' };
export const USER_STATUS_TYPE = { ACTIVE: 'success', DISABLED: 'danger', PENDING: 'warning', LOCKED: 'danger' };
export const userStatus = (s) => USER_STATUS[s] || s || '--';

// 报告类型
export const REPORT_TYPE = { DAILY: '日报', WEEKLY: '周报', WEEKLY_LEADER: '领导周报', WEEKLY_CLIENT: '客户周报', MONTHLY: '月报' };
export const reportType = (t) => REPORT_TYPE[t] || t || '--';

// 报告状态
export const REPORT_STATUS = { DRAFT: '草稿', MISSING: '待补全', FINAL: '定稿', PUBLISHED: '已发布' };
export const REPORT_STATUS_TYPE = { DRAFT: 'info', MISSING: 'warning', FINAL: 'primary', PUBLISHED: 'success' };
export const reportStatus = (s) => REPORT_STATUS[s] || s || '--';

// 分发状态
export const DISTRIB_STATUS = { PENDING: '待发送', SENT: '已发送', FAILED: '失败', RETRY: '重试中', DUP: '重复', SKIPPED: '跳过' };
export const DISTRIB_STATUS_TYPE = { PENDING: 'warning', SENT: 'success', FAILED: 'danger', RETRY: 'warning', DUP: 'info', SKIPPED: 'info' };
export const distribStatus = (s) => DISTRIB_STATUS[s] || s || '--';

// 知识库状态
export const KNOWLEDGE_STATUS = { DRAFT: '草稿', PUBLISHED: '已发布' };
export const KNOWLEDGE_STATUS_TYPE = { DRAFT: 'info', PUBLISHED: 'success' };
export const knowledgeStatus = (s) => KNOWLEDGE_STATUS[s] || s || '--';

// 审计动作
export const AUDIT_ACTION = {
  LOGIN: '登录', LOGOUT: '登出', EXPORT: '导出', DELETE: '删除',
  RBAC_CHANGE: '权限变更', CREDENTIAL_ACCESS: '凭据访问', CONFIG_CHANGE: '配置修改',
  APPROVE: '审批通过', REJECT: '审批驳回', SEND: '发送', IMPORT: '导入',
};
export const auditAction = (a) => AUDIT_ACTION[a] || a || '--';

// 性别
export const GENDER = { MALE: '男', FEMALE: '女', UNKNOWN: '未知' };
export const gender = (g) => GENDER[g] || g || '--';

// 采集任务调度类型
export const SCHEDULE_TYPE = { CRON: '定时', INTERVAL: '间隔' };
export const scheduleType = (s) => SCHEDULE_TYPE[s] || s || '--';

// 分配方式
export const ASSIGN_WAY = { MANUAL: '手动分配', AUTO_RULE: '自动分配' };
export const assignWay = (w) => ASSIGN_WAY[w] || w || '--';

// 报告缺失策略
export const MISSING_POLICY = { NONE: '忽略', WARNING: '标记缺失', BLOCK: '禁止发布' };
export const missingPolicy = (p) => MISSING_POLICY[p] || p || '--';

// 通用：从 {code, label} 映射里取中文
export const zh = (map, code) => map && map[code] ? map[code] : (code || '--');