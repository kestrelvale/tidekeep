<template>
  <div>
    <PageHeader title="线索台账">
      <template #actions>
        <el-button v-if="canWrite" type="primary" @click="openCreate">录入线索</el-button>
      </template>
      <template #toolbar>
        <el-input v-model="q.keyword" placeholder="姓名 / 手机号后4位 / 场次" clearable style="width: var(--ctl-md)" @keyup.enter="load" />
        <el-select v-model="q.lead_status" multiple collapse-tags placeholder="状态（多选）" clearable style="width: var(--ctl-sm)" @change="load">
          <el-option v-for="s in ['NEW','ASSIGNED','FOLLOWING','CONVERTED','LOST','INVALID']" :key="s" :label="leadStatusLabel(s)" :value="s" />
        </el-select>
        <el-select v-model="q.platform" multiple collapse-tags placeholder="平台（多选）" clearable style="width: var(--ctl-sm)" @change="load">
          <el-option v-for="p in PLATFORM_OPTIONS" :key="p" :label="plat(p)" :value="p" />
        </el-select>
        <el-select v-model="q.lead_source" multiple collapse-tags placeholder="来源（多选）" clearable style="width: var(--ctl-sm)" @change="load">
          <el-option v-for="s in ['DOUYIN_LIVE','SHIPINHAO_LIVE','XIAOHONGSHU_LIVE','MANUAL','IMPORT']" :key="s" :label="leadSource(s)" :value="s" />
        </el-select>
        <span class="filter-label">留资时间</span>
        <el-date-picker v-model="range" type="daterange" value-format="YYYY-MM-DD" @change="load" />
        <el-button type="primary" @click="load">查询</el-button>
        <div style="flex: 1"></div>
      </template>
    </PageHeader>
    <div class="page-card">
    <el-table :data="list" size="default">
      <el-table-column type="index" label="序号" width="70" :index="seq" />
      <el-table-column prop="customer_name" label="客户" min-width="90" />
      <el-table-column prop="phone_normal" label="手机号" width="130"><template #default="{ row }">{{ row.phone_normal || '--' }}</template></el-table-column>
      <el-table-column prop="lead_status" label="状态" width="100">
        <template #default="{ row }"><el-tag :type="stType(row.lead_status)" size="small">{{ leadStatusLabel(row.lead_status) }}</el-tag></template>
      </el-table-column>
      <el-table-column prop="platform" label="平台" width="90">
        <template #default="{ row }"><el-tag size="small" effect="plain">{{ plat(row.platform) }}</el-tag></template>
      </el-table-column>
      <el-table-column prop="lead_source" label="来源" width="130">
        <template #default="{ row }">{{ leadSource(row.lead_source) }}</template>
      </el-table-column>
      <el-table-column label="留资时间" width="150"><template #default="{ row }">{{ fmt(row.leave_time || row.created_at) }}</template></el-table-column>
      <el-table-column label="获客主播" width="140">
        <template #default="{ row }">
          <span>{{ row.host_anchor || '--' }}</span>
          <el-button v-if="canWrite" size="small" type="primary" link @click="openHostAnchor(row)">设置</el-button>
        </template>
      </el-table-column>
      <el-table-column label="归属销售" width="120">
        <template #default="{ row }">
          <el-input v-model="row.sales_owner" size="small" placeholder="-" :disabled="!canWrite" @change="saveExtra(row, 'sales_owner')" />
        </template>
      </el-table-column>
      <el-table-column label="抖音号" width="130">
        <template #default="{ row }">
          <el-input v-model="row.user_source" size="small" placeholder="-" :disabled="!canWrite" @change="saveExtra(row, 'user_source')" />
        </template>
      </el-table-column>
      <el-table-column prop="weixin" label="微信号" width="120" show-overflow-tooltip />
      <el-table-column label="直播间评论" width="140">
        <template #default="{ row }">
          <el-input v-model="row.live_comment" size="small" placeholder="-" @change="saveExtra(row, 'live_comment')" />
        </template>
      </el-table-column>
      <el-table-column label="私信互动" width="140">
        <template #default="{ row }">
          <el-input v-model="row.private_interact" size="small" placeholder="-" @change="saveExtra(row, 'private_interact')" />
        </template>
      </el-table-column>
      <el-table-column label="跟进" min-width="180">
        <template #default="{ row }">
          <span>次数 {{ row.follow_count }}</span>
          <div style="font-size: 12px; color: var(--ink-3)">下次 {{ fmt(row.next_follow_time) }}</div>
        </template>
      </el-table-column>
      <el-table-column label="操作" width="170" fixed="right">
        <template #default="{ row }">
          <div class="tbl-ops">
            <el-button class="op-view" size="small" @click="showDetail(row)">详情</el-button>
            <RowMore :items="rowMoreItems(row)" @command="(k) => onMoreCmd(row, k)" />
          </div>
        </template>
      </el-table-column>
    </el-table>
    <el-pagination v-model:current-page="page" :page-size="size" :total="total" layout="total, prev, pager, next" @current-change="load" />
    </div>

    <!-- 录入线索（el-drawer 替换原 el-dialog） -->
    <el-drawer v-model="createDialog" title="录入线索" size="520px" direction="rtl" destroy-on-close>
      <el-form :model="createForm" label-width="90px">
        <el-form-item label="姓名" required><el-input v-model="createForm.customer_name" /></el-form-item>
        <el-form-item label="手机号"><el-input v-model="createForm.phone" maxlength="11" placeholder="选填（可空，用于微信补录）" /></el-form-item>
        <el-form-item label="平台" required>
          <el-select v-model="createForm.platform" style="width: 100%"><el-option v-for="p in PLATFORM_OPTIONS" :key="p" :label="plat(p)" :value="p" /></el-select>
        </el-form-item>
        <el-form-item label="来源" required>
          <el-select v-model="createForm.lead_source" style="width: 100%"><el-option v-for="s in ['MANUAL','IMPORT']" :key="s" :label="leadSource(s)" :value="s" /></el-select>
        </el-form-item>
        <el-form-item label="微信号"><el-input v-model="createForm.weixin" placeholder="微信账号 / 备注" clearable /></el-form-item>
        <el-form-item label="留资时间" required>
          <el-date-picker v-model="createForm.leave_time" type="datetime" format="YYYY-MM-DD HH:mm" value-format="YYYY-MM-DDTHH:mm:ss" :default-value="new Date()" style="width: 100%" />
        </el-form-item>
      </el-form>
      <template #footer><el-button type="danger" plain @click="createDialog = false">取消</el-button><el-button type="primary" @click="saveCreate">保存</el-button></template>
    </el-drawer>

    <!-- 分配 -->
    <el-dialog v-model="assignDialog" title="分配线索" width="420px">
      <el-form label-width="80px">
        <el-form-item label="负责人">
          <el-select v-model="assignTarget" filterable style="width: 100%">
            <el-option v-for="c in consultants" :key="c.account_id" :label="`${c.display_name}（${c.role_code}）`" :value="c.account_id" />
          </el-select>
        </el-form-item>
      </el-form>
      <template #footer><el-button type="danger" plain @click="assignDialog = false">取消</el-button><el-button type="primary" @click="doAssign">确认分配</el-button></template>
    </el-dialog>

    <!-- 详情 + 跟进 -->
    <el-drawer v-model="detailDrawer" title="线索详情" size="640px">
      <template v-if="detail">
        <el-descriptions :column="2" border>
          <el-descriptions-item label="客户">{{ detail.customer_name }}</el-descriptions-item>
          <el-descriptions-item label="手机号">{{ detail.phone_normal }}</el-descriptions-item>
          <el-descriptions-item label="状态">{{ leadStatusLabel(detail.lead_status) }}</el-descriptions-item>
          <el-descriptions-item label="平台">{{ plat(detail.platform) }}</el-descriptions-item>
          <el-descriptions-item label="来源">{{ leadSource(detail.lead_source) }}</el-descriptions-item>
          <el-descriptions-item label="跟进次数">{{ detail.follow_count }}</el-descriptions-item>
          <el-descriptions-item v-if="detail.turnover_amount != null" label="成交额">{{ detail.turnover_amount }}</el-descriptions-item>
          <el-descriptions-item v-if="detail.customer_id" label="客户档案">
            <el-button size="small" type="primary" link @click="openCustomer(detail.customer_id)">查看档案</el-button>
          </el-descriptions-item>
        </el-descriptions>
        <h4 style="margin: 16px 0 8px">跟进记录</h4>
        <el-timeline v-if="detail.followups && detail.followups.length">
          <el-timeline-item v-for="f in detail.followups" :key="f.id" :timestamp="fmt(f.follow_time)" placement="top">
            <b>{{ f.follow_type }}</b> · {{ f.followed_by_name }}<div>{{ f.follow_content }}</div>
          </el-timeline-item>
        </el-timeline>
        <el-empty v-else description="暂无跟进" :image-size="60" />
        <el-divider />
        <el-form v-if="canFollow" label-width="80px">
          <el-form-item label="方式">
            <el-select v-model="followForm.follow_type" style="width: 100%"><el-option v-for="s in ['CALL','WECHAT','MESSAGE','VISIT','OTHER']" :key="s" :label="s" :value="s" /></el-select>
          </el-form-item>
          <el-form-item label="内容" required><el-input v-model="followForm.content" type="textarea" /></el-form-item>
          <el-form-item label="下次跟进"><el-date-picker v-model="followForm.next_follow_time" type="datetime" value-format="YYYY-MM-DDTHH:mm:ss" style="width: 100%" /></el-form-item>
          <el-button type="primary" @click="saveFollow">提交跟进</el-button>
          <el-button type="success" plain @click="openConvert">转化上报</el-button>
        </el-form>
      </template>
    </el-drawer>

    <!-- 客户档案内嵌抽屉 -->
    <el-drawer v-model="customerDrawer" title="客户档案" size="560px" direction="rtl" destroy-on-close>
      <div class="page-card" style="margin-bottom: 14px">
        <h3 class="page-title">客户档案 <el-tag v-if="c.is_important" type="warning" size="small">重要客户</el-tag></h3>
        <el-descriptions :column="2" border>
          <el-descriptions-item label="姓名">{{ c.primary_name }}</el-descriptions-item>
          <el-descriptions-item label="手机号">{{ c.primary_phone }}</el-descriptions-item>
          <el-descriptions-item label="平台">{{ (c.platform_names || []).join(' / ') || '--' }}</el-descriptions-item>
          <el-descriptions-item label="线索数">{{ c.lead_count }}</el-descriptions-item>
          <el-descriptions-item label="跟进次数">{{ c.total_follow_count }}</el-descriptions-item>
          <el-descriptions-item label="累计成交">{{ c.total_turnover_amount ?? '--' }}</el-descriptions-item>
          <el-descriptions-item label="备注">{{ c.remark || '--' }}</el-descriptions-item>
          <el-descriptions-item label="标签">
            <el-tag v-for="t in c.tags || []" :key="t" size="small" style="margin-right: 4px">{{ t }}</el-tag>
          </el-descriptions-item>
        </el-descriptions>
        <div style="margin-top: 12px; display: flex; gap: 10px">
          <el-button size="small" type="warning" plain @click="tagDialog = true">打标签</el-button>
          <el-button v-if="canMerge" size="small" type="danger" plain @click="mergeDialog = true">客户合并</el-button>
        </div>
      </div>

      <div class="page-card">
        <h3 class="page-title">关联线索</h3>
        <el-table :data="c.leads || []" size="small">
          <el-table-column type="index" label="序号" width="70" />
          <el-table-column prop="customer_name" label="客户" min-width="80" />
          <el-table-column label="状态" width="100"><template #default="{ row }">{{ leadStatusLabel(row.lead_status) }}</template></el-table-column>
          <el-table-column label="平台" width="90"><template #default="{ row }">{{ plat(row.platform) }}</template></el-table-column>
        </el-table>
        <el-empty v-if="!(c.leads || []).length" description="无关联线索" :image-size="60" />
      </div>

      <div class="page-card" style="margin-top: 14px">
        <h3 class="page-title">沟通时间线</h3>
        <el-timeline>
          <el-timeline-item v-for="f in c.timeline || []" :key="f.id" :timestamp="fmt(f.follow_time)" placement="top">
            <b>{{ f.follow_type }}</b> · {{ f.followed_by_name }}<div>{{ f.follow_content }}</div>
          </el-timeline-item>
        </el-timeline>
        <el-empty v-if="!(c.timeline || []).length" description="暂无沟通记录" :image-size="60" />
      </div>

      <el-dialog v-model="tagDialog" title="打标签" width="420px">
        <el-form label-width="70px">
          <el-form-item label="标签"><el-input v-model="newTag" @keyup.enter="addTag" placeholder="输入后回车添加" /></el-form-item>
          <el-form-item label="现有">
            <el-tag v-for="t in c.tags || []" :key="t" closable @close="removeTag(t)" style="margin-right: 6px">{{ t }}</el-tag>
          </el-form-item>
        </el-form>
        <template #footer><el-button @click="tagDialog = false">关闭</el-button><el-button type="primary" @click="saveTags">保存</el-button></template>
      </el-dialog>

      <el-dialog v-model="mergeDialog" title="客户合并" width="420px">
        <el-form label-width="90px">
          <el-form-item label="被合并客户ID"><el-input-number v-model="slaveId" :min="1" style="width: 100%" /></el-form-item>
          <el-form-item label="合并依据"><el-input v-model="mergeReason" type="textarea" /></el-form-item>
        </el-form>
        <template #footer><el-button type="danger" plain @click="mergeDialog = false">取消</el-button><el-button type="danger" @click="doMerge">确认合并</el-button></template>
      </el-dialog>
    </el-drawer>

    <!-- 转化 -->
    <el-dialog v-model="convertDialog" title="转化上报" width="460px">
      <el-form label-width="90px">
        <el-form-item label="成交金额" required><el-input-number v-model="convertForm.turnover_amount" :min="0" :precision="2" style="width: 100%" /></el-form-item>
        <el-form-item label="成交日期" required><el-date-picker v-model="convertForm.turnover_date" type="date" value-format="YYYY-MM-DD" style="width: 100%" /></el-form-item>
      </el-form>
      <template #footer><el-button type="danger" plain @click="convertDialog = false">取消</el-button><el-button type="primary" @click="saveConvert">确认转化</el-button></template>
    </el-dialog>

    <!-- 获客主播(后补/改) -->
    <el-dialog v-model="hostDialog" title="获客主播" width="380px">
      <el-form label-width="80px">
        <el-form-item label="主播"><el-input v-model="hostAnchorInput" placeholder="主播姓名，双主播用逗号分隔，如：杨xx,李xx" /></el-form-item>
      </el-form>
      <template #footer><el-button type="danger" plain @click="hostDialog = false">取消</el-button><el-button type="primary" @click="saveHostAnchor">保存</el-button></template>
    </el-dialog>

    <!-- 主播时间冲突：覆盖 / 双主播 -->
    <el-dialog v-model="conflictDialog" title="主播时间冲突" width="480px">
      <p>该线索的留电时间还命中了<b>其他主播</b>：<b style="color:#f56c6c">{{ conflictAnchors.join('、') }}</b>。</p>
      <p style="color: var(--ink-3); font-size: 13px">请选择：覆盖为仅本主播，或调整为双主播共同获客。</p>
      <template #footer>
        <el-button @click="decideConflict('overwrite')">覆盖原主播</el-button>
        <el-button type="primary" @click="decideConflict('dual')">双主播获得该客户</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup>
