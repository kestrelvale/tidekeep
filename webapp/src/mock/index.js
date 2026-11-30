/**
 * 静态演示数据层（GitHub Pages 用）
 *
 * 目的：运营台前端依赖 `/api` 后端，Pages 上没有后端。
 * 做法：接管 axios 的 adapter，按「方法 + 路径」返回脱敏的合成数据，
 *       形状对着 backend/src/routes/*.js 的 sendOk 端点抄，保证页面能渲染。
 * 边界：这是演示数据，不是真实业务数据；所有姓名/手机均为虚构，手机号只保留
 *       「138****0000」形式（后端脱敏口径），不含任何真实用户信息。
 * 启用：仅在 `__STATIC_DEMO__` 构建里安装，正常构建/生产不受影响。
 */

// ---------- 虚构基础数据（全部脱敏） ----------
const DAY = 86400000;
const now = () => new Date();
const iso = (d, h = 10) => new Date(d.getFullYear(), d.getMonth(), d.getDate(), h, 0, 0).toISOString();
const day = (offset = 0) => new Date(Date.now() + offset * DAY);
const ymd = (d) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;

const PLATFORMS = ['DOUYIN', 'SHIPINHAO', 'XIAOHONGSHU'];
const PLATFORM_NAME = { DOUYIN: '\u6296\u97f3', SHIPINHAO: '\u89c6\u9891\u53f7', XIAOHONGSHU: '\u5c0f\u7ea2\u4e66' };

const ANCHORS = [
  { id: 1, name: '小满', gender: 'F', tags: '美妆 · 东北', status: 'ACTIVE', session_count: 42, avg_lead: 38, platform_names: '抖音/视频号' },
  { id: 2, name: '阿禾', gender: 'F', tags: '家居 · 江浙', status: 'ACTIVE', session_count: 35, avg_lead: 31, platform_names: '视频号' },
  { id: 3, name: '老周', gender: 'M', tags: '数码 · 华北', status: 'ACTIVE', session_count: 28, avg_lead: 25, platform_names: '抖音' },
  { id: 4, name: '七喜', gender: 'F', tags: '食品 · 川渝', status: 'RESTING', session_count: 19, avg_lead: 22, platform_names: '小红书' },
];

const CAMPAIGNS = [
  { id: 11, live_date: ymd(day(-2)), platform_names: '抖音 / 视频号', platforms: ['DOUYIN', 'SHIPINHAO'], push: true, session_count: 3, lead_count: 168, spend_amount: 32600, started: true, total: 3, status: 'DONE' },
  { id: 12, live_date: ymd(day(-1)), platform_names: '抖音', platforms: ['DOUYIN'], push: true, session_count: 2, lead_count: 132, spend_amount: 21800, started: true, total: 2, status: 'DONE' },
  { id: 13, live_date: ymd(day(0)), platform_names: '抖音 / 视频号 / 小红书', platforms: ['DOUYIN', 'SHIPINHAO', 'XIAOHONGSHU'], push: true, session_count: 4, lead_count: 96, spend_amount: 15200, started: true, total: 4, status: 'LIVE' },
  { id: 14, live_date: ymd(day(1)), platform_names: '视频号', platforms: ['SHIPINHAO'], push: false, session_count: 2, lead_count: 0, spend_amount: 0, started: false, total: 2, status: 'PLANNED' },
  { id: 15, live_date: ymd(day(2)), platform_names: '抖音', platforms: ['DOUYIN'], push: false, session_count: 3, lead_count: 0, spend_amount: 0, started: false, total: 3, status: 'PLANNED' },
];

