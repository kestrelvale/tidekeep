import { createRouter, createWebHistory, createWebHashHistory } from 'vue-router';
import { useAuthStore } from '../stores/auth';
import { isChunkLoadError, reloadApp } from '../utils/version';
import MainLayout from '../layout/MainLayout.vue';

const routes = [
  { path: '/login', name: 'login', component: () => import('../views/login/Login.vue'), meta: { public: true } },
  { path: '/register', name: 'register', component: () => import('../views/login/Register.vue'), meta: { public: true } },
  { path: '/set-password', name: 'set-password', component: () => import('../views/login/SetPassword.vue'), meta: { public: true } },
  {
    path: '/',
    component: MainLayout,
    redirect: '/workbench/overview',
    children: [
      { path: 'workbench/overview', component: () => import('../views/workbench/Overview.vue'), meta: { title: '今日作战' } },
      { path: 'live/campaigns', component: () => import('../views/live/Campaigns.vue'), meta: { title: '直播活动' } },
      { path: 'live/sessions', component: () => import('../views/live/Sessions.vue'), meta: { title: '场次台账' } },
      { path: 'live/sessions/:id', component: () => import('../views/live/SessionDetail.vue'), meta: { title: '场次详情' } },
      { path: 'live/schedule', component: () => import('../views/live/Schedule.vue'), meta: { title: '排班日历' } },
      { path: 'live/anchors', component: () => import('../views/live/Anchors.vue'), meta: { title: '主播矩阵' } },
      { path: 'live/comments', component: () => import('../views/live/CommentAnalysis.vue'), meta: { title: '评论洞察' } },
      { path: 'live/spend', component: () => import('../views/live/Spend.vue'), meta: { title: '投流花费' } },
      { path: 'leads/ledger', component: () => import('../views/leads/Ledger.vue'), meta: { title: '线索台账' } },
      { path: 'leads/assign-queue', component: () => import('../views/leads/AssignQueue.vue'), meta: { title: '待分配池' } },
      { path: 'leads/my-followups', component: () => import('../views/leads/MyFollowups.vue'), meta: { title: '我的跟进' } },
      { path: 'leads/customer/:id', component: () => import('../views/leads/Customer.vue'), meta: { title: '客户档案' } },
      { path: 'leads/board', component: () => import('../views/leads/Board.vue'), meta: { title: '线索看板' } },
      { path: 'analytics/overview', component: () => import('../views/analytics/Overview.vue'), meta: { title: '经营总览' } },
      { path: 'analytics/live', component: () => import('../views/analytics/Live.vue'), meta: { title: '直播多维' } },
      { path: 'analytics/leads', component: () => import('../views/analytics/Leads.vue'), meta: { title: '获客分析' } },
      { path: 'analytics/roi', component: () => import('../views/analytics/Roi.vue'), meta: { title: '投入产出' } },
      { path: 'reports/list', component: () => import('../views/reports/List.vue'), meta: { title: '报告库' } },
      { path: 'reports/templates', component: () => import('../views/reports/Templates.vue'), meta: { title: '模板' } },
      { path: 'reports/version-compare', component: () => import('../views/reports/VersionCompare.vue'), meta: { title: '版本对比' } },
      { path: 'reports/distribution', component: () => import('../views/reports/Distribution.vue'), meta: { title: '分发记录' } },
      { path: 'content/topics', component: () => import('../views/content/TopicRadar.vue'), meta: { title: '选题雷达' } },
      { path: 'governance/connectors', component: () => import('../views/governance/Connectors.vue'), meta: { title: '数据源' } },
      { path: 'governance/collect-tasks', component: () => import('../views/governance/CollectTasks.vue'), meta: { title: '采集任务' } },
      { path: 'governance/collect-health', component: () => import('../views/governance/CollectHealth.vue'), meta: { title: '采集健康' } },
      { path: 'governance/users', component: () => import('../views/governance/Users.vue'), meta: { title: '成员与角色' } },
      { path: 'governance/notifications', component: () => import('../views/governance/Notifications.vue'), meta: { title: '通知' } },
      { path: 'governance/audit', component: () => import('../views/governance/Audit.vue'), meta: { title: '审计' } },
      { path: 'governance/knowledge', component: () => import('../views/governance/Knowledge.vue'), meta: { title: '知识库' } },
      { path: 'governance/config', component: () => import('../views/governance/Config.vue'), meta: { title: '系统配置' } },
      { path: 'governance/legacy', component: () => import('../views/governance/Legacy.vue'), meta: { title: '旧数据' } },
      { path: 'governance/staging', component: () => import('../views/governance/Staging.vue'), meta: { title: '数据清洗' } },
    ],
  },
  { path: '/:pathMatch(.*)*', redirect: '/workbench/overview' },
];

const router = createRouter({ history: typeof __STATIC_DEMO__ !== 'undefined' && __STATIC_DEMO__ ? createWebHashHistory() : createWebHistory(), routes });

router.beforeEach(async (to) => {
  const auth = useAuthStore();
  if (to.meta.public) return true;
  if (!auth.isLoggedIn) return { path: '/login', query: { redirect: to.fullPath } };
  if (!auth.user) {
    try { await auth.fetchMe(); } catch { return { path: '/login' }; }
  }
  return true;
});

// 懒加载路由在部署换版后可能加载失败（旧页面拿不到新 chunk）→ 自动刷新自愈
router.onError((err) => {
  if (isChunkLoadError(err && err.message)) reloadApp();
});

export default router;