import { ref, onMounted, computed } from 'vue';
import { useRouter, useRoute } from 'vue-router';
import { useAuthStore } from '../../stores/auth';
import PageHeader from '../../components/PageHeader.vue';
import RowMore from '../../components/RowMore.vue';
import { listLeads, getLead, createLead, updateLeadExtra, assignLead, addFollowup, leadStatus, optionsConsultants, setLeadHostAnchor, getCustomer, customerTags, mergeCustomer } from '../../api';
import { plat, PLATFORM_OPTIONS, leadStatus as leadStatusLabel, leadSource } from '../../utils/plat';
import { fmtDateTime } from '../../utils/datetime';
import { ElMessage, ElMessageBox } from 'element-plus';

const router = useRouter();
const route = useRoute();
const auth = useAuthStore();
const canWrite = computed(() => auth.roleCodes.some((r) => ['SUPER_ADMIN', 'OP_MANAGER', 'OPERATOR'].includes(r)));
const canAssign = computed(() => auth.roleCodes.some((r) => ['SUPER_ADMIN', 'OP_MANAGER', 'OPERATOR'].includes(r)));
const canFollow = computed(() => auth.roleCodes.some((r) => ['SUPER_ADMIN', 'OP_MANAGER', 'OPERATOR', 'CONSULTANT', 'SUPPORT'].includes(r)));
const canMerge = computed(() => auth.roleCodes.some((r) => ['SUPER_ADMIN', 'OP_MANAGER'].includes(r)));