const SESSIONS = [
  { id: 101, parent_id: null, campaign_id: 13, campaign_title: '夏季家清 · 618 预热', session_title: '夏季家清 · 618 预热 · 上半场', platform: 'DOUYIN', platforms: ['DOUYIN'], session_seq: 1, anchor_name: 'Lin Xiaoman', advisor_name: 'Qian', topic: '家清专场', start_at: iso(day(0), 10), end_at: iso(day(0), 12), actual_start_at: iso(day(0), 10), actual_end_at: iso(day(0), 12), live_duration_min: 118, viewer_count: 5820, online_count: 342, peak_online: 486, lead_count: 42, convert_count: 12, spend_amount: 6200, paid_amount: 43800, spend_status: 'PUSHED', live_status: 'LIVE', missing_flags: [], version: 3 },
  { id: 102, parent_id: null, campaign_id: 13, campaign_title: '夏季家清 · 618 预热', session_title: '夏季家清 · 618 预热 · 下半场', platform: 'SHIPINHAO', platforms: ['SHIPINHAO'], session_seq: 2, anchor_name: 'Chen He', advisor_name: 'Wang', topic: '家清专场', start_at: iso(day(0), 14), end_at: iso(day(0), 16), actual_start_at: iso(day(0), 14), actual_end_at: null, live_duration_min: 62, viewer_count: 2360, online_count: 128, peak_online: 210, lead_count: 21, convert_count: 5, spend_amount: 2800, paid_amount: 0, spend_status: 'PUSHED', live_status: 'LIVE', missing_flags: ['lead_count'], version: 1 },
  { id: 103, parent_id: null, campaign_id: 12, campaign_title: '美妆日用 · 618 首日', session_title: '美妆日用 · 618 首日 · 上午场', platform: 'DOUYIN', platforms: ['DOUYIN'], session_seq: 1, anchor_name: 'Zhou Yuan', advisor_name: 'Li', topic: '美妆专场', start_at: iso(day(-1), 9), end_at: iso(day(-1), 11), actual_start_at: iso(day(-1), 9), actual_end_at: iso(day(-1), 11), live_duration_min: 126, viewer_count: 10240, online_count: 0, peak_online: 902, lead_count: 76, convert_count: 21, spend_amount: 10400, paid_amount: 132000, spend_status: 'PUSHED', live_status: 'ENDED', missing_flags: [], version: 4 },
  { id: 104, parent_id: null, campaign_id: 12, campaign_title: '美妆日用 · 618 首日', session_title: '美妆日用 · 618 首日 · 晚间场', platform: 'DOUYIN', platforms: ['DOUYIN'], session_seq: 2, anchor_name: 'Sun Qi', advisor_name: 'Zhao', topic: '美妆专场', start_at: iso(day(-1), 19), end_at: iso(day(-1), 22), actual_start_at: iso(day(-1), 19), actual_end_at: iso(day(-1), 22), live_duration_min: 168, viewer_count: 8640, online_count: 0, peak_online: 728, lead_count: 56, convert_count: 15, spend_amount: 8600, paid_amount: 96400, spend_status: 'PUSHED', live_status: 'ENDED', missing_flags: [], version: 3 },
  { id: 105, parent_id: null, campaign_id: 11, campaign_title: '家居日用 · 618 预热', session_title: '家居日用 · 618 预热 · 午间场', platform: 'SHIPINHAO', platforms: ['SHIPINHAO'], session_seq: 1, anchor_name: 'Lin Xiaoman', advisor_name: 'Qian', topic: '家居专场', start_at: iso(day(-2), 12), end_at: iso(day(-2), 14), actual_start_at: iso(day(-2), 12), actual_end_at: iso(day(-2), 14), live_duration_min: 132, viewer_count: 4120, online_count: 0, peak_online: 366, lead_count: 88, convert_count: 19, spend_amount: 11200, paid_amount: 148000, spend_status: 'PUSHED', live_status: 'ENDED', missing_flags: [], version: 2 },
  { id: 106, parent_id: null, campaign_id: 11, campaign_title: '家居日用 · 618 预热', session_title: '家居日用 · 618 预热 · 晚间场', platform: 'DOUYIN', platforms: ['DOUYIN'], session_seq: 2, anchor_name: 'Chen He', advisor_name: 'Wang', topic: '家居专场', start_at: iso(day(-2), 20), end_at: iso(day(-2), 22), actual_start_at: iso(day(-2), 20), actual_end_at: iso(day(-2), 22), live_duration_min: 104, viewer_count: 6210, online_count: 0, peak_online: 512, lead_count: 80, convert_count: 16, spend_amount: 21400, paid_amount: 172600, spend_status: 'PUSHED', live_status: 'ENDED', missing_flags: [], version: 5 },
  { id: 107, parent_id: null, campaign_id: 14, campaign_title: '母婴 · 端午专场', session_title: '母婴 · 端午专场 · 上午', platform: 'SHIPINHAO', platforms: ['SHIPINHAO'], session_seq: 1, anchor_name: 'Zhou Yuan', advisor_name: 'Li', topic: '母婴专场', start_at: iso(day(1), 10), end_at: iso(day(1), 12), actual_start_at: null, actual_end_at: null, live_duration_min: null, viewer_count: 0, online_count: 0, peak_online: 0, lead_count: 0, convert_count: 0, spend_amount: 0, paid_amount: 0, spend_status: 'UNPUSHED', live_status: 'PLANNED', missing_flags: [], version: 1 },
];

