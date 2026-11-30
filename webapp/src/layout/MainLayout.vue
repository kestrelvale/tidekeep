<template>
  <el-container class="layout">
    <el-aside width="210px" class="aside side-silk">
      <div class="brand">
        <BrandMark :size="34" />
        <div class="brand-text">
          <b>拾潮</b>
          <span>TIDEKEEP · MEDIA STUDIO</span>
        </div>
      </div>
      <el-menu :default-active="activeMenu" router class="menu" background-color="transparent" text-color="var(--sidebar-fg)" active-text-color="var(--sidebar-fg-active)">
        <template v-for="g in menus" :key="g.path">
          <el-menu-item v-if="!g.children || !g.children.length" :index="g.path">
            <el-icon><component :is="g.icon || 'DataBoard'" /></el-icon>
            <span>{{ g.title }}</span>
          </el-menu-item>
          <el-sub-menu v-else :index="g.path">
            <template #title>
              <el-icon><component :is="g.icon || 'Menu'" /></el-icon>
              <span>{{ g.title }}</span>
            </template>
            <el-menu-item v-for="c in g.children" :key="c.path" :index="c.path">{{ c.title }}</el-menu-item>
          </el-sub-menu>
        </template>
      </el-menu>
    </el-aside>
    <el-container>
      <el-header class="header header-sweep">
        <div class="crumb"><span>{{ pageTitle }}</span></div>
        <div class="right">
          <span v-if="auth.isLeader" class="watermark-badge">水印防护</span>
          <DemoSwitch />
          <ThemeSwitch />
          <el-popover placement="bottom-end" :width="360" trigger="click" @show="loadNotices">
            <template #reference>
              <el-badge :value="unread" :hidden="unread === 0" :max="99" class="bell">
                <el-icon :size="18" style="cursor: pointer; color: var(--ink-2)"><Bell /></el-icon>
              </el-badge>
            </template>
            <div class="notice-panel">
              <div class="notice-head">
                <b>消息通知</b>
                <el-button size="small" type="primary" link @click="readAll">全部已读</el-button>
              </div>
              <el-scrollbar max-height="320px">
                <div v-for="n in notices" :key="n.id" class="notice-item" :class="{ read: n.is_read }" @click="readOne(n)">
                  <div class="notice-title">
                    <el-tag :type="tagType(n.notify_status)" size="small">{{ n.event_type }}</el-tag>
                    <span>{{ n.subject }}</span>
                  </div>
                  <div class="notice-meta">{{ n.content_summary || '' }} · {{ fmtDateTime(n.sent_at || n.created_at).slice(5) }}</div>
                </div>
                <el-empty v-if="!notices.length" description="暂无通知" :image-size="60" />
              </el-scrollbar>
            </div>
          </el-popover>
          <el-dropdown @command="onCmd">
            <span class="user-chip">
              <el-avatar :size="30" class="avatar">{{ avatarText }}</el-avatar>
              {{ auth.user?.display_name || auth.user?.account_name }}
              <el-icon><ArrowDown /></el-icon>
            </span>
            <template #dropdown>
              <el-dropdown-menu>
                <el-dropdown-item command="version" disabled>当前版本 {{ appVersion }}</el-dropdown-item>
                <el-dropdown-item command="check-update" divided>检查更新</el-dropdown-item>
                <el-dropdown-item command="logout" divided>退出登录</el-dropdown-item>
              </el-dropdown-menu>
            </template>
          </el-dropdown>
        </div>
      </el-header>
      <el-main class="main">
        <router-view v-slot="{ Component }">
          <transition name="page" mode="out-in">
            <component :is="Component" />
          </transition>
        </router-view>
      </el-main>
    </el-container>
  </el-container>
  <div v-if="demoOn" class="demo-watermark">演示模式 · 数据已脱敏</div>
</template>

<script setup>
import { ref, onMounted, onUnmounted, computed } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { useAuthStore } from '../stores/auth';
import { fmtDateTime } from '../utils/datetime';
import { notifyUnread, notifyLogs, notifyRead, notifyReadAll } from '../api';
import { ElMessage, ElMessageBox } from 'element-plus';
import { APP_VERSION, fetchServerVersion, isNewVersion, reloadApp } from '../utils/version';
import BrandMark from '../components/BrandMark.vue';
import ThemeSwitch from '../components/ThemeSwitch.vue';
import DemoSwitch from '../components/DemoSwitch.vue';

import { isDemo } from '../utils/demo';

const auth = useAuthStore();
const demoOn = isDemo();
const route = useRoute();
const router = useRouter();

const unread = ref(0);
const notices = ref([]);
let notifyTimer = null;

