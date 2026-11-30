<template>
  <div>
    <PageHeader :title="'系统配置'">
      <template #actions><el-tag type="info" size="small">变更写审计 CONFIG_CHANGE</el-tag><el-button v-if="isSuper" type="primary" @click="openDialog()">新增配置</el-button></template>
      <template #toolbar>
        <el-select v-model="q.config_group" placeholder="分组" clearable style="width: var(--ctl-sm)" @change="load">
          <el-option v-for="g in groups" :key="g" :label="g" :value="g" />
        </el-select>
        <el-select v-model="q.config_type" placeholder="类型" clearable style="width: var(--ctl-sm)" @change="load">
          <el-option v-for="t in ['PARAM','ENUM','DICT']" :key="t" :label="t" :value="t" />
        </el-select>
        <el-button type="primary" @click="load">查询</el-button>
      </template>
    </PageHeader>
    <div class="page-card" style="margin-bottom:12px">
      <div style="display:flex;align-items:center;justify-content:space-between;margin-bottom:10px">
        <strong>演示与脱敏</strong>
        <span style="font-size:12px;color:#909399">开启后接口返回的客户姓名 / 手机 / 账号统一打码；对外演示建议保持开启</span>
      </div>
      <div style="display:flex;gap:12px;align-items:center;flex-wrap:wrap">
        <el-switch v-model="demoMode" :loading="savingDemo" :disabled="!isSuper" @change="saveDemo" active-text="开启" inactive-text="关闭" />
        <span style="font-size:12px;color:#909399">{{ demoMode ? '全局默认：脱敏开启' : '全局默认：脱敏关闭（谨慎）' }}</span>
        <el-button v-if="isSuper" size="small" text type="primary" @click="openDemoPreview">预览效果</el-button>
      </div>
    </div>
    <div class="page-card" style="margin-bottom:12px">
      <div style="display:flex;align-items:center;justify-content:space-between;margin-bottom:10px">
        <strong>AI 与模型</strong>
        <span style="font-size:12px;color:#909399">选题雷达要用的模型在 OpenBiliClaw 那边配，这里只读状态，不存第二份密钥</span>
      </div>
      <div style="display:flex;gap:12px;align-items:center;flex-wrap:wrap">
        <template v-if="!ai.available">
          <el-tag type="info" size="small">未启动</el-tag>
          <span style="font-size:12px;color:#909399">{{ ai.hint }}</span>
        </template>
        <template v-else-if="ai.configured">
          <el-tag type="success" size="small">模型可用</el-tag>
          <span style="font-size:12px;color:#909399">{{ ai.base }}</span>
        </template>
        <template v-else>
          <el-tag type="warning" size="small">未配置模型</el-tag>
          <span style="font-size:12px;color:#909399">{{ ai.blocking || ai.reason }}</span>
        </template>
        <el-button v-if="ai.available" size="small" text type="primary" @click="openClaw">去配模型</el-button>
      </div>
    </div>
    <div class="page-card" style="margin-bottom:12px">
      <div style="display:flex;align-items:center;justify-content:space-between;margin-bottom:10px">
        <strong>企微直播线索推送</strong>
        <span style="font-size:12px;color:#909399">采集新增直播线索将自动推送到企业微信群（Webhook 机器人）</span>
      </div>
      <div style="display:flex;gap:8px;align-items:center;flex-wrap:wrap">
        <el-input v-model="wv.webhook" placeholder="https://qyapi.weixin.qq.com/cgi-bin/webhook/send?key=xxx" clearable style="width:min(560px,100%)" />
        <el-button v-if="isSuper" type="primary" :loading="savingWv" @click="saveWv">保存</el-button>
        <span v-else style="font-size:12px;color:#909399">（仅管理员可修改）</span>
      </div>
    </div>
    <div class="page-card">
    <el-table :data="list" size="default">
      <el-table-column prop="config_key" label="Key" min-width="200" />
      <el-table-column prop="config_value" label="值" min-width="180"><template #default="{ row }">{{ trunc(row.config_value) }}</template></el-table-column>
      <el-table-column prop="config_type" label="类型" width="90" />
      <el-table-column prop="config_group" label="分组" width="100" />
      <el-table-column prop="config_desc" label="说明" min-width="200" />
      <el-table-column label="敏感" width="70">
        <template #default="{ row }"><el-tag v-if="row.is_sensitive" type="danger" size="small">敏感</el-tag></template>
      </el-table-column>
      <el-table-column prop="config_status" label="状态" width="90">
        <template #default="{ row }"><el-tag :type="row.config_status === 'ACTIVE' ? 'success' : 'info'" size="small">{{ row.config_status }}</el-tag></template>
      </el-table-column>
      <el-table-column label="操作" width="130" fixed="right">
        <template #default="{ row }">
          <div class="tbl-ops" v-if="isSuper">
            <el-button class="op-edit" size="small" @click="openEdit(row)">编辑</el-button>
            <el-popconfirm title="确认删除该配置？" @confirm="del(row)">
              <template #reference><el-button class="op-danger" size="small">删除</el-button></template>
            </el-popconfirm>
          </div>
          <span v-else>只读</span>
        </template>
      </el-table-column>
    </el-table>
    <el-empty v-if="!list.length" description="暂无配置" :image-size="70" />
    </div>

    <el-dialog v-model="dialog" :title="editId ? '编辑配置' : '新增配置'" width="520px">
      <el-form :model="form" label-width="90px">
        <el-form-item label="Key" required><el-input v-model="form.config_key" :disabled="!!editId" /></el-form-item>
        <el-form-item label="值" required><el-input v-model="form.config_value" /></el-form-item>
        <el-form-item label="类型">
          <el-select v-model="form.config_type" style="width: 100%"><el-option v-for="t in ['PARAM','ENUM','DICT']" :key="t" :label="t" :value="t" /></el-select>
        </el-form-item>
        <el-form-item label="分组"><el-input v-model="form.config_group" /></el-form-item>
        <el-form-item label="说明"><el-input v-model="form.config_desc" type="textarea" /></el-form-item>
        <el-form-item label="状态">
          <el-select v-model="form.config_status" style="width: 100%"><el-option label="启用" value="ACTIVE" /><el-option label="停用" value="INACTIVE" /></el-select>
        </el-form-item>
      </el-form>
      <template #footer><el-button @click="dialog = false">取消</el-button><el-button type="primary" :loading="saving" @click="save">保存</el-button></template>
    </el-dialog>
  </div>