const q = ref(initQuery());
const range = ref(initRange());
const list = ref([]);
const total = ref(0);
const page = ref(1);
const seq = (i) => (page.value - 1) * size + i + 1;
const size = 20;
const consultants = ref([]);

// 从路由 query 初始化（运营总览「留资」卡片跳转透传同一周期/平台，打开即同口径）
function initRange() {
  const f = route.query.dateFrom, t = route.query.dateTo;
  if (f && t && /^\d{4}-\d{2}-\d{2}$/.test(f) && /^\d{4}-\d{2}-\d{2}$/.test(t) && f <= t) return [f, t];
  return null;
}
function initQuery() {
  const v = { keyword: '', lead_status: [], platform: [], lead_source: [] };
  if (route.query.platform) {
    const arr = String(route.query.platform).split(',').map((s) => s.trim()).filter(Boolean);
    v.platform = arr.length === 1 && PLATFORM_OPTIONS.includes(arr[0]) ? arr : [];
  }
  return v;
}

const createDialog = ref(false);
const createForm = ref({});
const assignDialog = ref(false);
const assignTarget = ref(null);
let assignRow = null;
const detailDrawer = ref(false);
const detail = ref(null);
const followForm = ref({ follow_type: 'CALL', content: '', next_follow_time: null });
const convertDialog = ref(false);
const convertForm = ref({ turnover_amount: 0, turnover_date: '' });
const hostDialog = ref(false);
const hostAnchorInput = ref('');
let hostRow = null;
const conflictDialog = ref(false);
const conflictAnchors = ref([]);
let conflictPending = null;

