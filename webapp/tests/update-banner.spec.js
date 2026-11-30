import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import UpdateBanner from '../src/components/UpdateBanner.vue';

const STUBS = { global: { stubs: { 'el-icon': true, 'el-button': true, Refresh: true } } };

function mockVersion(version) {
  vi.stubGlobal('fetch', vi.fn().mockResolvedValue({ ok: true, json: async () => ({ version }) }));
}

describe('版本更新浮层（UpdateBanner）', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    sessionStorage.clear();
    document.body.innerHTML = '';
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it('版本一致时不出现浮层', async () => {
    mockVersion('dev'); // 测试环境下 APP_VERSION = 'dev'
    const w = mount(UpdateBanner, STUBS);
    await vi.advanceTimersByTimeAsync(8000);
    expect(w.find('.update-bar').exists()).toBe(false);
    w.unmount();
  });

  it('非编辑状态下：提示后自动刷新（记录本次切换到的版本，防重复刷新）', async () => {
    mockVersion('20261010159999');
    const w = mount(UpdateBanner, STUBS);

    await vi.advanceTimersByTimeAsync(8000); // 首次探测
    expect(w.find('.update-bar').exists()).toBe(true);
    expect(w.text()).toContain('系统已发布新版本');
    expect(w.text()).toContain('秒后自动刷新');

    await vi.advanceTimersByTimeAsync(2000); // 倒计时结束触发刷新
    expect(sessionStorage.getItem('__dl_reload_ver__')).toBe('20261010159999');
    w.unmount();
  });

  it('编辑中（聚焦输入框）：只提示，不自动刷新', async () => {
    mockVersion('20261010159999');
    const input = document.createElement('input');
    document.body.appendChild(input);
    input.focus();

    const w = mount(UpdateBanner, STUBS);
    await vi.advanceTimersByTimeAsync(8000);
    expect(w.find('.update-bar').exists()).toBe(true);
    expect(w.text()).toContain('建议处理完当前操作后刷新');

    await vi.advanceTimersByTimeAsync(10000); // 长时间等待也不应触发刷新
    expect(sessionStorage.getItem('__dl_reload_ver__')).toBeNull();
    w.unmount();
  });

  it('点击「立即刷新」才在编辑状态下刷新', async () => {
    mockVersion('20261010159999');
    const input = document.createElement('input');
    document.body.appendChild(input);
    input.focus();

    const w = mount(UpdateBanner, STUBS);
    await vi.advanceTimersByTimeAsync(8000);

    const buttons = w.findAll('el-button-stub');
    buttons[0].trigger('click'); // 第一个按钮 = 立即刷新
    await vi.advanceTimersByTimeAsync(10);
    expect(sessionStorage.getItem('__dl_reload_ver__')).toBe('20261010159999');
    w.unmount();
  });

  it('点击「稍后」后浮层关闭且在静默期内不再弹出', async () => {
    mockVersion('20261010159999');
    const w = mount(UpdateBanner, STUBS);
    await vi.advanceTimersByTimeAsync(8000);
    expect(w.find('.update-bar').exists()).toBe(true);

    const buttons = w.findAll('el-button-stub');
    buttons[1].trigger('click'); // 第二个按钮 = 稍后
    await vi.advanceTimersByTimeAsync(10);
    expect(w.find('.update-bar').exists()).toBe(false);

    await vi.advanceTimersByTimeAsync(60000); // 静默期内轮询也不弹
    expect(w.find('.update-bar').exists()).toBe(false);
    w.unmount();
  });
});