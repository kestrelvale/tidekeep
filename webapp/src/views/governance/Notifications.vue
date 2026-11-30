<template>
  <div>
    <PageHeader :title="'消息通知'">
      <template #actions><el-button v-if="isSuper" type="primary" @click="sendTest">发送测试</el-button></template>
      <template #toolbar>
        <el-select v-model="q.channel_type" placeholder="渠道" clearable style="width: var(--ctl-sm)" @change="load">
          <el-option v-for="c in ['WECOM','FEISHU','MAIL']" :key="c" :label="channelLabel(c)" :value="c" />
        </el-select>
        <el-select v-model="q.notify_status" placeholder="状态" clearable style="width: var(--ctl-sm)" @change="load">
          <el-option v-for="s in ['PENDING','SENT','FAILED','RETRY','DUP']" :key="s" :label="distribStatus(s)" :value="s" />
        </el-select>
        <el-button type="primary" @click="load">查询</el-button>
      </template>
    </PageHeader>
    <div class="page-card">
    <el-table :data="list" size="default">
      <el-table-column type="index" label="序号" width="70" />
      <el-table-column prop="channel_type" label="渠道" width="100">
        <template #default="{ row }">{{ channelLabel(row.channel_type) }}</template>
      </el-table-column>
      <el-table-column prop="event_type" label="事件" width="120" />
      <el-table-column prop="receiver" label="接收人" min-width="110" />
      <el-table-column prop="subject" label="主题" min-width="160" />
      <el-table-column prop="content_summary" label="摘要" min-width="140" show-overflow-tooltip />
      <el-table-column prop="notify_status" label="状态" width="100">
        <template #default="{ row }"><el-tag :type="stType(row.notify_status)" size="small">{{ distribStatus(row.notify_status) }}</el-tag></template>
      </el-table-column>
      <el-table-column prop="retry_count" label="重试" width="70" />
      <el-table-column prop="sent_at" label="发送时间" width="160"><template #default="{ row }">{{ fmtDateTime(row.sent_at) }}</template></el-table-column>
      <el-table-column label="操作" width="130" fixed="right">
        <template #default="{ row }">
          <div class="tbl-ops">
            <el-button class="op-view" size="small" @click="openDetail(row)">详情</el-button>
            <el-popconfirm title="确认删除？" @confirm="del(row)">
              <template #reference><el-button class="op-danger" size="small">删除</el-button></template>
            </el-popconfirm>
          </div>
        </template>
      </el-table-column>
    </el-table>
    <el-empty v-if="!list.length" description="暂无通知记录" :image-size="70" />
    </div>

    <!-- 通知详情抽屉 -->
    <el-drawer v-model="detailDrawer" title="消息详情" size="520px" direction="rtl" destroy-on-close>
      <el-descriptions v-if="cur" :column="1" border>
        <el-descriptions-item label="渠道">{{ channelLabel(cur.channel_type) }}</el-descriptions-item>
        <el-descriptions-item label="事件">{{ cur.event_type }}</el-descriptions-item>
        <el-descriptions-item label="接收人">{{ cur.receiver }}</el-descriptions-item>
        <el-descriptions-item label="主题">{{ cur.subject }}</el-descriptions-item>
        <el-descriptions-item label="状态">
          <el-tag :type="stType(cur.notify_status)" size="small">{{ distribStatus(cur.notify_status) }}</el-tag>
        </el-descriptions-item>
        <el-descriptions-item label="重试次数">{{ cur.retry_count ?? 0 }}</el-descriptions-item>
        <el-descriptions-item label="发送时间">{{ fmtDateTime(cur.sent_at) || '--' }}</el-descriptions-item>
        <el-descriptions-item label="详细内容">
          <div style="white-space: pre-wrap; word-break: break-all; font-size: 13px; line-height: 1.6; background: #fafafa; padding: 10px; border-radius: 4px">{{ cur.content_body || cur.content_summary || '(无)' }}</div>
        </el-descriptions-item>
      </el-descriptions>
    </el-drawer>
  </div>
</template>

<script setup>
import { ref, onMounted, computed } from 'vue';
import PageHeader from '../../components/PageHeader.vue';
import { useAuthStore } from '../../stores/auth';
import { notifyLogs, notifyDelete, createConfig } from '../../api';
import { distribStatus } from '../../utils/plat';
import { fmtDateTime } from '../../utils/datetime';
import { ElMessage, ElMessageBox } from 'element-plus';

const auth = useAuthStore();
const isSuper = computed(() => auth.isSuper);
const q = ref({ channel_type: '', notify_status: '' });
const list = ref([]);
const detailDrawer = ref(false);
const cur = ref(null);

const CHANNEL_LABEL = { WECOM: '企微', FEISHU: '飞书', MAIL: '邮件', DINGTALK: '钉钉' };
const channelLabel = (c) => CHANNEL_LABEL[c] || c || '--';

function stType(s) { return { SENT: 'success', PENDING: 'warning', FAILED: 'danger', RETRY: 'warning', DUP: 'info' }[s] || 'info'; }
async function load() {
  const d = await notifyLogs({ channel_type: q.value.channel_type || undefined, notify_status: q.value.notify_status || undefined });
  list.value = d.list;
}
function openDetail(row) { cur.value = row; detailDrawer.value = true; }
async function del(row) {
  await notifyDelete(row.id);
  ElMessage.success('已删除');
  load();
}
async function sendTest() {
  const { value } = await ElMessageBox.prompt('接收人（群/人员/邮箱）', '发送测试', { inputValue: 'test@deep-live.local' });
  await createConfig({ config_key: 'NOTIFY_TEST', config_value: value, config_type: 'PARAM', config_group: 'notify' });
  ElMessage.success('测试通知已入队');
}
onMounted(load);
</script>