// 客户档案抽屉相关
const customerDrawer = ref(false);
const currentCustomerId = ref(null);
const c = ref({});
const tagDialog = ref(false);
const newTag = ref('');
const mergeDialog = ref(false);
const slaveId = ref(null);
const mergeReason = ref('');

function openHostAnchor(row) { hostRow = row; hostAnchorInput.value = row.host_anchor || ''; hostDialog.value = true; }
async function saveHostAnchor() {
  if (!hostAnchorInput.value.trim()) return ElMessage.warning('请输入主播');
  const r = await setLeadHostAnchor(hostRow.id, { anchor_name: hostAnchorInput.value.trim() });
  if (r && r.needDecision) {
    conflictAnchors.value = (r.conflictAnchors || []).filter((x) => x !== hostAnchorInput.value.trim());
    conflictPending = { id: hostRow.id, anchor_name: hostAnchorInput.value.trim() };
    conflictDialog.value = true;
    hostDialog.value = false;
    return;
  }
  ElMessage.success('已设置');
  hostDialog.value = false;
  load();
}
async function decideConflict(mode) {
  await setLeadHostAnchor(conflictPending.id, { anchor_name: conflictPending.anchor_name, mode });
  ElMessage.success('已保存');
  conflictDialog.value = false;
  hostDialog.value = false;
  load();
}