const LEADS = Array.from({ length: 28 }).map((_, i) => {
  const st = ['NEW', 'ASSIGNED', 'FOLLOWING', 'CONVERTED', 'INVALID'][i % 5];
  return {
    id: 9001 + i,
    platform: PLATFORMS[i % 3],
    lead_source: ['DOUYIN_LIVE', 'SHIPINHAO_LIVE', 'XIAOHONGSHU_LIVE'][i % 3],
    lead_status: st,
    user_source: ['直播间留资', '评论区私信', '组件点击'][i % 3],
    user_name: `客户${String(i + 1).padStart(2, '0')}`,
    phone_normal: `138****${String(1000 + i).slice(0, 4)}`,
    leave_time: iso(day(-(i % 5)), 9 + (i % 10)),
    created_at: iso(day(-(i % 5)), 9 + (i % 10)),
    next_follow_time: st === 'ASSIGNED' || st === 'FOLLOWING' ? iso(day(1), 10) : null,
    next_follow_at: st === 'ASSIGNED' || st === 'FOLLOWING' ? iso(day(1), 10) : null,
    assignee_id: 21 + (i % 4),
    sales_owner: ['王顾问', '李顾问', '赵顾问', '孙顾问'][i % 4],
    host_anchor: ['小满', '阿禾', '老周', '七喜'][i % 4],
    follow_count: i % 6,
    private_interact: i % 2 === 0,
    live_comment: i % 3 === 0 ? '想了解下有没有优惠' : '',
    needDecision: i % 9 === 0,
  };
});

const REPORTS = [
  { report_id: 501, report_date: ymd(day(-1)), report_type: 'DAILY', report_week: null, report_year: null, period_start: ymd(day(-1)), period_end: ymd(day(-1)), report_status: 'SENT', template_id: 1, summary: '昨日双平台开播 2 场，留资 132 条，单客成本 165 元，环比下降 8%。', content_json: {}, metric_snapshot_json: { lead_count: 132, spend: 21800, cpl: 165 }, missing_field_tags: [] },
  { report_id: 502, report_date: ymd(day(-3)), report_type: 'WEEKLY', report_week: 24, report_year: 2026, period_start: ymd(day(-9)), period_end: ymd(day(-3)), report_status: 'SENT', template_id: 2, summary: '第 24 周：留资 613 条，转化 142 条，视频号占比提升 6pct。', content_json: {}, metric_snapshot_json: { lead_count: 613, convert: 142 }, missing_field_tags: [] },
  { report_id: 503, report_date: ymd(day(0)), report_type: 'DAILY', report_week: null, report_year: null, period_start: ymd(day(0)), period_end: ymd(day(0)), report_status: 'DRAFT', template_id: 1, summary: '今日进行中，午间数据待补齐。', content_json: {}, metric_snapshot_json: {}, missing_field_tags: ['lead_count', 'spend'] },
];

// ---------- 工具 ----------
const page = (q = {}) => {
  const p = Math.max(1, parseInt(q.page, 10) || 1);
  const s = Math.min(100, Math.max(1, parseInt(q.size, 10) || 20));
  return { page: p, size: s, offset: (p - 1) * s };
};
const paged = (list, q) => {
  const { page: p, size: s, offset } = page(q);
  return { list: list.slice(offset, offset + s), total: list.length, page: p, size: s };
};
const delay = (ms = 40) => new Promise((r) => setTimeout(r, ms));

