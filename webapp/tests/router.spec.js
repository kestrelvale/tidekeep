import { describe, it, expect, beforeEach } from 'vitest';
import { createRouter, createMemoryHistory } from 'vue-router';
import { setActivePinia, createPinia } from 'pinia';
import { useAuthStore } from '../src/stores/auth';

function makeRouter() {
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/login', component: { template: '<div>login</div>' }, meta: { public: true } },
      { path: '/workbench/overview', component: { template: '<div>overview</div>' } },
    ],
  });
  router.beforeEach(async (to) => {
    const auth = useAuthStore();
    if (to.meta.public) return true;
    if (!auth.isLoggedIn) return { path: '/login', query: { redirect: to.fullPath } };
    return true;
  });
  return router;
}

describe('路由守卫（13 §6.1）', () => {
  beforeEach(() => setActivePinia(createPinia()));

  it('未登录访问受保护路由 → 跳登录', async () => {
    const router = makeRouter();
    await router.push('/workbench/overview');
    expect(router.currentRoute.value.path).toBe('/login');
  });

  it('已登录可访问受保护路由', async () => {
    setActivePinia(createPinia());
    const auth = useAuthStore();
    auth.token = 't';
    const router = makeRouter();
    await router.push('/workbench/overview');
    expect(router.currentRoute.value.path).toBe('/workbench/overview');
  });
});
