import { createApp } from 'vue';
import { createPinia } from 'pinia';
import ElementPlus from 'element-plus';
import zhCn from 'element-plus/es/locale/lang/zh-cn';
import 'element-plus/dist/index.css';
import * as Icons from '@element-plus/icons-vue';
import App from './App.vue';
import router from './router';
import { perm, writeProtect } from './directives/perm';
import { installChunkErrorHandler } from './utils/version';
import { initTheme } from './theme';
import { installMotion } from './utils/motion';
import http from './api/client';
import { installDemoMock } from './mock';
import './styles/theme.css';
import './styles/motion.css';

// GitHub Pages 静态演示：没有后端，用本地脱敏数据接管 axios（正常构建不生效）
if (typeof __STATIC_DEMO__ !== 'undefined' && __STATIC_DEMO__) {
  installDemoMock(http);
}

// 部署后旧页面加载新 chunk 会失败 → 自动刷新自愈
installChunkErrorHandler();
initTheme();
installMotion(router);

const app = createApp(App);
app.use(createPinia());
app.use(router);
app.use(ElementPlus, { locale: zhCn });
for (const [name, comp] of Object.entries(Icons)) app.component(name, comp);
app.directive('perm', perm);
app.directive('write-protect', writeProtect);
app.mount('#app');