// ---------- 端点表 ----------
// key: "METHOD path"，value: (ctx) => data
const ROUTES = {
  'POST /auth/login': () => ({
    token: 'demo-static-token',
    refresh_token: 'demo-static-refresh',
    expires_in: 7200,
    first_login: false,
    user: demoUser(),
  }),
  'POST /auth/logout': () => ({ logged_out: true }),
  'POST /auth/set-password': () => ({ id: 1, set: true }),
  'GET /auth/me': () => demoMe(),
  'POST /auth/sms-code': () => ({ sent: true, expires_in: 300, dev_code: '123456' }),
  'POST /auth/forgot-password': () => ({ sent: true }),
  'POST /auth/invite-apply': () => ({ applied: true }),
  'POST /auth/approve/1': () => ({ approved: true }),

  'GET /workbench/today': () => workbenchToday(),
  'GET /workbench/todo': () => ({ todo_total: 6, todo_overdue: 2, list: [] }),
  'GET /workbench/monitor': () => ({ live_matrix: SESSIONS.filter((s) => s.live_status === 'LIVE') }),
  'POST /workbench/ai/analyze': () => ({ text: '（演示模式）AI 分析需连接后端，此处为静态占位。' }),

  'GET /campaigns': ({ q }) => paged(CAMPAIGNS, q),
  'GET /campaigns/11': () => CAMPAIGNS[0],
  'POST /campaigns': () => ({ id: 99 }),
  'PATCH /campaigns/11': () => ({ updated: true }),
  'DELETE /campaigns/11': () => ({ deleted: true }),

  'GET /sessions': ({ q }) => {
    const list = SESSIONS.filter((s) => !q.platform || s.platforms.includes(q.platform));
    return paged(list, q);
  },
  'GET /sessions/101': () => SESSIONS[0],
  'PATCH /sessions/101': () => ({ updated: true }),

  'GET /schedules': () => ({ list: SESSIONS.filter((s) => s.live_status === 'PLANNED' || s.live_status === 'LIVE'), total: 2 }),
  'GET /sessions/missing': () => ({ list: [], total: 0 }),

  'GET /anchors': () => ({ list: ANCHORS, total: ANCHORS.length }),
  'POST /anchors': () => ({ id: 9 }),
  'PATCH /anchors/1': () => ({ updated: true }),

  'GET /leads': ({ q }) => {
    const list = LEADS.filter((l) => !q.lead_status || l.lead_status === q.lead_status);
    return paged(list, q);
  },
  'GET /leads/mine': ({ q }) => paged(LEADS.filter((l) => l.assignee_id === 21), q),
  'GET /leads/queue': ({ q }) => paged(LEADS.filter((l) => l.lead_status === 'NEW'), q),
  'GET /leads/overview': () => ({
    total: LEADS.length, today: 42, converted: 18,
    byStatus: ['NEW', 'ASSIGNED', 'FOLLOWING', 'CONVERTED', 'INVALID'].map((s) => ({ status: s, count: LEADS.filter((l) => l.lead_status === s).length })),
  }),
  // 线索看板：趋势 / 平台 / 漏斗 / 榜单，形状对齐 views/leads/Board.vue 的读取口径
  'GET /leads/board': () => {
    const daily = Array.from({ length: 14 }).map((_, i) => ({
      label: ymd(day(i - 13)),
      lead: 60 + ((i * 7) % 45),
      spend: 8200 + ((i * 1300) % 6400),
    }));
    return {
      trend: {
        daily,
        totals: { lead: daily.reduce((a, x) => a + x.lead, 0), spend: daily.reduce((a, x) => a + x.spend, 0) },
      },
      platform: PLATFORMS.map((p, i) => ({ platform: p, lead_count: 168 - i * 40 })),
      funnel: { new: 468, assigned: 402, following: 286, converted: 132, invalid: 36 },
      anchor_top: ANCHORS.map((a) => ({ name: a.name, lead_count: a.session_count * 4 })),
      sales_top: [
        { name: '顾问 A', lead_count: 96 }, { name: '顾问 B', lead_count: 74 },
        { name: '顾问 C', lead_count: 58 }, { name: '顾问 D', lead_count: 41 },
      ],
      source: [{ source: 'LIVE_ROOM', lead_count: 212 }, { source: 'COMMENT', lead_count: 96 }, { source: 'DM', lead_count: 74 }, { source: 'MANUAL', lead_count: 38 }],
      cpl: 46.2,
      roi: 3.8,
      ai: { bullet: ['近 14 天线索量在周末上扬，投放节奏与场次错开了半天', '抖音单客成本最低，视频号转化率最高', '建议把下周预算的 30% 挪到视频号'] },
    };
  },
  'GET /leads/trend': () => ({
    days: Array.from({ length: 7 }).map((_, i) => ymd(day(i - 6))),
    leads: [38, 52, 47, 63, 58, 71, 42],
    convert: [8, 12, 9, 15, 14, 18, 12],
  }),
  'GET /leads/9001': () => ({ ...LEADS[0], followups: [] }),
  'POST /leads/batch-assign': () => ({ assigned: 5 }),

  'GET /analytics/overview': () => analyticsOverview(),
  'GET /analytics/live': () => ({
    byPlatform: PLATFORMS.map((p, i) => ({ platform: p, sessions: 3 + i, watch: 12000 - i * 2600, lead_count: 168 - i * 40, spend: 32600 - i * 8000 })),
    bySession: SESSIONS.filter((s) => s.live_status === 'ENDED').map((s) => ({ session_id: s.id, title: s.session_title, platform: s.platform, watch: s.viewer_count, lead_count: s.lead_count })),
    trend: Array.from({ length: 7 }).map((_, i) => ({ date: ymd(day(i - 6)), lead_count: 40 + i * 6, watch: 8000 + i * 400 })),
    norms: {},
  }),
  'GET /analytics/leads': () => analyticsLeads(),
  'GET /analytics/roi': () => ({
    byPlatform: PLATFORMS.map((p, i) => ({ platform: p, spend: 32600 - i * 9000, revenue: 186000 - i * 52000, roi: 4.2 - i * 0.6, cpl: 165 + i * 20 })),
    trend: Array.from({ length: 7 }).map((_, i) => ({ date: ymd(day(i - 6)), spend: 18000 + i * 900, revenue: 92000 + i * 4200 })),
    summary: { total_spend: 65200, total_revenue: 398000, roi: 6.1, cpl: 158 },
  }),
  'GET /analytics/forecast': () => ({
    forecast: Array.from({ length: 7 }).map((_, i) => ({ date: ymd(day(i + 1)), lead_low: 45 + i * 3, lead_mid: 55 + i * 3, lead_high: 68 + i * 3 })),
    notes: '（演示数据）预测基于近 14 天均值。',
  }),
  'GET /analytics/timeslot': () => ({
    hours: Array.from({ length: 24 }).map((_, i) => ({ hour: i, lead_count: i < 8 ? i * 2 : i < 13 ? 28 + i : i < 18 ? 12 + (i % 5) * 3 : 6 })),
  }),
  'GET /analytics/anchor': () => ({ list: ANCHORS.map((a) => ({ anchor_id: a.id, anchor_name: a.name, sessions: a.session_count, lead_count: a.avg_lead * 10, spend: a.avg_lead * 900 })) }),
  'GET /analytics/comment': () => ({
    sessionRows: SESSIONS.filter((s) => s.live_status === 'ENDED').map((s) => ({ session_id: s.id, title: s.session_title, comment_count: 420 + s.id % 100, lead_count: s.lead_count })),
    byAnchor: ANCHORS.map((a) => ({ anchor_name: a.name, comment_count: 380 + a.id * 40 })),
    norms: { comment_to_lead_rate: 0.08, interact_rate: 0.12 },
  }),

  'GET /reports': ({ q }) => paged(REPORTS, q),
  'GET /reports/501': () => REPORTS[0],
  'POST /reports': () => ({ report_id: 599 }),
  'GET /reports/templates': () => ({ list: [{ id: 1, name: '日播简报', type: 'DAILY' }, { id: 2, name: '周度复盘', type: 'WEEKLY' }] }),
  'GET /reports/distribution': () => ({ list: [{ id: 1, report_id: 501, channel: 'WECOM', sent_at: iso(day(-1), 9) }] }),

  'GET /topics': ({ q }) => paged([{ id: 1, title: '夏季家清怎么选', platform: 'DOUYIN', score: 92, status: 'NEW' }, { id: 2, title: '母婴好物清单', platform: 'XIAOHONGSHU', score: 87, status: 'NEW' }], q),
  'POST /topics/sync': () => ({ synced: 2 }),
  'PATCH /topics/1': () => ({ updated: true }),

  'GET /meta/platforms': () => ({ platforms: PLATFORMS }),
  'GET /meta/enums': () => ({
    lead_status: ['NEW', 'ASSIGNED', 'FOLLOWING', 'CONVERTED', 'INVALID'],
    live_status: ['PLANNED', 'LIVE', 'ENDED', 'CANCELLED'],
    report_type: ['DAILY', 'WEEKLY', 'MONTHLY'],
  }),
  'GET /menus': () => ({ list: menuTree() }),
  'GET /notifications/unread-count': () => ({ count: 2 }),
  'GET /notifications/logs': ({ q }) => paged([
    { id: 1, title: '昨日日报已生成', content: '日播简报已生成并发送企微群。', is_read: false, created_at: iso(day(-1), 9) },
    { id: 2, title: '场次缺指标提醒', content: '场次 102 缺少留资数，请补充。', is_read: false, created_at: iso(day(0), 10) },
  ], q),
  'POST /notifications/read-all': () => ({ read: true }),
  'POST /notifications/1/read': () => ({ read: true }),

  'GET /settings': () => ({ settings: { demo_mode: true, notice_channel: 'WECOM' } }),
  'POST /settings': () => ({ saved: true }),
  'GET /config': () => ({ demo: { mode: true } }),
  'GET /config/wecom': () => ({ webhook_configured: false }),

  'GET /users': () => ({ list: [
    { id: 1, account_name: 'admin', display_name: '管理员', phone: '138****0000', role_codes: ['SUPER_ADMIN'], status: 'ACTIVE' },
    { id: 2, account_name: 'operator', display_name: '运营专员', phone: '138****0001', role_codes: ['OPERATOR'], status: 'ACTIVE' },
    { id: 3, account_name: 'leader', display_name: '运营负责人', phone: '138****0002', role_codes: ['LEADER'], status: 'ACTIVE' },
  ], total: 3 }),
  'GET /roles': () => ({ list: [
    { id: 1, role_code: 'SUPER_ADMIN', role_name: '超级管理员' },
    { id: 2, role_code: 'OPERATOR', role_name: '运营专员' },
    { id: 3, role_code: 'LEADER', role_name: '运营负责人' },
  ], total: 3 }),
  'GET /audit': ({ q }) => paged([{ id: 1, actor: 'admin', action: 'LOGIN', target: 'auth', created_at: iso(day(0), 9) }], q),
  'GET /knowledge/docs': ({ q }) => paged([{ id: 1, title: '直播间话术 SOP', updated_at: iso(day(-4), 15) }], q),
  'GET /connectors': () => ({ list: [{ id: 1, name: '抖音直播', status: 'ONLINE' }, { id: 2, name: '视频号', status: 'ONLINE' }] }),
  'GET /collect-tasks': () => ({ list: [{ id: 1, name: '每日线索同步', cron: '0 2 * * *', status: 'ENABLED' }] }),
  'GET /collect-tasks/health': () => ({ healthy: true, last_run_at: iso(day(0), 2) }),
  'GET /legacy/leads': ({ q }) => paged([], q),
  'GET /staging': ({ q }) => paged([], q),
  'GET /dispatch/configs': () => ({ list: [] }),
  'GET /dispatch/fields': () => ({ fields: [] }),
  'GET /dispatch/preview': () => ({ preview: [] }),
  'GET /spend': ({ q }) => paged(SESSIONS.filter((s) => s.spend_amount > 0).map((s) => ({ id: s.id, session_id: s.id, platform: s.platform, amount: s.spend_amount, spend_date: s.start_at.slice(0, 10) })), q),
};

