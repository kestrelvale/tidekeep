<template>
  <div class="wrap">
    <div class="card">
      <h2>设置初始密码</h2>
      <p class="tip">{{ isFirst ? '首次登录请设置密码（≥8 位含字母数字）' : '找回密码 · 验证后重置' }}</p>
      <template v-if="isFirst">
        <el-form label-width="80px">
          <el-form-item label="账号"><el-input v-model="account" /></el-form-item>
          <el-form-item label="新密码"><el-input v-model="pwd" type="password" show-password /></el-form-item>
          <el-form-item label="确认密码"><el-input v-model="pwd2" type="password" show-password /></el-form-item>
        </el-form>
        <el-button type="primary" style="width: 100%; min-height: 42px" :loading="loading" @click="submitFirst">设 置</el-button>
      </template>
      <template v-else>
        <el-form label-width="80px">
          <el-form-item label="手机号"><el-input v-model="mobile" maxlength="11" /></el-form-item>
          <el-form-item label="验证码">
            <div style="display: flex; gap: 8px; width: 100%">
              <el-input v-model="code" />
              <el-button @click="sendCode" :disabled="cd > 0">{{ cd > 0 ? `${cd}s` : '发验证码' }}</el-button>
            </div>
          </el-form-item>
          <el-form-item label="新密码"><el-input v-model="pwd" type="password" show-password /></el-form-item>
        </el-form>
        <el-button type="primary" style="width: 100%; min-height: 42px" :loading="loading" @click="submitForgot">重 置</el-button>
      </template>
      <div class="back">
        <a href="javascript:;" @click="toggle">{{ isFirst ? '改为找回密码' : '改为首次设密' }}</a>
        <span class="dot">·</span>
        <router-link to="/login">返回登录</router-link>
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref } from 'vue';
import { useRoute } from 'vue-router';
import { setPassword, smsCode, forgotPassword } from '../../api';
import { ElMessage } from 'element-plus';

const route = useRoute();
const isFirst = ref(true);
const account = ref(route.query.account || 'admin');
const mobile = ref('');
const code = ref('');
const pwd = ref('');
const pwd2 = ref('');
const loading = ref(false);
const cd = ref(0);

function toggle() { isFirst.value = !isFirst.value; }

async function submitFirst() {
  if (pwd.value !== pwd2.value) return ElMessage.warning('两次密码不一致');
  if (!account.value || !pwd.value) return ElMessage.warning('请填写账号与密码');
  loading.value = true;
  try {
    await setPassword({ account_name: account.value, new_password: pwd.value, confirm_password: pwd2.value });
    ElMessage.success('密码已设置，请登录');
    location.href = '/login';
  } finally { loading.value = false; }
}

async function sendCode() {
  if (!/^1\d{10}$/.test(mobile.value)) return ElMessage.warning('手机号格式非法');
  await smsCode(mobile.value);
  ElMessage.success('验证码已发送（本地开发环境见控制台提示）');
  cd.value = 60;
  const t = setInterval(() => { cd.value--; if (cd.value <= 0) clearInterval(t); }, 1000);
}

async function submitForgot() {
  if (!/^1\d{10}$/.test(mobile.value) || !code.value || !pwd.value) return ElMessage.warning('请填写完整');
  loading.value = true;
  try {
    await forgotPassword({ mobile: mobile.value, sms_code: code.value, new_password: pwd.value });
    ElMessage.success('密码已重置，请登录');
    location.href = '/login';
  } finally { loading.value = false; }
}
</script>

<style scoped>
.wrap { height: 100vh; display: flex; align-items: center; justify-content: center; background: #F2EEF6; }
.card { width: 420px; background: #fff; border-radius: 14px; padding: 32px; box-shadow: 0 8px 30px rgba(93,58,142,.12); }
.card h2 { margin: 0 0 4px; }
.tip { color: var(--ink-3); font-size: 13px; margin: 0 0 18px; }
.back { margin-top: 14px; text-align: center; font-size: 13px; color: var(--ink-3); }
.back a, .back a:visited { color: var(--brand); text-decoration: none; }
.dot { margin: 0 8px; }
</style>
