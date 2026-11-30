import { useAuthStore } from '../stores/auth';

/**
 * v-perm 按钮权限指令（子文档13 §6.2）
 * 用法：<el-button v-perm="'lead:export'">导出</el-button>
 * 无权限时移除 DOM
 */
export const perm = {
  mounted(el, binding) {
    const auth = useAuthStore();
    const need = binding.value;
    if (!need) return;
    const has = Array.isArray(need) ? need.some((p) => auth.hasPerm(p)) : auth.hasPerm(need);
    if (!has) el.remove();
  },
};

/**
 * v-write-protect 只读保护（LEADER 红线：写按钮隐藏）
 */
export const writeProtect = {
  mounted(el, binding) {
    const auth = useAuthStore();
    const allowed = binding.value !== false; // 默认按角色判断
    const canWrite = auth.canWrite;
    const pass = allowed ? canWrite : canWrite && !auth.isLeader;
    if (!pass) el.remove();
  },
};