// ---------- 具体响应体 ----------
function demoUser() {
  return {
    id: 1, account_name: 'admin', display_name: '演示管理员',
    phone: '138****0000', email: null,
    role_codes: ['SUPER_ADMIN', 'OPERATOR', 'LEADER'],
    data_scope: 'ORGANIZATION', org_id: null,
  };
}

const MENU_PERMS = ['*'];

function demoMe() {
  return {
    user: demoUser(),
    permissions: { menu: MENU_PERMS, action_perms: MENU_PERMS, menu_tree: menuTree() },
    config: { phone_full_visible_role: false, demo_mode: true },
  };
}

function menuTree() {
  return [
    { path: '/workbench', title: '工作台', icon: 'DataBoard', children: [{ path: '/workbench/overview', title: '今日作战' }] },
    {
      path: '/live', title: '直播管理', icon: 'VideoCamera', children: [
        { path: '/live/campaigns', title: '直播活动' },
        { path: '/live/sessions', title: '场次台账' },
        { path: '/live/schedule', title: '排班日历' },
        { path: '/live/anchors', title: '主播矩阵' },
        { path: '/live/comments', title: '评论洞察' },
        { path: '/live/spend', title: '投流花费' },
      ],
    },
    {
      path: '/leads', title: '线索中心', icon: 'User', children: [
        { path: '/leads/ledger', title: '线索台账' },
        { path: '/leads/assign-queue', title: '待分配池' },
        { path: '/leads/my-followups', title: '我的跟进' },
        { path: '/leads/board', title: '线索看板' },
      ],
    },
    {
      path: '/analytics', title: '经营分析', icon: 'TrendCharts', children: [
        { path: '/analytics/overview', title: '经营总览' },
        { path: '/analytics/live', title: '直播多维' },
        { path: '/analytics/leads', title: '获客分析' },
        { path: '/analytics/roi', title: '投入产出' },
      ],
    },
    {
      path: '/reports', title: '报告中心', icon: 'Document', children: [
        { path: '/reports/list', title: '报告库' },
        { path: '/reports/templates', title: '模板' },
        { path: '/reports/version-compare', title: '版本对比' },
        { path: '/reports/distribution', title: '分发记录' },
      ],
    },
    {
      path: '/governance', title: '治理中心', icon: 'Setting', children: [
        { path: '/governance/connectors', title: '数据源' },
        { path: '/governance/collect-tasks', title: '采集任务' },
        { path: '/governance/users', title: '成员与角色' },
        { path: '/governance/audit', title: '审计' },
        { path: '/governance/config', title: '系统配置' },
        { path: '/governance/notifications', title: '通知' },
        { path: '/governance/knowledge', title: '知识库' },
        { path: '/governance/legacy', title: '旧数据' },
        { path: '/governance/staging', title: '数据清洗' },
      ],
    },
  ];
}

