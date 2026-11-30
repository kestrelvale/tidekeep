<template>
  <div>
    <PageHeader title="场次台账">
      <template #toolbar>
        <el-input v-model="q.campaign" placeholder="场次关键字/主题" clearable style="width: var(--ctl-sm)" @keyup.enter="load" />
        <el-select v-model="q.platforms" multiple collapse-tags placeholder="平台（多选）" clearable style="width: var(--ctl-md)" @change="load">
          <el-option v-for="p in platforms" :key="p.code" :label="p.name" :value="p.code" />
        </el-select>
        <el-select v-model="q.anchor_ids" multiple collapse-tags placeholder="主播（多选）" clearable style="width: var(--ctl-md)" @change="load">
          <el-option v-for="a in anchorOpts" :key="a.anchor_id" :label="a.anchor_name" :value="a.anchor_id" />
        </el-select>
        <el-select v-model="q.statuses" multiple collapse-tags placeholder="状态（多选）" clearable style="width: var(--ctl-md)" @change="load">
          <el-option v-for="s in ['DRAFT','LIVE','ENDED','CANCELLED']" :key="s" :label="STATUS_LABEL[s]" :value="s" />
        </el-select>
        <el-select v-model="q.timeField" placeholder="时间字段" clearable style="width: var(--ctl-sm)" @change="load">
          <el-option label="计划开始时间" value="session_start_at" />
          <el-option label="计划结束时间" value="session_end_at" />
          <el-option label="实际开始时间" value="actual_start_at" />
          <el-option label="实际结束时间" value="actual_end_at" />
        </el-select>
        <el-date-picker v-model="range" type="daterange" value-format="YYYY-MM-DD" @change="load" />
        <el-button type="primary" @click="load">查询</el-button>
      </template>
    </PageHeader>
    <div class="page-card">
      <!-- 1+N 树形展示：主场次(1) + 联播分场子场次(N) 默认展开 -->
      <el-table :data="list" size="default" row-key="id" default-expand-all :tree-props="{ children: 'children' }">
        <el-table-column type="index" label="序号" width="70" :index="seq" />
        <el-table-column label="主题" min-width="220" show-overflow-tooltip><template #default="{ row }">{{ row.campaign_title || '—' }}</template></el-table-column>
        <el-table-column label="日期" width="110">
          <template #default="{ row }">{{ dateOnly(row.start_at) }}</template>
        </el-table-column>
        <el-table-column label="场次" width="70">
          <template #default="{ row }"><span class="session-seq">第 {{ row.session_seq || '--' }} 场</span></template>
        </el-table-column>
        <el-table-column label="计划开始时间" width="110">
          <template #default="{ row }">{{ hm(row.start_at) }}</template>
        </el-table-column>
        <el-table-column label="计划结束时间" width="110">
          <template #default="{ row }">{{ hm(row.end_at) }}</template>
        </el-table-column>
        <el-table-column label="实际开始时间" width="110">
          <template #default="{ row }">{{ hm(row.actual_start_at) }}</template>
        </el-table-column>
        <el-table-column label="实际结束时间" width="110">
          <template #default="{ row }">{{ hm(row.actual_end_at) }}</template>
        </el-table-column>
        <el-table-column label="直播时长" width="90">
          <template #default="{ row }">{{ durText(row.live_duration_min) }}</template>
        </el-table-column>
        <el-table-column label="平台" width="140">
          <template #default="{ row }">
            <el-tag v-for="(p, i) in rowPlatforms(row)" :key="i" size="small" effect="plain" style="margin-right: 4px">{{ plat(p) }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column label="平台数" width="80">
          <template #default="{ row }">{{ rowPlatforms(row).length }}</template>
        </el-table-column>
        <el-table-column prop="anchor_name" label="主播" width="90" />
        <el-table-column label="状态" width="100">
          <template #default="{ row }">
            <el-tag :type="STATUS_TYPE[statusByTime(row)]" size="small">{{ STATUS_LABEL[statusByTime(row)] }}</el-tag>
            <el-tag v-if="row.missing_flags" type="warning" size="small" style="margin-left: 4px">缺失</el-tag>
          </template>
        </el-table-column>
        <el-table-column prop="watch_count" label="观看人次" width="90" />
        <el-table-column label="留资" width="70"><template #default="{ row }">{{ row.lead_count ?? 0 }}</template></el-table-column>
        <el-table-column label="花费" width="100">
          <template #default="{ row }">{{ row.spend_amount ?? '待对账' }}</template>
        </el-table-column>
        <el-table-column label="操作" width="170" fixed="right">
          <template #default="{ row }">
            <div class="tbl-ops">
              <el-button class="op-view" size="small" @click="goDetail(row)">详情</el-button>
              <RowMore :items="rowMoreItems(row)" @command="(k) => onMoreCmd(row, k)" />
            </div>
          </template>
        </el-table-column>
      </el-table>
      <el-pagination v-model:current-page="page" :page-size="size" :total="total" layout="total, prev, pager, next" @current-change="load" />
    </div>

    <!-- 场次详情内嵌抽屉 -->
    <el-drawer v-model="detailDrawer" title="场次详情" size="560px" direction="rtl" destroy-on-close>
      <div class="page-card" style="margin-bottom: 14px">
        <el-descriptions :column="2" border>
          <el-descriptions-item label="主题">{{ s.campaign_title || '—' }}</el-descriptions-item>
          <el-descriptions-item label="平台">
            <el-tag v-for="(p, i) in (s.platforms || [s.platform]).filter(Boolean)" :key="i" size="small" effect="plain" style="margin-right: 4px">{{ plat(p) }}</el-tag>
          </el-descriptions-item>
          <el-descriptions-item label="主播">{{ s.anchor_name || '—' }}</el-descriptions-item>
          <el-descriptions-item label="状态">
            <el-tag :type="STATUS_TYPE[statusByTime(s)]" size="small">{{ STATUS_LABEL[statusByTime(s)] }}</el-tag>
          </el-descriptions-item>
          <el-descriptions-item v-if="statusByTime(s) === 'CANCELLED'" label="取消原因" :span="2">{{ s.cancel_reason || '--' }}</el-descriptions-item>
          <el-descriptions-item label="日期">{{ dateOnly(s.start_at) }}</el-descriptions-item>
          <el-descriptions-item label="直播时长">{{ durText(s.live_duration_min) }}</el-descriptions-item>
          <el-descriptions-item label="计划开始">{{ hm(s.start_at) }}</el-descriptions-item>
          <el-descriptions-item label="计划结束">{{ hm(s.end_at) }}</el-descriptions-item>
          <el-descriptions-item label="实际开始">{{ hm(s.actual_start_at) }}</el-descriptions-item>
          <el-descriptions-item label="实际结束">{{ hm(s.actual_end_at) }}</el-descriptions-item>
        </el-descriptions>
      </div>

      <div class="metric-cards">
        <div class="metric-card"><div class="label">观看人次</div><div class="value">{{ s.kpis?.watch_count ?? '--' }}</div></div>
        <div class="metric-card"><div class="label">观看人数</div><div class="value">{{ s.kpis?.viewer_count ?? '--' }}</div></div>
        <div class="metric-card"><div class="label">新增粉丝</div><div class="value">{{ s.kpis?.add_fans ?? '--' }}</div></div>
        <div class="metric-card"><div class="label">峰值在线</div><div class="value">{{ s.kpis?.peak_online ?? '--' }}</div></div>
        <div class="metric-card"><div class="label">留资 / 转化</div><div class="value">{{ s.derived?.lead_count ?? 0 }}</div><div class="sub">转化 {{ s.derived?.conversion_count ?? 0 }}</div></div>
        <div class="metric-card"><div class="label">单客成本 / ROI</div><div class="value">{{ s.derived?.cpl ?? '--' }}</div><div class="sub">ROI {{ s.derived?.roi ?? '--' }}</div></div>
      </div>

      <div class="page-card" style="margin-top: 14px">
        <h3 class="page-title">留资列表</h3>
        <el-table :data="s.leads || []" size="small">
          <el-table-column type="index" label="序号" width="70" />
          <el-table-column prop="lead_name" label="客户" min-width="90" />
          <el-table-column prop="phone" label="手机号" width="120" />
          <el-table-column label="状态" width="110"><template #default="{ row }">{{ leadStatus(row.lead_status) }}</template></el-table-column>
        </el-table>
        <el-empty v-if="!(s.leads || []).length" description="暂无留资" :image-size="60" />
      </div>

      <div class="page-card" style="margin-top: 14px">
        <h3 class="page-title">
          花费明细
          <el-button v-if="canManager && s.status === 'ENDED'" size="small" type="primary" style="margin-left: auto" @click="openSpend">登记花费</el-button>
        </h3>
        <el-table :data="s.spend || []" size="small">
          <el-table-column prop="channel" label="渠道" width="110" />
          <el-table-column prop="amount" label="应付" width="100" />
          <el-table-column prop="paid_amount" label="实付" width="100">
            <template #default="{ row }">{{ row.paid_amount ?? '--' }}</template>
          </el-table-column>
          <el-table-column label="状态" width="110"><template #default="{ row }">{{ spendStatus(row.spend_status) }}</template></el-table-column>
        </el-table>
        <el-empty v-if="!(s.spend || []).length" description="暂无花费单" :image-size="60" />
      </div>

      <div v-if="canWrite && s.status === 'ENDED'" class="page-card" style="margin-top: 14px">
        <h3 class="page-title">缺失指标回填</h3>
        <el-form inline>
          <el-form-item label="观看人次"><el-input-number v-model="fill.watch_count" :min="0" /></el-form-item>
          <el-form-item label="观看人数"><el-input-number v-model="fill.viewer_count" :min="0" /></el-form-item>
          <el-form-item label="新增粉丝"><el-input-number v-model="fill.add_fans" :min="0" /></el-form-item>
          <el-form-item label="峰值在线"><el-input-number v-model="fill.peak_online" :min="0" /></el-form-item>
          <el-form-item label="评论数"><el-input-number v-model="fill.comment_count" :min="0" /></el-form-item>
          <el-form-item label="互动量"><el-input-number v-model="fill.interact_count" :min="0" /></el-form-item>
          <el-form-item label="评论人数"><el-input-number v-model="fill.comment_users" :min="0" /></el-form-item>
          <el-form-item label="组件点击"><el-input-number v-model="fill.component_clicks" :min="0" /></el-form-item>
          <el-form-item label="投流费用"><el-input-number v-model="fill.ad_spend" :min="0" :precision="2" /></el-form-item>
          <el-form-item label="留资人数"><el-input-number v-model="fill.full_scene_leads" :min="0" /></el-form-item>
          <el-form-item label="单客成本"><el-input-number v-model="fill.cost_per_lead" :min="0" :precision="2" /></el-form-item>
          <el-button type="primary" @click="doFill">提交回填</el-button>
        </el-form>
      </div>

      <!-- 抽屉内的花费登记子对话框 -->
      <el-dialog v-model="spendDialog" title="登记花费" width="460px">
        <el-form :model="spForm" label-width="90px">
          <el-form-item label="平台"><el-select v-model="spForm.platform" style="width: 100%"><el-option v-for="p in PLATFORM_OPTIONS" :key="p" :label="plat(p)" :value="p" /></el-select></el-form-item>
          <el-form-item label="应付金额" required><el-input-number v-model="spForm.receivable_amount" :min="0.01" :precision="2" style="width: 100%" /></el-form-item>
          <el-form-item label="实付金额"><el-input-number v-model="spForm.paid_amount" :min="0" :precision="2" style="width: 100%" /></el-form-item>
          <el-form-item label="渠道"><el-input v-model="spForm.channel" placeholder="千川 / ADQ / 其他" /></el-form-item>
        </el-form>
        <template #footer>
          <el-button @click="spendDialog = false">取消</el-button>
          <el-button type="primary" @click="saveSpend">保存</el-button>
        </template>
      </el-dialog>
    </el-drawer>

    <!-- 编辑场次抽屉 -->
    <el-drawer v-model="editDrawer" title="编辑场次" size="640px" direction="rtl" destroy-on-close>
      <el-form :model="editForm" label-width="110px">
        <el-form-item label="主题"><el-input v-model="editForm.campaign_title" placeholder="每场主题可手工录入" /></el-form-item>
        <el-form-item label="平台">
          <el-select v-model="editForm.platforms" multiple :multiple-limit="5" placeholder="选择平台（可多选）" style="width: 100%" @change="onPlatformsChange">
            <el-option v-for="p in PLATFORM_OPTIONS" :key="p" :label="plat(p)" :value="p" />
          </el-select>
          <div class="form-tip">只维护本场次的平台集合，不自动生成分场；联播分场请点下方「＋ 联播分场」</div>
        </el-form-item>
        <el-form-item label="主播" required>
          <el-select v-model="editForm.anchor_id" style="width: 100%"><el-option v-for="a in anchorOpts" :key="a.anchor_id" :label="a.anchor_name" :value="a.anchor_id" /></el-select>
        </el-form-item>
        <el-form-item label="日期"><el-input :model-value="editDate" placeholder="--" disabled /></el-form-item>
        <el-form-item label="计划开始时间" required><el-time-picker v-model="editForm.session_start_at" format="HH:mm" value-format="HH:mm" placeholder="选择时间" style="width: 100%" :clearable="false" /></el-form-item>
        <el-form-item label="计划结束时间" required><el-time-picker v-model="editForm.session_end_at" format="HH:mm" value-format="HH:mm" placeholder="选择时间" style="width: 100%" :clearable="false" /></el-form-item>
        <el-form-item label="实际开始时间">
          <el-time-picker v-model="editForm.actual_start_at" format="HH:mm" value-format="HH:mm" placeholder="实际开播时间" style="width: 100%" :disabled="editForm.timesLocked" @change="recalcMainDur" />
        </el-form-item>
        <el-form-item label="实际结束时间">
          <el-time-picker v-model="editForm.actual_end_at" format="HH:mm" value-format="HH:mm" placeholder="实际下播时间" style="width: 100%" :disabled="editForm.timesLocked" @change="recalcMainDur" />
        </el-form-item>
        <el-form-item label="直播时长">
          <el-input :model-value="durText(editForm.live_duration_min)" disabled placeholder="实际结束-实际开始自动计算" />
        </el-form-item>

        <el-divider />
        <div class="sub-session-head">
          <span class="sub-session-title">联播分场</span>
          <el-button size="small" plain type="primary" :disabled="editForm.children.length >= 5" @click="addChild">＋ 联播分场（{{ editForm.children.length }}/5）</el-button>
          <div class="form-tip">最多分成 5 个场次；子场次主题/计划开始/计划结束跟随主场次；最早实际开始不早于主场实际开始，最晚实际结束不晚于主场实际结束，子场次直播时长合计必须等于主直播时长。</div>
        </div>
        <div v-for="(ch, idx) in editForm.children" :key="ch._k" class="child-row" style="border:1px solid #ebeef5;border-radius:4px;padding:12px;margin-bottom:12px">
          <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:8px">
            <b>分场 {{ idx + 1 }}</b>
            <el-button size="small" type="danger" plain @click="removeChild(idx)">移除</el-button>
          </div>
          <el-form-item label="主播"><el-select v-model="ch.anchor_id" clearable style="width: 100%"><el-option v-for="a in anchorOpts" :key="a.anchor_id" :label="a.anchor_name" :value="a.anchor_id" /></el-select></el-form-item>
          <el-form-item label="平台" required>
            <el-select v-model="ch.platforms" multiple :multiple-limit="5" placeholder="选择平台（可多选）" style="width: 100%" @change="(v) => onChildPlatform(v, idx)">
              <el-option v-for="p in PLATFORM_OPTIONS" :key="p" :label="plat(p)" :value="p" />
            </el-select>
          </el-form-item>
          <el-form-item label="实际开始时间"><el-time-picker v-model="ch.actual_start_at" format="HH:mm" value-format="HH:mm" placeholder="实际开播" style="width: 100%" @change="recalcChildDur(idx)" /></el-form-item>
          <el-form-item label="实际结束时间"><el-time-picker v-model="ch.actual_end_at" format="HH:mm" value-format="HH:mm" placeholder="实际下播" style="width: 100%" @change="recalcChildDur(idx)" /></el-form-item>
          <el-form-item label="直播时长"><el-input :model-value="durText(ch.live_duration_min)" disabled placeholder="自动计算" /></el-form-item>
        </div>
      </el-form>
      <template #footer>
        <el-button @click="editDrawer = false">取消</el-button>
        <el-button type="primary" :loading="editSaving" @click="saveEdit">保存</el-button>
      </template>
    </el-drawer>
  </div>
</template>

<script setup>
import { ref, onMounted, computed } from 'vue';
import { useRoute } from 'vue-router';
import PageHeader from '../../components/PageHeader.vue';
import RowMore from '../../components/RowMore.vue';
import { useAuthStore } from '../../stores/auth';
import { listSessions, getSession, updateSession, sessionStatus, sessionFill, createSpend, metaPlatforms, optionsAnchors } from '../../api';
import { STATUS_LABEL, STATUS_TYPE, statusByTime, loc } from '../../utils/live';
import { plat, PLATFORM_OPTIONS, sessionStatus as sessionStatusLabel, leadStatus, spendStatus } from '../../utils/plat';
import { ElMessage, ElMessageBox } from 'element-plus';

const route = useRoute();
const auth = useAuthStore();
const canWrite = computed(() => auth.roleCodes.some((r) => ['SUPER_ADMIN', 'OP_MANAGER', 'OPERATOR'].includes(r)));
const canManager = computed(() => auth.roleCodes.some((r) => ['SUPER_ADMIN', 'OP_MANAGER'].includes(r)));
const q = ref({ campaign: route.query.campaign || '', date: route.query.date || '', platforms: [], anchor_ids: [], statuses: [], timeField: '', missing: false });
const range = ref(null);
const list = ref([]);
const total = ref(0);
const page = ref(1);
const seq = (i) => (page.value - 1) * size + i + 1;
const size = 20;
const platforms = ref([]);

// 详情抽屉相关
const detailDrawer = ref(false);
const currentId = ref(null);
const s = ref({});
const fill = ref({ watch_count: undefined, viewer_count: undefined, add_fans: undefined, peak_online: undefined, comment_count: undefined, interact_count: undefined, comment_users: undefined, component_clicks: undefined, ad_spend: undefined, full_scene_leads: undefined, cost_per_lead: undefined });
const spendDialog = ref(false);
const spForm = ref({ platform: 'DOUYIN', receivable_amount: undefined, paid_amount: undefined, channel: '' });

// 编辑抽屉相关
const editDrawer = ref(false);
const editId = ref(null);
const editDate = ref('');
const editForm = ref({ campaign_title: '', platforms: [], anchor_id: null, session_start_at: null, session_end_at: null, actual_start_at: null, actual_end_at: null, live_duration_min: null, timesLocked: false, children: [], version: undefined });
const editSaving = ref(false);
const anchorOpts = ref([]);

// 工具：完整时间戳 → 仅日期 / 仅 HH:mm
function dateOnly(d) {
  if (!d) return '--';
  const dt = new Date(d);
  if (Number.isNaN(dt.getTime())) return String(d).slice(0, 10);
  return `${dt.getFullYear()}-${String(dt.getMonth() + 1).padStart(2, '0')}-${String(dt.getDate()).padStart(2, '0')}`;
}
function hm(d) {
  if (!d) return '--';
  const dt = new Date(d);
  if (Number.isNaN(dt.getTime())) return String(d).slice(0, 16).replace('T', ' ').slice(-5);
  return `${String(dt.getHours()).padStart(2, '0')}:${String(dt.getMinutes()).padStart(2, '0')}`;
}
const toFull = (d, h) => (h && d ? `${dateOnly(d)}T${h}:00` : null);
const durText = (m) => (m == null ? '--' : `${m} 分钟`);
// 平台列：主场次/子场次各自展示自己的平台选值，互不合并
function rowPlatforms(row) {
  return Array.isArray(row.platforms) && row.platforms.length ? row.platforms : (row.platform ? [row.platform] : []);
}

function goDetail(row) {
  currentId.value = row.id;
  detailDrawer.value = true;
  loadDetail();
}

// 行操作折叠：主=详情；其余(编辑/下播/取消)收进「更多」
function rowMoreItems(row) {
  const items = [];
  if (canWrite.value && !['ENDED', 'CANCELLED'].includes(row.status)) items.push({ key: 'edit', label: '编辑' });
  if (canWrite.value && row.status === 'LIVE') items.push({ key: 'stop', label: '下播' });
  if (canWrite.value && ['DRAFT', 'LIVE'].includes(row.status)) items.push({ key: 'cancel', label: '取消', danger: true });
  return items;
}
function onMoreCmd(row, k) {
  if (k === 'edit') openEdit(row);
  else if (k === 'stop') transition(row, 'STOP');
  else if (k === 'cancel') transition(row, 'CANCEL');
}

async function load() {
  const d = await listSessions({
    keyword: q.value.campaign || undefined,
    platforms: q.value.platforms && q.value.platforms.length ? q.value.platforms.join(',') : undefined,
    anchor_ids: q.value.anchor_ids && q.value.anchor_ids.length ? q.value.anchor_ids.join(',') : undefined,
    statuses: q.value.statuses && q.value.statuses.length ? q.value.statuses.join(',') : undefined,
    timeField: q.value.timeField || undefined,
    date: q.value.date || undefined,
    dateFrom: range.value && range.value[0], dateTo: range.value && range.value[1],
    page: page.value, size,
  });
  list.value = d.list; total.value = d.total;
}

async function loadDetail() {
  s.value = await getSession(currentId.value);
}
async function doFill() {
  await sessionFill(currentId.value, { filled_fields: { ...fill.value }, version: s.value.version });
  ElMessage.success('回填成功');
  loadDetail();
}
function openSpend() { spendDialog.value = true; }
async function saveSpend() {
  await createSpend({ ...spForm.value, campaign_id: s.value.campaign_id, session_id: Number(currentId.value) });
  ElMessage.success('已登记');
  spendDialog.value = false;
  loadDetail();
}

async function transition(row, action) {
  let reason = null;
  if (action === 'CANCEL') {
    try {
      const { value } = await ElMessageBox.prompt('取消原因', '确认取消', { inputPlaceholder: '原因（建议填写）' });
      reason = value || null;
    } catch {
      return; // 用户关闭/取消弹窗：不执行取消
    }
  }
  await sessionStatus(row.id, { action, version: row.version, reason });
  ElMessage.success('状态已更新');
  load();
}

// 编辑：主场次(含其子场次) 或 子场次(定位到其主场次编辑)
function openEdit(row) {
  let main = row;
  if (row.parent_id) {
    main = list.value.find((r) => r.id === row.parent_id) || row;
  }
  editId.value = main.id;
  editDate.value = dateOnly(main.start_at);
  const children = (main.children || []).map((c, i) => ({
    _k: `c-${i}-${Date.now()}-${i}`, id: c.id, anchor_id: c.anchor_id,
    platforms: Array.isArray(c.platforms) && c.platforms.length ? [...c.platforms] : (c.platform ? [c.platform] : []),
    actual_start_at: c.actual_start_at ? hm(c.actual_start_at) : null,
    actual_end_at: c.actual_end_at ? hm(c.actual_end_at) : null,
    live_duration_min: c.live_duration_min != null ? Number(c.live_duration_min) : null,
  }));
  // 主平台已抓回实际时间 → 实际时间/时长 灰置不可改
  const timesLocked = !!(main.actual_start_at && main.actual_end_at);
  editForm.value = {
    campaign_title: main.campaign_title || '',
    _mainPlat: main.platform,
    platforms: [...new Set((Array.isArray(main.platforms) && main.platforms.length ? main.platforms : [main.platform]))],
    anchor_id: main.anchor_id,
    session_start_at: hm(main.start_at),
    session_end_at: hm(main.end_at),
    actual_start_at: main.actual_start_at ? hm(main.actual_start_at) : null,
    actual_end_at: main.actual_end_at ? hm(main.actual_end_at) : null,
    live_duration_min: main.live_duration_min != null ? Number(main.live_duration_min) : null,
    timesLocked,
    children,
    version: main.version,
  };
  getSession(main.id).then((d) => {
    if (d && d.campaign_title) editForm.value.campaign_title = d.campaign_title;
  });
  editDrawer.value = true;
}

// 平台多选：主场次/子场次各自独立选值，互不伴随、互不合并
function onPlatformsChange(vals) {
  // 仅主场次自己维护，不做任何子场次关联
  editForm.value.platforms = [...new Set(vals)];
}
function onChildPlatform(v, idx) {
  // 子场次各自独立选值，不影响主场次平台集合
  editForm.value.children[idx].platforms = [...new Set(v)];
}
function addChild() {
  if (editForm.value.children.length >= 5) { ElMessage.warning('最多分成 5 个场次'); return; }
  editForm.value.children.push({ _k: `c-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`, id: null, anchor_id: null, platforms: [], actual_start_at: null, actual_end_at: null, live_duration_min: null });
}
function removeChild(idx) {
  editForm.value.children.splice(idx, 1);
}
// 时长自动计算（分钟）
function calcDur(a, b) {
  if (!a || !b) return null;
  const [ah, am] = a.split(':').map(Number);
  const [bh, bm] = b.split(':').map(Number);
  const diff = (bh * 60 + bm) - (ah * 60 + am);
  return diff >= 0 ? diff : null;
}
function recalcMainDur() {
  editForm.value.live_duration_min = calcDur(editForm.value.actual_start_at, editForm.value.actual_end_at);
}
function recalcChildDur(idx) {
  const ch = editForm.value.children[idx];
  ch.live_duration_min = calcDur(ch.actual_start_at, ch.actual_end_at);
}

async function saveEdit() {
  // 校验：子场次实际时间须落在主场次实际时间窗内，且总时长 = 主场次直播时长
  const d = editDate.value;
  const mainStart = editForm.value.actual_start_at;
  const mainEnd = editForm.value.actual_end_at;
  const mainDur = editForm.value.live_duration_min != null ? Number(editForm.value.live_duration_min) : null;
  const children = editForm.value.children.filter((c) => c.platforms && c.platforms.length);
  for (const ch of children) {
    const chName = ch.platforms.map((p) => plat(p)).join('/');
    if (ch.actual_start_at && mainStart && ch.actual_start_at < mainStart) {
      ElMessage.warning(`分场「${chName}」实际开始时间不能早于主场次实际开始时间 ${mainStart}`);
      return;
    }
    if (ch.actual_end_at && mainEnd && ch.actual_end_at > mainEnd) {
      ElMessage.warning(`分场「${chName}」实际结束时间不能晚于主场次实际结束时间 ${mainEnd}`);
      return;
    }
  }
  const childDur = children.reduce((a, c) => a + (c.live_duration_min || 0), 0);
  if (children.length && mainDur != null && childDur !== mainDur) {
    ElMessage.warning(`子场次直播时长合计 ${childDur} 分钟，必须等于主场次直播时长 ${mainDur} 分钟`);
    return;
  }
  editSaving.value = true;
  try {
    const payload = {
      version: editForm.value.version,
      anchor_id: editForm.value.anchor_id || undefined,
      session_start_at: toFull(d, editForm.value.session_start_at),
      session_end_at: toFull(d, editForm.value.session_end_at),
      live_duration_min: editForm.value.live_duration_min || undefined,
      platforms: editForm.value.platforms.length ? [...new Set(editForm.value.platforms)] : undefined,
      children: children.map((c) => ({
        id: c.id || undefined, platforms: [...new Set(c.platforms)],
        anchor_id: c.anchor_id || undefined,
        actual_start_at: c.actual_start_at ? toFull(d, c.actual_start_at) : undefined,
        actual_end_at: c.actual_end_at ? toFull(d, c.actual_end_at) : undefined,
        live_duration_min: c.live_duration_min || undefined,
      })),
    };
    if (editForm.value.campaign_title) payload.topic = editForm.value.campaign_title;
    if (!editForm.value.timesLocked) {
      payload.actual_start_at = toFull(d, editForm.value.actual_start_at);
      payload.actual_end_at = toFull(d, editForm.value.actual_end_at);
    }
    await updateSession(editId.value, payload);
    ElMessage.success('已保存');
    editDrawer.value = false;
    load();
  } finally { editSaving.value = false; }
}

onMounted(async () => {
  load();
  platforms.value = (await metaPlatforms()).platforms;
  try { anchorOpts.value = (await optionsAnchors()).list || []; } catch {}
});
</script>

<style scoped>
.form-tip { font-size: 12px; color: var(--ink-3, #909399); line-height: 1.5; margin-top: 4px; }
.sub-session-head { display: flex; align-items: center; gap: 12px; margin-bottom: 10px; }
.sub-session-title { font-weight: 600; }
</style>