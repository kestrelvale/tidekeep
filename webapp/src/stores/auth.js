import { defineStore } from 'pinia';
import { login as apiLogin, logout as apiLogout, getMe } from '../api';

export const useAuthStore = defineStore('auth', {
  state: () => ({
    token: localStorage.getItem('dl_token') || '',
    refreshToken: localStorage.getItem('dl_refresh') || '',
    user: null,
    perms: [],
    menuTree: [],
  }),
  getters: {
    isLoggedIn: (s) => !!s.token,
    roleCodes: (s) => (s.user && s.user.role_codes) || [],
    hasPerm: (s) => (perm) => s.perms.includes(perm),
    isLeader: (s) => (s.user && s.user.role_codes.includes('LEADER')) || false,
    isSuper: (s) => (s.user && s.user.role_codes.includes('SUPER_ADMIN')) || false,
    isManager: (s) => (s.user && s.user.role_codes.some((r) => ['SUPER_ADMIN', 'OP_MANAGER', 'LEADER'].includes(r))) || false,
    canWrite: (s) => (s.user && s.user.role_codes.some((r) => ['SUPER_ADMIN', 'OP_MANAGER', 'OPERATOR'].includes(r))) || false,
  },
  actions: {
    setSession(data) {
      this.token = data.token;
      this.refreshToken = data.refresh_token;
      localStorage.setItem('dl_token', data.token);
      localStorage.setItem('dl_refresh', data.refresh_token);
      this.user = data.user;
    },
    async login(account_name, login_password, remember_me) {
      const data = await apiLogin({ account_name, login_password, remember_me });
      return data;
    },
    async fetchMe() {
      const data = await getMe();
      this.user = data.user;
      this.perms = data.permissions ? data.permissions.menu : [];
      this.menuTree = data.permissions ? data.permissions.menu_tree || [] : [];
      return data;
    },
    async logout() {
      try { await apiLogout(); } catch { /* ignore */ }
      this.token = '';
      this.user = null;
      this.perms = [];
      this.menuTree = [];
      localStorage.removeItem('dl_token');
      localStorage.removeItem('dl_refresh');
    },
  },
});
