import { defineConfig } from 'vite';
import vue from '@vitejs/plugin-vue';
import { writeFileSync, copyFileSync, mkdirSync } from 'node:fs';
import { resolve } from 'node:path';

// 构建版本号：默认取构建时刻（YYYYMMDDHHmmss），可用 BUILD_ID 覆盖（如 git commit）
const buildId = process.env.BUILD_ID || new Date().toISOString().replace(/\D/g, '').slice(0, 14);
const buildTime = new Date().toISOString();

// 构建结束后产出 dist/version.json，供前端轮询探测新版本（热更新）
function emitVersionFile() {
  let outDir = 'dist';
  return {
    name: 'emit-version-file',
    apply: 'build',
    configResolved(cfg) { outDir = cfg.build.outDir; },
    closeBundle() {
      const abs = resolve(outDir);
      mkdirSync(abs, { recursive: true });
      writeFileSync(resolve(abs, 'version.json'), JSON.stringify({ version: buildId, buildTime }, null, 2));
    },
  };
}

// GitHub Pages 404 兜底：静态托管没有 SPA 回退，把 index.html 复制成 404.html
function emitPages404() {
  let outDir = 'dist';
  return {
    name: 'emit-pages-404',
    apply: 'build',
    configResolved(cfg) { outDir = cfg.build.outDir; },
    closeBundle() {
      if (process.env.STATIC_DEMO !== '1') return;
      const abs = resolve(outDir);
      copyFileSync(resolve(abs, 'index.html'), resolve(abs, '404.html'));
    },
  };
}

export default defineConfig({
  base: process.env.STATIC_DEMO === '1' ? '/tidekeep/' : '/',
  plugins: [vue(), emitVersionFile(), emitPages404()],
  define: {
    __APP_VERSION__: JSON.stringify(buildId),
    __BUILD_TIME__: JSON.stringify(buildTime),
    __STATIC_DEMO__: JSON.stringify(process.env.STATIC_DEMO === '1'),
  },
  server: {
    port: 8080,
    proxy: {
      '/api': {
        target: process.env.VITE_API_TARGET || 'http://localhost:10128',
        changeOrigin: true,
      },
    },
  },
  build: { outDir: 'dist', chunkSizeWarningLimit: 1500 },
});