function stType(s) { return { NEW: 'info', ASSIGNED: 'primary', FOLLOWING: 'warning', CONVERTED: 'success', LOST: 'danger', INVALID: 'danger' }[s] || 'info'; }
function fmt(d) { return fmtDateTime(d); }

// 客户档案抽屉
function openCustomer(id) {
  currentCustomerId.value = id;
  customerDrawer.value = true;
  loadCustomer();
}
async function loadCustomer() { c.value = await getCustomer(currentCustomerId.value); }
function addTag() {
  if (!newTag.value) return;
  c.value.tags = [...(c.value.tags || []), newTag.value];
  newTag.value = '';
}
async function removeTag(t) { c.value.tags = (c.value.tags || []).filter((x) => x !== t); }
async function saveTags() {
  await customerTags(currentCustomerId.value, { tags_add: c.value.tags || [] });
  ElMessage.success('已保存');
  tagDialog.value = false;
}
async function doMerge() {
  await ElMessageBox.confirm('合并后 slave 客户将归档，确认？', '二次确认', { type: 'warning' });
  await mergeCustomer(currentCustomerId.value, { slave_customer_id: slaveId.value, merge_reason: mergeReason.value, confirm: true });
  ElMessage.success('已合并');
  mergeDialog.value = false;
  loadCustomer();
}