</template>

<script setup>
import { ref, onMounted, computed } from 'vue';
import PageHeader from '../../components/PageHeader.vue';
import { useAuthStore } from '../../stores/auth';
import { listConfigs, createConfig, updateConfig, deleteConfig, getWecomWebhook, saveWecomWebhook, getSettings, saveSettings } from '../../api';
import { ElMessage, ElMessageBox } from 'element-plus';

const auth = useAuthStore();
const isSuper = computed(() => auth.isSuper);
const q = ref({ config_group: '', config_type: '' });
const groups = ref(['login', 'metric', 'collect', 'export', 'notify', 'general']);
const list = ref([]);
const dialog = ref(false);
const editId = ref(null);
const saving = ref(false);
const form = ref({});
const wv = ref({ webhook: '' });
const savingWv = ref(false);
const demoMode = ref(true);
const savingDemo = ref(false);
const ai = ref({ available: false, configured: false });

async function loadDemoSetting() {
  try {
    const d = await getSettings();
    demoMode.value = !!d.demo_mode;
    // 选题雷达只读状态：配置本体在 OpenBiliClaw 自己那边，这里不存第二份 api_key
    ai.value = d.ai || ai.value;
  } catch { /* ignore */ }
}
async function saveDemo(v) {
  savingDemo.value = true;
  try {
    await saveSettings({ demo_mode: v });
    ElMessage.success(v ? '已开启全局脱敏' : '已关闭全局脱敏');
    // 本地也同步一下，避免刷新后被旧的浏览器侧选择覆盖
    localStorage.setItem('tide.demo', v ? '1' : '0');
  } catch (e) {
    ElMessage.error('保存失败');
  } finally {
    savingDemo.value = false;
  }
}
function openClaw() {
  window.open((ai.value.base || 'http://127.0.0.1:8420') + '/', '_blank');
}
function openDemoPreview() {
  window.open('/workbench/overview?demo=1', '_blank');
}

async function loadWv() {
  try { const d = await getWecomWebhook(); wv.value.webhook = d.webhook || ''; } catch { wv.value.webhook = ''; }
}
async function saveWv() {
  savingWv.value = true;
  try {
    await saveWecomWebhook((wv.value.webhook || '').trim());
    ElMessage.success('已保存');
    loadWv();
  } catch (e) { ElMessage.error(e.message || '保存失败'); }
  finally { savingWv.value = false; }
}

function trunc(v) { if (v == null) return '--'; const s = typeof v === 'string' ? v : JSON.stringify(v); return s.length > 30 ? s.slice(0, 30) + '…' : s; }
async function load() {
  const d = await listConfigs({ config_group: q.value.config_group || undefined, config_type: q.value.config_type || undefined, size: 100 });
  list.value = d.list;
  const gs = [...new Set(d.list.map((x) => x.config_group).filter(Boolean))];
  if (gs.length) groups.value = [...new Set([...groups.value, ...gs])];
}
function openDialog() { editId.value = null; form.value = { config_key: '', config_value: '', config_type: 'PARAM', config_group: 'general', config_desc: '', config_status: 'ACTIVE' }; dialog.value = true; }
function openEdit(row) {
  editId.value = row.id;
  form.value = { id: row.id, config_key: row.config_key, config_value: typeof row.config_value === 'object' ? JSON.stringify(row.config_value) : (row.config_value ?? ''), config_type: row.config_type || 'PARAM', config_group: row.config_group || 'general', config_desc: row.config_desc || '', config_status: row.config_status || 'ACTIVE', version: row.version };
  dialog.value = true;
}
async function save() {
  saving.value = true;
  try {
    if (editId.value) {
      await updateConfig(editId.value, { config_value: form.value.config_value, config_desc: form.value.config_desc, config_status: form.value.config_status, version: form.value.version });
    } else {
      await createConfig({ ...form.value });
    }
    ElMessage.success(editId.value ? '已更新' : '已新增');
    dialog.value = false;
    load();
  } finally { saving.value = false; }
}
async function del(row) {
  try {
    await deleteConfig(row.id);
    ElMessage.success('已删除');
    load();
  } catch (e) { ElMessage.error(e.message || '删除失败'); }
}
onMounted(loadDemoSetting);

onMounted(() => { load(); loadWv(); });
</script>
