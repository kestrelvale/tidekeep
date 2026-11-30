<template>
  <div class="login-wrap">
    <!-- 紫金流光装饰层（与系统内左侧侧栏动效同源） -->
    <div class="auras" aria-hidden="true">
      <span class="aura aura-1"></span>
      <span class="aura aura-2"></span>
      <span class="aura aura-3"></span>
    </div>
    <div class="grid-veil" aria-hidden="true"></div>
    <div class="sweep-lines" aria-hidden="true">
      <span class="sweep sweep-1"></span>
      <span class="sweep sweep-2"></span>
    </div>

    <div class="card">
      <div class="head">
        <img src="../../assets/brand-logo.png" alt="logo" class="logo" />
        <h2>深业直播营销运营平台</h2>
        <p>DeepLive 运营一体化 · 线索 / 直播 / 数据分析</p>
      </div>
      <el-form :model="form" @submit.prevent="onLogin" size="large">
        <el-form-item>
          <el-input v-model="form.account_name" placeholder="用户名或手机号" prefix-icon="User" />
        </el-form-item>
        <el-form-item>
          <el-input v-model="form.login_password" type="password" show-password placeholder="密码" prefix-icon="Lock" @keyup.enter="onLogin" />
        </el-form-item>
        <el-form-item>
          <el-checkbox v-model="form.remember_me">记住我（7 天）</el-checkbox>
        </el-form-item>
        <el-button type="primary" class="submit" size="large" :loading="loading" @click="onLogin">登 录</el-button>
      </el-form>
      <div class="links">
        <router-link to="/register">受邀开通</router-link>
        <span class="dot">·</span>
        <router-link to="/set-password">首次设密</router-link>
      </div>
      <div v-if="staticDemo" class="demo-tip">
        <b>演示账号：admin / demo2026</b>
        <span>脱敏演示数据 · 仅用于界面展示</span>
      </div>
    </div>

    <div class="foot">© 2026 深业 · DeepLive 直播营销运营平台</div>
  </div>
</template>

<script setup>
import { reactive, ref } from 'vue';
import { useRouter, useRoute } from 'vue-router';
import { useAuthStore } from '../../stores/auth';
import { ElMessage } from 'element-plus';

const auth = useAuthStore();
const router = useRouter();
const route = useRoute();
const loading = ref(false);
// 静态演示构建：显示一键演示账号提示（登录由本地 mock 直接放行）
const staticDemo = typeof __STATIC_DEMO__ !== 'undefined' && __STATIC_DEMO__;
const form = reactive({ account_name: '', login_password: '', remember_me: true });

async function onLogin() {
  if (!form.account_name || !form.login_password) return ElMessage.warning('请输入账号与密码');
  loading.value = true;
  try {
    const data = await auth.login(form.account_name, form.login_password, form.remember_me);
    if (data.first_login) {
      router.push({ path: '/set-password', query: { account: form.account_name } });
    } else {
      auth.setSession(data);
      await auth.fetchMe();
      router.push(route.query.redirect || '/workbench/overview');
    }
  } finally {
    loading.value = false;
  }
}
</script>

