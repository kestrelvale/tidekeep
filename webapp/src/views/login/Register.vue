<template>
  <div class="wrap">
    <div class="card">
      <h2>受邀开通</h2>
      <p class="tip">需凭邀请码申请，管理员审批后即可登录</p>
      <el-form :model="f" label-width="70px">
        <el-form-item label="邀请码"><el-input v-model="f.invite_code" placeholder="邀请码" /></el-form-item>
        <el-form-item label="姓名"><el-input v-model="f.apply_name" /></el-form-item>
        <el-form-item label="手机号"><el-input v-model="f.apply_mobile" maxlength="11" /></el-form-item>
        <el-form-item label="邮箱"><el-input v-model="f.apply_email" /></el-form-item>
        <el-form-item label="申请角色">
          <el-select v-model="f.apply_role" style="width: 100%">
            <el-option label="置业顾问" value="CONSULTANT" />
            <el-option label="客服支持" value="SUPPORT" />
            <el-option label="运营专员" value="OPERATOR" />
          </el-select>
        </el-form-item>
        <el-button type="primary" style="width: 100%; min-height: 42px" :loading="loading" @click="submit">提交申请</el-button>
      </el-form>
      <div class="back"><router-link to="/login">返回登录</router-link></div>
    </div>
  </div>
</template>

<script setup>
import { reactive, ref } from 'vue';
import { inviteApply } from '../../api';
import { ElMessage } from 'element-plus';

const loading = ref(false);
const f = reactive({ invite_code: '', apply_name: '', apply_mobile: '', apply_email: '', apply_role: 'CONSULTANT' });

async function submit() {
  if (!f.invite_code || !f.apply_name || !f.apply_mobile) return ElMessage.warning('邀请码/姓名/手机号必填');
  loading.value = true;
  try {
    const d = await inviteApply({ ...f });
    ElMessage.success(`申请已提交（编号 ${d.apply_id}），请等待管理员审批`);
  } finally { loading.value = false; }
}
</script>

<style scoped>
.wrap { height: 100vh; display: flex; align-items: center; justify-content: center; background: #F2EEF6; }
.card { width: 420px; background: #fff; border-radius: 14px; padding: 32px; box-shadow: 0 8px 30px rgba(93,58,142,.12); }
.card h2 { margin: 0 0 4px; }
.tip { color: var(--ink-3); font-size: 13px; margin: 0 0 18px; }
.back { margin-top: 14px; text-align: center; font-size: 13px; }
.back a { color: var(--brand); text-decoration: none; }
</style>