async function load() {
  const d = await listLeads({
    keyword: q.value.keyword || undefined,
    lead_status: q.value.lead_status.length ? q.value.lead_status.join(',') : undefined,
    platform: q.value.platform.length ? q.value.platform.join(',') : undefined,
    lead_source: q.value.lead_source.length ? q.value.lead_source.join(',') : undefined,
    dateFrom: range.value && range.value[0], dateTo: range.value && range.value[1],
    page: page.value, size,
  });
  list.value = d.list; total.value = d.total;
  if (route.query.focus) {
    const f = list.value.find((x) => x.id === Number(route.query.focus));
    if (f) showDetail(f);
  }
}

function openCreate() { createForm.value = { customer_name: '', phone: '', platform: 'DOUYIN', lead_source: 'MANUAL', weixin: '', leave_time: new Date().toISOString().slice(0, 19) }; createDialog.value = true; }
async function saveCreate() {
  await createLead(createForm.value);
  ElMessage.success('已录入');
  createDialog.value = false;
  load();
}
// 台账内联编辑：直播间评论 / 私信互动
async function saveExtra(row, key) {
  try {
    await updateLeadExtra(row.id, { [key]: row[key] || null });
    ElMessage.success('已保存');
  } catch (e) { ElMessage.error(e?.message || '保存失败'); }
}
async function showDetail(row) {
  detail.value = await getLead(row.id);
  followForm.value = { follow_type: 'CALL', content: '', next_follow_time: null };
  detailDrawer.value = true;
}
async function openAssign(row) { assignRow = row; assignTarget.value = null; assignDialog.value = true; }
// 行操作折叠：主=详情；其余(分配/跟进)收进「更多」
function rowMoreItems(row) {
  const items = [];
  if (canAssign.value && !row.assignee_id) items.push({ key: 'assign', label: '分配' });
  if (canFollow.value) items.push({ key: 'follow', label: '跟进' });
  return items;
}
function onMoreCmd(row, k) {
  if (k === 'assign') openAssign(row);
  else if (k === 'follow') openFollow(row);
}
onMounted(async () => { consultants.value = (await optionsConsultants()).list; load(); });
async function doAssign() {
  if (!assignTarget.value) return ElMessage.warning('请选择负责人');
  await assignLead(assignRow.id, { assignee_id: assignTarget.value, assign_way: 'MANUAL' });
  ElMessage.success('已分配');
  assignDialog.value = false;
  load();
}
async function saveFollow() {
  await addFollowup(detail.value.id, { ...followForm.value, version: detail.value.version });
  ElMessage.success('跟进已记录');
  showDetail(detail.value);
}
function openConvert() { convertForm.value = { turnover_amount: 0, turnover_date: new Date().toISOString().slice(0, 10) }; convertDialog.value = true; }
async function saveConvert() {
  await leadStatus(detail.value.id, { lead_status: 'CONVERTED', version: detail.value.version, ...convertForm.value });
  ElMessage.success('已上报转化');
  convertDialog.value = false;
  showDetail(detail.value);
  load();
}

onMounted(async () => { consultants.value = (await optionsConsultants()).list; load(); });
</script>