function workbenchToday() {
  const live = SESSIONS.filter((s) => s.live_status === 'LIVE');
  const leadToday = 42 + 21;
  const convertToday = 12 + 5;
  const spendTotal = SESSIONS.filter((s) => s.id <= 106).reduce((a, s) => a + s.spend_amount, 0);
  return {
    date: ymd(new Date()),
    sessions: SESSIONS.filter((s) => s.start_at.slice(0, 10) === ymd(new Date())).map((s) => ({
      session_id: s.id, session_title: s.session_title, platform: s.platform,
      anchor_name: s.anchor_name, consultant_name: s.advisor_name,
      plan_start_at: s.start_at, plan_end_at: s.end_at,
      session_status: s.live_status, online_count: s.online_count,
      spend: s.spend_amount, lead_count: s.lead_count, convert_count: s.convert_count,
      cpl: s.lead_count ? Math.round(s.spend_amount / s.lead_count) : null,
      version: s.version,
    })),
    funnel: {
      watch_count: 16800, viewer_count: 126000, peak_online: 924,
      interact_count: 4200, component_clicks: 1860, comment_count: 2260, add_fans: 380,
      lead_count: leadToday, conversion_count: convertToday,
      view_to_viewer_rate: 0.133, viewer_to_lead_rate: 0.0005,
      conversion_rate: 0.385,
    },
    cost_card: {
      total_spend: 35200, lead_count: leadToday, cpl: 168,
      conversion_count: convertToday, conversion_rate: 0.385, roi: 6.1,
      mom_delta: -0.08, spend_missing_sessions: 1,
    },
    todo: { todo_total: 6, todo_overdue: 2 },
    refreshed_at: new Date().toISOString(),
    live_count: live.length,
  };
}

