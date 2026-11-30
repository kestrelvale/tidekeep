<template>
  <div>
    <PageHeader title="选题雷达">
      <template #actions>
        <el-button type="primary" :loading="syncing" @click="doSync">同步候选</el-button>
      </template>
      <template #toolbar>
        <el-select v-model="status" placeholder="全部待定" clearable style="width: var(--ctl-sm)" @change="load">
          <el-option label="待定" value="NEW" />
          <el-option label="已采纳" value="ADOPTED" />
          <el-option label="已丢弃" value="DROPPED" />
        </el-select>
        <span v-if="newCount" class="hint">待定 {{ newCount }} 条</span>
      </template>
    </PageHeader>

    <!-- 它的状态原样显示：没在跑 / 没配模型 是两回事，不能都变成「暂无数据」 -->
    <el-alert
      v-if="!claw.available"
      type="info" :closable="false" show-icon
      title="选题雷达未启动"
      :description="claw.hint"
      style="margin-bottom: 12px"
    />
    <el-alert
      v-else-if="!claw.configured"
      type="warning" :closable="false" show-icon
      title="OpenBiliClaw 没有可用模型，暂时不会出推荐"
      :description="claw.blocking || claw.reason"
      style="margin-bottom: 12px"
    />

    <div class="page-card">
      <el-empty v-if="!list.length && !loading" description="还没有候选。配好模型后点「同步候选」。" />
      <div v-else class="grid" v-loading="loading">
        <article v-for="t in list" :key="t.id" class="card" :class="t.status.toLowerCase()">
          <img v-if="t.cover_url" :src="t.cover_url" class="cover" loading="lazy" @error="t.cover_url = ''" />
          <div class="body">
            <a class="title" :href="t.url || '#'" target="_blank" rel="noreferrer">{{ t.title }}</a>
            <p class="why">{{ t.reason || '（它没给推荐理由）' }}</p>
            <p class="meta">
              <el-tag size="small" effect="plain">{{ t.ext_source || '未知来源' }}</el-tag>
              <span v-if="t.topic_label">{{ t.topic_label }}</span>
              <span v-if="t.published_at">{{ t.published_at }}</span>
            </p>
            <p class="ops">
              <template v-if="t.status === 'NEW'">
                <el-button size="small" type="primary" @click="judge(t.id, 'ADOPTED')">采纳</el-button>
                <el-button size="small" @click="judge(t.id, 'DROPPED')">丢掉</el-button>
              </template>
              <template v-else>
                <el-tag :type="t.status === 'ADOPTED' ? 'success' : 'info'" size="small">
                  {{ t.status === 'ADOPTED' ? '已采纳' : '已丢弃' }}
                </el-tag>
                <el-button size="small" text @click="judge(t.id, 'NEW')">撤回</el-button>
              </template>
            </p>
          </div>
        </article>
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, onMounted } from 'vue';
import PageHeader from '../../components/PageHeader.vue';
import { listTopics, syncTopics, setTopicStatus } from '../../api';

const list = ref([]);
const claw = ref({ available: false, configured: false, hint: '' });
const newCount = ref(0);
const status = ref('');
const loading = ref(false);
const syncing = ref(false);

async function load() {
  loading.value = true;
  try {
    const d = await listTopics(status.value ? { status: status.value } : {});
    list.value = d.list || [];
    claw.value = d.claw || claw.value;
    newCount.value = d.new_count || 0;
  } catch {
    // 拦截器已经弹过 message
  } finally {
    loading.value = false;
  }
}

async function doSync() {
  syncing.value = true;
  try {
    const d = await syncTopics();
    await load();
  } catch {
    // 503 时它的原因会由拦截器原样弹出（缺模型 / 没在跑 / 502）
  } finally {
    syncing.value = false;
  }
}

async function judge(id, s) {
  try {
    await setTopicStatus(id, s);
    await load();
  } catch { /* 已弹 */ }
}

onMounted(load);
</script>

<style scoped>
.hint { color: var(--el-text-color-secondary); font-size: 13px; }
.grid { display: grid; gap: 14px; grid-template-columns: repeat(auto-fill, minmax(300px, 1fr)); }
.card { display: flex; flex-direction: column; border: 1px solid var(--el-border-color-lighter); border-radius: 10px; overflow: hidden; background: var(--el-bg-color); }
.card.dropped { opacity: .55; }
.cover { width: 100%; aspect-ratio: 16 / 9; object-fit: cover; display: block; }
.body { padding: 12px 14px 14px; display: flex; flex-direction: column; gap: 8px; flex: 1; }
.title { font-weight: 600; line-height: 1.4; color: var(--el-text-color-primary); text-decoration: none; }
.title:hover { color: var(--el-color-primary); }
.why { margin: 0; font-size: 13px; line-height: 1.5; color: var(--el-text-color-regular); }
.meta { margin: 0; display: flex; align-items: center; gap: 8px; font-size: 12px; color: var(--el-text-color-secondary); }
.ops { margin: auto 0 0; display: flex; align-items: center; gap: 8px; }
</style>