<style scoped>
/* 深紫丝绸底 + 漂移（复用 theme.css 的 silkDrift）*/
.login-wrap {
  position: relative;
  min-height: 100vh;
  display: flex;
  align-items: center;
  justify-content: center;
  overflow: hidden;
  background-image: linear-gradient(-45deg, #1B0829 0%, #35185A 38%, #2A0B3E 68%, #1B0829 100%);
  background-size: 240% 240%;
  animation: silkDrift 16s ease-in-out infinite;
}

/* 呼吸光晕：紫 / 金 */
.auras { position: absolute; inset: 0; pointer-events: none; }
.aura { position: absolute; border-radius: 50%; filter: blur(70px); animation: auraBreathe 9s ease-in-out infinite; }
.aura-1 { width: 560px; height: 560px; top: -140px; left: -110px; background: radial-gradient(circle, rgba(140,86,214,.55), transparent 68%); }
.aura-2 { width: 660px; height: 660px; bottom: -200px; right: -150px; background: radial-gradient(circle, rgba(201,162,75,.30), transparent 68%); animation-duration: 11s; animation-delay: -3s; }
.aura-3 { width: 440px; height: 440px; top: 44%; left: 56%; background: radial-gradient(circle, rgba(107,82,181,.42), transparent 70%); animation-duration: 13s; animation-delay: -5s; }

/* 网格薄纱：中心聚焦，向外淡出 */
.grid-veil {
  position: absolute; inset: 0; pointer-events: none; opacity: .14;
  background-image: linear-gradient(rgba(255,255,255,.16) 1px, transparent 1px), linear-gradient(90deg, rgba(255,255,255,.16) 1px, transparent 1px);
  background-size: 48px 48px;
  -webkit-mask-image: radial-gradient(circle at 50% 46%, #000 0%, transparent 70%);
  mask-image: radial-gradient(circle at 50% 46%, #000 0%, transparent 70%);
}

/* 金色扫线：与页头金色扫线同源（goldSweepLine） */
.sweep-lines { position: absolute; inset: 0; pointer-events: none; }
.sweep {
  position: absolute; left: 0; height: 2px; width: 40%;
  background: linear-gradient(90deg, transparent, rgba(228,184,79,.9), rgba(246,226,122,.95), transparent);
  animation: goldSweepLine 7s ease-in-out infinite;
}
.sweep-1 { bottom: 20%; }
.sweep-2 { top: 24%; width: 30%; animation-duration: 9s; animation-delay: -3.5s; opacity: .7; }

/* 登录卡：白卡 + 顶部金线 + 入场动效 */
.card {
  position: relative; z-index: 2;
  width: 384px; background: rgba(255,255,255,.97);
  border-radius: 16px; padding: 36px 32px 30px;
  box-shadow: 0 24px 60px rgba(16,6,34,.5), 0 0 0 1px rgba(201,162,75,.16) inset;
  animation: cardIn .6s cubic-bezier(.2,.7,.3,1) both;
}
.card::before {
  content: ""; position: absolute; left: 28px; right: 28px; top: 0; height: 3px; border-radius: 0 0 4px 4px;
  background: linear-gradient(90deg, transparent, #E4B84F, #F6E27A, transparent);
}
@keyframes cardIn { from { opacity: 0; transform: translateY(18px) scale(.98); } to { opacity: 1; transform: none; } }

.head { text-align: center; margin-bottom: 24px; }
.logo { width: 84px; height: 84px; object-fit: contain; margin: 0 auto 10px; filter: drop-shadow(0 4px 12px rgba(93,58,142,.28)); }
.head h2 { font-size: 19px; margin: 0 0 4px; color: #2F2A3D; }
.head p { font-size: 12px; color: var(--ink-3); margin: 0; }
.submit { width: 100%; min-height: 44px; font-size: 15px; }
.links { margin-top: 16px; text-align: center; font-size: 13px; color: var(--ink-3); }
.links a { color: var(--brand); text-decoration: none; }
.links a:hover { color: var(--brand-light); }
.dot { margin: 0 8px; }

/* 静态演示提示：明确这是脱敏数据的演示环境 */
.demo-tip {
  margin-top: 18px; padding: 10px 12px; border-radius: 10px;
  background: rgba(184,137,58,.08); border: 1px dashed rgba(184,137,58,.45);
  text-align: center; line-height: 1.7;
}
.demo-tip b { display: block; font-size: 13px; color: var(--brand); }
.demo-tip span { font-size: 12px; color: var(--ink-3); }

/* 页脚版权：金色微亮 */
.foot {
  position: absolute; bottom: 20px; left: 0; right: 0; text-align: center;
  font-size: 12px; color: rgba(243,233,168,.55); letter-spacing: .5px; z-index: 2;
  animation: goldShimmer 6.5s ease-in-out infinite;
}
</style>