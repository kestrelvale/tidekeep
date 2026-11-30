import { describe, it, expect, beforeEach } from 'vitest';
import { setActivePinia, createPinia } from 'pinia';
import { useAuthStore } from '../src/stores/auth';
import { perm, writeProtect } from '../src/directives/perm';

function mockEl() {
  return { removed: false, remove() { this.removed = true; } };
}

describe('v-perm 按钮权限指令（13 §6.2）', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    const auth = useAuthStore();
    auth.perms = ['lead:export'];
  });

  it('有权限时不移除', () => {
    const el = mockEl();
    perm.mounted(el, { value: 'lead:export' });
    expect(el.removed).toBe(false);
  });

  it('无权限时移除按钮', () => {
    const el = mockEl();
    perm.mounted(el, { value: 'lead:delete' });
    expect(el.removed).toBe(true);
  });

  it('数组任一命中即可见', () => {
    const el = mockEl();
    perm.mounted(el, { value: ['lead:view', 'lead:export'] });
    expect(el.removed).toBe(false);
  });
});

describe('v-write-protect 只读保护（LEADER 红线）', () => {
  it('OPERATOR 可写保留，LEADER 写按钮移除', () => {
    setActivePinia(createPinia());
    const auth = useAuthStore();
    auth.user = { role_codes: ['OPERATOR'] };
    const op = mockEl();
    writeProtect.mounted(op, { value: undefined });
    expect(op.removed).toBe(false);

    auth.user = { role_codes: ['LEADER'] };
    const ld = mockEl();
    writeProtect.mounted(ld, { value: undefined });
    expect(ld.removed).toBe(true);
  });
});
