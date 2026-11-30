import { describe, it, expect, beforeEach } from 'vitest';
import { isNewVersion, isChunkLoadError, alreadyReloadedFor, reloadApp, isEditingNow } from '../src/utils/version';

describe('版本热更新工具', () => {
  beforeEach(() => {
    sessionStorage.clear();
    document.body.innerHTML = '';
  });

  it('服务端版本与当前不一致 → 判定为新版本', () => {
    expect(isNewVersion('20261010120000', '20261010090000')).toBe(true);
  });

  it('服务端版本为空或一致 → 不提示更新', () => {
    expect(isNewVersion('', '20261010090000')).toBe(false);
    expect(isNewVersion('20261010090000', '20261010090000')).toBe(false);
  });

  it('识别部署换版导致的 chunk 加载失败', () => {
    expect(isChunkLoadError('Failed to fetch dynamically imported module: /assets/Ledger-abc.js')).toBe(true);
    expect(isChunkLoadError('Loading chunk 42 failed.')).toBe(true);
    expect(isChunkLoadError('Network Error')).toBe(false);
    expect(isChunkLoadError(undefined)).toBe(false);
  });

  it('同一目标版本已刷新过 → 不再重复提示（防刷新循环）', () => {
    expect(alreadyReloadedFor('20261010120000')).toBe(false);
    sessionStorage.setItem('__dl_reload_ver__', '20261010120000');
    expect(alreadyReloadedFor('20261010120000')).toBe(true);
    expect(alreadyReloadedFor('20261010130000')).toBe(false);
  });

  it('reloadApp 30 秒内二次调用被拦截（防止刷新循环）', () => {
    // 预置刚刷新过的标记，模拟「刷新后版本仍未生效」的场景：不得再次刷新
    sessionStorage.setItem('__dl_reload_at__', String(Date.now()));
    expect(reloadApp('20261010120000')).toBe(false);
    expect(alreadyReloadedFor('20261010120000')).toBe(false);
  });
});

describe('编辑中判定（决定静默刷新还是提示刷新）', () => {
  beforeEach(() => {
    document.body.innerHTML = '';
    document.body.focus();
  });

  it('无聚焦、无弹窗 → 允许自动刷新', () => {
    expect(isEditingNow()).toBe(false);
  });

  it('聚焦输入框 → 视为编辑中，不自动刷新', () => {
    const input = document.createElement('input');
    document.body.appendChild(input);
    input.focus();
    expect(isEditingNow()).toBe(true);
  });

  it('存在打开中的弹窗/抽屉 → 视为编辑中', () => {
    document.body.innerHTML = '<div class="el-overlay"><div class="el-dialog">表单</div></div>';
    expect(isEditingNow()).toBe(true);
  });

  it('已关闭（display:none）的弹窗不阻止刷新', () => {
    document.body.innerHTML = '<div class="el-overlay" style="display: none"></div>';
    expect(isEditingNow()).toBe(false);
  });
});