function analyticsOverview() {
  const byPlatform = PLATFORMS.map((p, i) => ({
    platform: p, lead_count: 168 - i * 52, spend: 32600 - i * 9800,
    cpl: 194 + i * 44, conversions: 42 - i * 12, sessions: 3 - i,
  }));
  return {
    period: { dateFrom: ymd(day(-6)), dateTo: ymd(day(0)) },
    prevPeriod: { dateFrom: ymd(day(-13)), dateTo: ymd(day(-7)) },
    kpis: {
      watch: 93600, viewer: 468000, lead_count: 613, convert_count: 142,
      spend: 65200, sessions: 21, fans: 2860, peak: 1240, exposure: 1860000,
      interact: 16800, component_clicks: 9420,
      cpl: 106, roi: 6.1, single_customer_cost: 459,
      conversion_rate: 0.00131, convert_rate: 0.2317,
      growth: { lead_count: 0.12, spend: -0.05, exposure: 0.18, watch: 0.09 },
    },
    funnel: [
      { stage: 'exposure', name: '曝光', value: 1860000, rate: 0.5032 },
      { stage: 'watch', name: '观看', value: 93600, rate: 0.1795 },
      { stage: 'interact', name: '互动', value: 16800, rate: 0.5607 },
      { stage: 'component_clicks', name: '组件点击', value: 9420, rate: 0.0651 },
      { stage: 'lead_count', name: '全场景线索', value: 613, rate: null },
    ],
    cpuVsCpl: { cpl: 106, single_customer_cost: 459, gapNote: '消耗/转化缺口' },
    byPlatform,
    byPlatformUnified: byPlatform,
  };
}