function tagType(s) {
  return { SENT: 'success', PENDING: 'warning', FAILED: 'danger', RETRY: 'warning', DUP: 'info' }[s] || 'info';
}
async function refreshUnread() {
  try { const d = await notifyUnread(); unread.value = d.unread || 0; } catch { /* ignore */ }
}
async function loadNotices() {
  try {
    const d = await notifyLogs({ size: 30 });
    notices.value = d.list;
  } catch { /* ignore */ }
}
async function readOne(n) {
  if (!n.is_read) { await notifyRead(n.id); n.is_read = true; refreshUnread(); }
}
async function readAll() {
  await notifyReadAll();
  notices.value = notices.value.map((n) => ({ ...n, is_read: true }));
  refreshUnread();
}

const pageTitle = computed(() => {
  const own = route.meta.title || '';
  const group = (auth.menuTree || []).find((g) =>
    (g.children || []).some((c) => c.path === route.path)
  );
  // 顶栏只放模块名，页面名交给页内大标题，避免两处重复
  return (group && group.title) || own;
});
const avatarText = computed(() => (auth.user?.display_name || '管').slice(0, 1));
const appVersion = APP_VERSION;

// 图标映射（后端 sys_menu.icon 未设时按路径前缀兜底）
const ICON_BY_PATH = {
  '/workbench': 'DataBoard', '/live': 'VideoCamera', '/leads': 'User',
  '/analytics': 'TrendCharts', '/reports': 'Document', '/governance': 'Setting',
};

const menus = computed(() => {
  const tree = auth.menuTree && auth.menuTree.length ? auth.menuTree : null;
  if (tree) {
    return tree
      .filter((d) => d.children && d.children.length)
      .map((d) => ({
        path: d.path, title: d.title, icon: d.icon || ICON_BY_PATH[d.path] || 'Menu',
        children: d.children.map((c) => ({ path: c.path, title: c.title })),
      }));
  }
  // 兼容回退：静态菜单（按角色过滤）
  const all = [
    {
      path: '/workbench', title: '工作台', icon: 'DataBoard', children: [
        { path: '/workbench/overview', title: '今日总览' },
      ],
    },
    {
      path: '/live', title: '直播管理', icon: 'VideoCamera', children: [
        { path: '/live/campaigns', title: '直播活动' },
        { path: '/live/sessions', title: '场次台账' },
        { path: '/live/schedule', title: '排班表' },
        { path: '/live/anchors', title: '主播管理' },
        { path: '/live/comments', title: '评论分析' },
        { path: '/live/spend', title: '投流花费' },
      ],
    },
    {
      path: '/leads', title: '线索中心', icon: 'User', children: [
        { path: '/leads/ledger', title: '线索台账' },
        { path: '/leads/assign-queue', title: '待分配队列' },
        { path: '/leads/my-followups', title: '我的跟进' },
        { path: '/leads/board', title: '线索看板' },
      ],
    },
    {
      path: '/analytics', title: '数据分析', icon: 'TrendCharts', children: [
        { path: '/analytics/overview', title: '运营总览' },
        { path: '/analytics/live', title: '直播多维' },
        { path: '/analytics/leads', title: '获客分析' },
        { path: '/analytics/roi', title: '投入产出' },
      ],
    },
    {
      path: '/reports', title: '报告中心', icon: 'Document', children: [
        { path: '/reports/list', title: '报告列表' },
        { path: '/reports/templates', title: '模板管理' },
        { path: '/reports/version-compare', title: '版本对比' },
        { path: '/reports/distribution', title: '分发记录' },
      ],
    },
    {
      path: '/governance', title: '系统与治理', icon: 'Setting', children: [
        { path: '/governance/connectors', title: '数据源接入' },
        { path: '/governance/collect-tasks', title: '采集任务' },
        { path: '/governance/collect-health', title: '采集运行状态' },
        { path: '/governance/users', title: '用户与角色' },
        { path: '/governance/notifications', title: '消息通知' },
        { path: '/governance/audit', title: '审计日志' },
        { path: '/governance/knowledge', title: '知识库' },
        { path: '/governance/config', title: '系统配置' },
        { path: '/governance/legacy', title: '旧数据对比' },
        { path: '/governance/staging', title: '数据梳理' },
      ],
    },
  ];
  const roles = auth.roleCodes;
  // 菜单可见性（04f）：CONSULTANT/SUPPORT 隐藏分析+治理；LEADER 隐藏治理
  const hideAnalytics = roles.some((r) => ['CONSULTANT', 'SUPPORT'].includes(r));
  const hideGovernance = !roles.some((r) => ['SUPER_ADMIN', 'OP_MANAGER'].includes(r));
  return all.filter((g) => {
    if (g.path === '/analytics' && hideAnalytics) return false;
    if (g.path === '/governance' && hideGovernance) return false;
    return true;
  });
});

const activeMenu = computed(() => '/' + (route.path.split('/').slice(1, 3).join('/')));