function analyticsLeads() {
  return {
    total: LEADS.length,
    lead_count: LEADS.length,
    statusFunnel: ['NEW', 'ASSIGNED', 'FOLLOWING', 'CONVERTED', 'INVALID'].map((s) => ({
      status: s, count: LEADS.filter((l) => l.lead_status === s).length,
    })),
    bySource: ['DOUYIN_LIVE', 'SHIPINHAO_LIVE', 'XIAOHONGSHU_LIVE'].map((s, i) => ({
      source: s, count: 40 - i * 11, rate: 0.24 - i * 0.05,
    })),
    trend: Array.from({ length: 7 }).map((_, i) => ({ date: ymd(day(i - 6)), lead_count: 60 + i * 4, convert: 14 + i })),
  };
}

// ---------- 安装器 ----------
export function installDemoMock(http) {
  http.defaults.adapter = async (config) => {
    await delay();
    const method = (config.method || 'get').toUpperCase();
    const url = (config.url || '').split('?')[0];
    const q = { ...(config.params || {}) };
    const body = typeof config.data === 'string' ? (() => { try { return JSON.parse(config.data); } catch { return {}; } })() : config.data || {};

    const hit = findRoute(method, url);
    if (hit) {
      const fn = ROUTES[hit];
      const data = fn({ q, body });
      return envelope(config, data);
    }

    // 兜底：未覆盖的接口返回空结构，页面能渲染空态而不是报错
    if (method === 'GET') {
      if (/count$/.test(url)) return envelope(config, { count: 0 });
      return envelope(config, { list: [], total: 0 });
    }
    return envelope(config, { ok: true });
  };
}

function findRoute(method, url) {
  const key = `${method} ${url}`;
  if (ROUTES[key]) return key;
  // 带 id 的资源：/sessions/101、/leads/9001、/campaigns/11 等
  const norm = url.replace(/\/\d+(?=\/|$)/, '/:id');
  const found = Object.keys(ROUTES).find((k) => {
    const [m, p] = k.split(' ');
    return m === method && p.replace(/\/\d+(?=\/|$)/, '/:id') === norm;
  });
  return found;
}

function envelope(config, data) {
  const body = { code: 0, message: 'ok', data, traceId: 'demo' };
  return {
    data: body, status: 200, statusText: 'OK',
    headers: { 'content-type': 'application/json' },
    config, request: {},
  };
}