async function onCmd(cmd) {
  if (cmd === 'logout') {
    await ElMessageBox.confirm('确认退出登录？', '提示', { type: 'warning' });
    await auth.logout();
    router.push('/login');
    return;
  }
  if (cmd === 'check-update') {
    try {
      const v = await fetchServerVersion();
      if (isNewVersion(v)) {
        ElMessageBox.confirm('检测到新版本，是否立即刷新页面？', '发现更新', { type: 'info' })
          .then(() => reloadApp(v, true))
          .catch(() => {});
      } else {
        ElMessage.success(`当前已是最新版本（${appVersion}）`);
      }
    } catch {
      ElMessage.warning('版本检测失败，请稍后重试');
    }
  }
}

onMounted(() => {
  refreshUnread();
  notifyTimer = setInterval(refreshUnread, 60000); // 未读数 60s 轮询（13 §4.1）
});
onUnmounted(() => clearInterval(notifyTimer));
</script>

<style scoped>
.layout { height: 100vh; background: var(--bg); }

/* ---- 侧栏：深海渐变，右上角一层极淡的潮纹 ---- */
.aside {
  background: linear-gradient(165deg, var(--sidebar-from), var(--sidebar-to));
  border-right: 1px solid var(--sidebar-line);
  display: flex;
  flex-direction: column;
  position: relative;
  overflow: hidden;
  transition: background 0.35s ease;
}
.aside::after {
  content: '';
  position: absolute;
  inset: auto -40% -30% auto;
  width: 320px;
  height: 320px;
  border-radius: 50%;
  background: radial-gradient(circle, var(--brand-soft), transparent 62%);
  pointer-events: none;
}

.brand { display: flex; align-items: center; gap: 11px; padding: 20px 16px 16px; position: relative; z-index: 1; }
.brand-text { display: flex; flex-direction: column; line-height: 1.25; }
.brand-text b { font-size: 15px; color: var(--sidebar-fg-active); letter-spacing: 1px; font-weight: 650; }
.brand-text span { font-size: 10px; color: var(--sidebar-fg); letter-spacing: 1.6px; opacity: .8; }

/* ---- 菜单 ---- */
.menu { border-right: none; flex: 1; overflow-y: auto; padding: 4px 8px 16px; background: transparent; }
.menu :deep(.el-menu-item),
.menu :deep(.el-sub-menu__title) {
  height: 40px;
  line-height: 40px;
  border-radius: 8px;
  margin: 2px 0;
  color: var(--sidebar-fg);
  font-size: 13px;
}
.menu :deep(.el-menu-item:hover),
.menu :deep(.el-sub-menu__title:hover) {
  background: var(--sidebar-hover);
  color: var(--sidebar-fg-active);
}
.menu :deep(.el-menu-item.is-active) {
  background: var(--sidebar-active);
  color: var(--sidebar-fg-active);
  font-weight: 600;
}
.menu :deep(.el-sub-menu .el-menu-item) {
  padding-left: 44px !important;
  height: 36px;
  line-height: 36px;
  font-size: 13px;
}
.menu :deep(.el-menu--inline) { background: transparent; }
.menu :deep(.el-icon) { font-size: 16px; }

/* ---- 顶栏 ---- */
.header {
  background: color-mix(in srgb, var(--panel) 88%, transparent);
  backdrop-filter: saturate(1.4) blur(10px);
  border-bottom: 1px solid var(--line);
  display: flex; align-items: center; justify-content: space-between;
  padding: 0 20px; height: 56px;
  position: sticky; top: 0; z-index: 10;
  transition: background 0.35s ease, border-color 0.35s ease;
}
.crumb { font-size: 15px; font-weight: 600; color: var(--ink); letter-spacing: .3px; }
.crumb span { color: var(--ink-3); font-weight: 500; }
.right { display: flex; align-items: center; gap: 12px; }
.user-chip { display: flex; align-items: center; gap: 8px; cursor: pointer; color: var(--ink-2); }
.avatar { background: var(--brand); color: #fff; }
.bell { margin-right: 8px; display: inline-flex; align-items: center; }
.notice-panel .notice-head { display: flex; justify-content: space-between; align-items: center; padding: 4px 8px 10px; border-bottom: 1px solid var(--line); }

.notice-item { padding: 10px 8px; border-bottom: 1px solid var(--line); cursor: pointer; }
.notice-item.read { opacity: .55; }
.notice-title { display: flex; align-items: center; gap: 6px; font-size: 13px; }
.notice-meta { color: var(--ink-3); font-size: 12px; margin-top: 4px; padding-left: 2px; }
.demo-watermark { position: fixed; right: 18px; bottom: 16px; z-index: 3000; padding: 6px 12px; border-radius: 999px; background: color-mix(in srgb, var(--ink) 82%, transparent); color: #fff; font-size: 12px; letter-spacing: .06em; pointer-events: none; opacity: .82; }
.main { background: var(--bg); padding: 18px 20px; overflow-y: auto; }
</style>
