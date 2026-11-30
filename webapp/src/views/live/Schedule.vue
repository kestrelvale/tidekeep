<template>
  <div>
    <PageHeader :title="'排班日历（' + viewModeLabel + ')'">
        <template #actions>
          <el-button v-if="canWrite" type="primary" @click="openDialog()">新增排班</el-button>
        </template>
        <template #toolbar>
          <el-radio-group v-model="viewMode" @change="onViewChange" style="margin-right: 8px">
            <el-radio-button value="week">周视图</el-radio-button>
            <el-radio-button value="month">月视图</el-radio-button>
            <el-radio-button value="range">时间段</el-radio-button>
          </el-radio-group>
          <el-button-group style="margin-right: 8px">
            <el-button @click="shiftPeriod(-1)"><el-icon><ArrowLeft /></el-icon></el-button>
            <el-button @click="goToday">今天</el-button>
            <el-button @click="shiftPeriod(1)"><el-icon><ArrowRight /></el-icon></el-button>
          </el-button-group>
          <span class="period-label">{{ periodLabel }}</span>
          <el-date-picker v-if="viewMode !== 'range'" v-model="weekDate" type="date" value-format="YYYY-MM-DD" @change="load" style="margin-left: 8px" />
          <el-date-picker v-else v-model="range" type="datetimerange" value-format="YYYY-MM-DD HH:mm:ss"
            range-separator="至" start-placeholder="开始日期时间" end-placeholder="结束日期时间"
            :default-time="[new Date(2000, 0, 1, 0, 0, 0), new Date(2000, 0, 1, 23, 59, 59)]"
            @change="onRangeChange" style="margin-left: 8px; width: 380px" />
          <el-select v-model="q.anchor_ids" multiple collapse-tags placeholder="主播（多选）" clearable style="width: var(--ctl-md)" @change="load">
            <el-option v-for="a in anchors" :key="a.anchor_id" :label="a.anchor_name" :value="a.anchor_id" />
          </el-select>
          <el-button type="primary" @click="load">查询</el-button>
          <div style="flex: 1"></div>
          <el-button v-if="canWrite" type="primary" @click="downloadTemplate">下载导入模板</el-button>
          <el-button v-if="canWrite" type="primary" plain @click="doExport">导出排班</el-button>
          <el-button type="success" plain :loading="posterGenerating" @click="exportPoster"><el-icon><Picture /></el-icon>导出排班长图</el-button>
          <el-button v-if="canWrite" type="primary" @click="openImport">导入排班</el-button>
          <el-button v-if="canWrite" type="primary" @click="backfill">按排班回填获客主播</el-button>
        </template>
      </PageHeader>
      <div class="page-card">
      <!-- 周视图日历：7列 = 周一~周日 -->
      <div v-if="viewMode === 'week' && weekDays.length" class="week-grid">
        <div v-for="(day, idx) in weekDays" :key="day.date" class="week-col" :class="{ 'is-today': day.isToday, 'is-weekend': idx >= 5 }">
          <div class="week-col-head">
            <div class="week-day-label">{{ day.weekLabel }}</div>
            <div class="week-date" :class="{ 'is-today-num': day.isToday }">{{ day.md }}</div>
          </div>
          <div class="week-col-body">
            <div v-for="row in (daySlots[day.date] || [])" :key="row.id" class="slot-card" @click="openDialog(row)">
              <div class="slot-time">{{ hm(row.start_at) }} - {{ hm(row.end_at) }}</div>
              <div class="slot-anchor">{{ row.anchor_name || '--' }}</div>
              <div class="slot-platforms">
                <el-tag v-for="(p, i) in (row.platforms && row.platforms.length ? row.platforms : [row.platform])" :key="i" size="small" effect="plain" style="margin-right: 2px">{{ platName(p) }}</el-tag>
              </div>
              <div v-if="row.venue" class="slot-venue" :title="row.venue">{{ row.venue }}</div>
              <div v-if="row.remark" class="slot-remark" :title="row.remark">{{ row.remark }}</div>
              <div class="slot-ops" @click.stop>
                <el-button v-if="canWrite" size="small" link type="primary" @click="openDialog(row)">编辑</el-button>
                <el-popconfirm title="确认删除该排班？" @confirm="del(row)">
                  <template #reference><el-button v-if="canWrite" size="small" link type="danger">删除</el-button></template>
                </el-popconfirm>
              </div>
            </div>
            <div v-if="!(daySlots[day.date] || []).length" class="slot-empty">—</div>
          </div>
        </div>
      </div>
      <!-- 时间段视图：任选日期范围 + 时间范围，按周分行、一行 7 天 -->
      <div v-if="viewMode === 'range' && rangeWeeks.length" class="range-weeks">
        <div v-for="(week, wi) in rangeWeeks" :key="wi" class="week-grid range-week">
          <div v-for="(day, di) in week" :key="di" class="week-col"
            :class="{ 'is-today': day && day.isToday, 'is-weekend': day && day.isWeekend, 'is-empty-day': !day }">
            <template v-if="day">
              <div class="week-col-head">
                <div class="week-day-label">{{ day.weekLabel }}</div>
                <div class="week-date" :class="{ 'is-today-num': day.isToday }">{{ day.md }}</div>
              </div>
              <div class="week-col-body">
                <div v-for="row in (daySlots[day.date] || [])" :key="row.id" class="slot-card" @click="openDialog(row)">
                  <div class="slot-time">{{ hm(row.start_at) }} - {{ hm(row.end_at) }}</div>
                  <div class="slot-anchor">{{ row.anchor_name || '--' }}</div>
                  <div class="slot-platforms">
                    <el-tag v-for="(p, i) in (row.platforms && row.platforms.length ? row.platforms : [row.platform])" :key="i" size="small" effect="plain" style="margin-right: 2px">{{ platName(p) }}</el-tag>
                  </div>
                  <div v-if="row.venue" class="slot-venue" :title="row.venue">{{ row.venue }}</div>
                  <div v-if="row.remark" class="slot-remark" :title="row.remark">{{ row.remark }}</div>
                  <div class="slot-ops" @click.stop>
                    <el-button v-if="canWrite" size="small" link type="primary" @click="openDialog(row)">编辑</el-button>
                    <el-popconfirm title="确认删除该排班？" @confirm="del(row)">
                      <template #reference><el-button v-if="canWrite" size="small" link type="danger">删除</el-button></template>
                    </el-popconfirm>
                  </div>
                </div>
                <div v-if="!(daySlots[day.date] || []).length" class="slot-empty">—</div>
              </div>
            </template>
          </div>
        </div>
      </div>
      <!-- 月视图日历：周行 x 7列，含月首尾补白 -->
      <div v-if="viewMode === 'month' && monthDays.length" class="month-grid">
        <div class="month-head">
          <div v-for="d in ['周一','周二','周三','周四','周五','周六','周日']" :key="d" class="month-head-cell">{{ d }}</div>
        </div>
        <div v-for="(week, wi) in monthDays" :key="wi" class="month-row">
          <div v-for="(day, di) in week" :key="day.date" class="month-cell" :class="{ 'is-other-month': !day.inMonth, 'is-today': day.isToday, 'is-weekend': di >= 5 }">
            <div class="month-cell-date" :class="{ 'is-today-num': day.isToday }">{{ day.dayNum }}</div>
            <div class="month-cell-body">
              <div v-for="row in (daySlots[day.date] || [])" :key="row.id" class="slot-card-mini" @click="openDialog(row)">
                <div class="slot-time">{{ hm(row.start_at) }}-{{ hm(row.end_at) }}</div>
                <div class="slot-anchor">{{ row.anchor_name || '--' }}</div>
                <div class="slot-platforms">
                  <el-tag v-for="(p, i) in (row.platforms && row.platforms.length ? row.platforms : [row.platform])" :key="i" size="small" effect="plain" style="margin-right: 2px">{{ platName(p) }}</el-tag>
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>
      <el-empty v-if="(viewMode === 'week' && !weekDays.length) || (viewMode === 'month' && !monthDays.length) || (viewMode === 'range' && !rangeDays.length)" :description="viewMode === 'range' ? '请选择时间段查看排班' : '请选择日期查看排班'" :image-size="70" />
      </div>

    <!-- 新增/编辑排班 -->
    <el-drawer v-model="dialog" :title="editId ? '编辑排班' : '新增排班'" size="520px" direction="rtl" destroy-on-close>
      <el-form ref="formRef" :model="form" :rules="rules" label-width="110px">
        <el-form-item label="日期" prop="schedule_date"><el-date-picker v-model="form.schedule_date" type="date" value-format="YYYY-MM-DD" style="width: 100%" /></el-form-item>
        <el-form-item label="计划开始时间" prop="start_at"><el-time-picker v-model="form.start_at" format="HH:mm" value-format="HH:mm" placeholder="选择开始时间" style="width: 100%" :clearable="false" /></el-form-item>
        <el-form-item label="计划结束时间" prop="end_at"><el-time-picker v-model="form.end_at" format="HH:mm" value-format="HH:mm" placeholder="选择结束时间" style="width: 100%" :clearable="false" /></el-form-item>
        <el-form-item label="平台" prop="platforms">
          <el-select v-model="form.platforms" multiple collapse-tags placeholder="选择平台（可多选，多平台=同一场次同时直播）" style="width: 100%">
            <el-option v-for="p in ['DOUYIN','SHIPINHAO','XIAOHONGSHU']" :key="p" :label="platName(p)" :value="p" />
          </el-select>
        </el-form-item>
        <el-form-item label="主播" prop="anchor_id">
          <el-select v-model="form.anchor_id" style="width: 100%"><el-option v-for="a in anchors" :key="a.anchor_id" :label="a.anchor_name" :value="a.anchor_id" /></el-select>
        </el-form-item>
        <el-form-item label="主题" prop="topic"><el-input v-model="form.topic" placeholder="选填，留空自动按「排班 日期 时间 主播」命名" /></el-form-item>
        <el-form-item label="开播地点"><el-input v-model="form.venue" placeholder="如：拾潮演示项目美学生活展厅" /></el-form-item>
        <el-form-item label="备注"><el-input v-model="form.remark" type="textarea" :rows="2" /></el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="dialog = false">取消</el-button>
        <el-button type="primary" :loading="saving" @click="save">保存</el-button>
      </template>
    </el-drawer>

    <!-- 导入排班 -->
    <el-dialog v-model="importDialog" title="导入排班" width="560px">
      <el-alert type="info" :closable="false" title="支持直接上传下载的 .xlsx 模板或 CSV（列：日期,平台,开始时间,结束时间,主播,开播地点/场景,备注）。平台填 抖音/视频号/双平台/停播；双平台自动拆为抖音+视频号两条；可填「抖音+视频号」等写法。" style="margin-bottom: 12px" />
      <el-radio-group v-model="importMode" style="margin-bottom: 12px">
        <el-radio-button value="append">追加</el-radio-button>
        <el-radio-button value="overwrite">覆盖（先清空现有排班再导入）</el-radio-button>
      </el-radio-group>
      <el-upload drag :auto-upload="false" :limit="1" accept=".xlsx,.xls,.csv,.txt,text/csv" :on-change="onFileChange" :on-remove="onFileRemove">
        <el-icon><UploadFilled /></el-icon>
        <div class="el-upload__text">将 xlsx/CSV 拖到此处，或<em>点击选择文件</em></div>
      </el-upload>
      <template #footer>
        <el-button @click="importDialog = false">取消</el-button>
        <el-button type="primary" :loading="importing" :disabled="!importFile" @click="doImport">开始导入</el-button>
      </template>
    </el-dialog>

    <!-- 排班长图预览与下载弹窗 -->
    <el-dialog v-model="posterDialog" :title="posterDialogTitle" width="860px" top="4vh" destroy-on-close>
      <div style="text-align: center; max-height: 65vh; overflow-y: auto; background: #0F172A; padding: 16px; border-radius: 6px;">
        <img :src="posterImgUrl" alt="排班长图" style="max-width: 100%; border-radius: 4px; box-shadow: 0 4px 12px rgba(0,0,0,0.3);" />
      </div>
      <template #footer>
        <div style="display: flex; justify-content: space-between; align-items: center">
          <span style="font-size: 13px; color: var(--ink-3)">点击「一键复制图片」后可在微信中按 Ctrl+V 直接发送；或点击「下载文件」保存到本地</span>
          <div style="display: flex; gap: 8px">
            <el-button @click="posterDialog = false">关闭</el-button>
            <el-button type="success" :loading="copying" @click="copyPosterToClipboard">
              <el-icon><DocumentCopy /></el-icon>一键复制图片
            </el-button>
            <el-button type="primary" @click="downloadPosterAgain">
              <el-icon><Download /></el-icon>下载文件
            </el-button>
          </div>
        </div>
      </template>
    </el-dialog>
  </div>
</template>

<script setup>
import { ref, onMounted, computed } from 'vue';
import { UploadFilled, ArrowLeft, ArrowRight, Picture, DocumentCopy, Download } from '@element-plus/icons-vue';
import PageHeader from '../../components/PageHeader.vue';
import { useAuthStore } from '../../stores/auth';
import { fmtDateTime } from '../../utils/datetime';
import { listSchedules, createSchedule, updateSchedule, deleteSchedule, optionsAnchors, backfillHostAnchor, importSchedules, exportSchedules, schedulesTemplate } from '../../api';
import { generateWeekPoster, generateMonthPoster, downloadCanvasImage } from '../../utils/schedulePoster';
import { ElMessage, ElMessageBox } from 'element-plus';

const auth = useAuthStore();
const canWrite = computed(() => auth.roleCodes.some((r) => ['SUPER_ADMIN', 'OP_MANAGER', 'OPERATOR'].includes(r)));
const viewMode = ref('week');
const weekDate = ref(new Date().toISOString().slice(0, 10));
// 时间段视图：任选起止日期+时间（默认今天 00:00 ~ 6 天后 23:59）
const range = ref(defaultRange());
const VIEW_LABELS = { week: '周视图', month: '月视图', range: '时间段' };
const viewModeLabel = computed(() => VIEW_LABELS[viewMode.value] || '周视图');
const q = ref({ anchor_ids: [] });
const daySlots = ref({}); // { 'YYYY-MM-DD': [slot, ...] }
const anchors = ref([]);
// 周视图：根据所选日期计算所在周的周一~周日（中国习惯：周一起始）
const WEEK_LABELS = ['一', '二', '三', '四', '五', '六', '日'];
const weekDays = computed(() => {
  if (!weekDate.value) return [];
  const d = new Date(weekDate.value + 'T00:00:00');
  if (Number.isNaN(d.getTime())) return [];
  const day = d.getDay(); // 0=周日, 1=周一 ...
  const mondayOffset = day === 0 ? -6 : 1 - day;
  const monday = new Date(d);
  monday.setDate(d.getDate() + mondayOffset);
  const today = new Date().toISOString().slice(0, 10);
  const days = [];
  for (let i = 0; i < 7; i++) {
    const dt = new Date(monday);
    dt.setDate(monday.getDate() + i);
    const dateStr = `${dt.getFullYear()}-${String(dt.getMonth() + 1).padStart(2, '0')}-${String(dt.getDate()).padStart(2, '0')}`;
    days.push({
      date: dateStr,
      md: `${dt.getMonth() + 1}/${dt.getDate()}`,
      weekLabel: '周' + WEEK_LABELS[i],
      isToday: dateStr === today,
    });
  }
  return days;
});
// 时间段视图：起止日期之间逐天展开（最多 62 天），并按选中的时间范围在服务端筛选
function fmtDate(x) {
  return `${x.getFullYear()}-${String(x.getMonth() + 1).padStart(2, '0')}-${String(x.getDate()).padStart(2, '0')}`;
}
function defaultRange() {
  const s = new Date();
  const e = new Date(); e.setDate(e.getDate() + 6);
  return [`${fmtDate(s)} 00:00:00`, `${fmtDate(e)} 23:59:59`];
}
const rangeDays = computed(() => {
  if (!range.value || !range.value[0] || !range.value[1]) return [];
  const s = new Date(String(range.value[0]).replace(' ', 'T'));
  const e = new Date(String(range.value[1]).replace(' ', 'T'));
  if (Number.isNaN(s.getTime()) || Number.isNaN(e.getTime())) return [];
  const today = new Date().toISOString().slice(0, 10);
  const days = [];
  const cur = new Date(s.getFullYear(), s.getMonth(), s.getDate());
  const last = new Date(e.getFullYear(), e.getMonth(), e.getDate());
  while (cur <= last && days.length < 62) {
    const dateStr = fmtDate(cur);
    days.push({
      date: dateStr,
      md: `${cur.getMonth() + 1}/${cur.getDate()}`,
      weekLabel: '周' + WEEK_LABELS[(cur.getDay() + 6) % 7],
      isToday: dateStr === today,
      isWeekend: cur.getDay() === 0 || cur.getDay() === 6,
    });
    cur.setDate(cur.getDate() + 1);
  }
  return days;
});
// 时间段视图按自然周分行（周一起），每行 7 列，首尾不足的格子留空以保持对齐
const rangeWeeks = computed(() => {
  const days = rangeDays.value;
  if (!days.length) return [];
  const weeks = [];
  let cur = [];
  const first = new Date(days[0].date + 'T00:00:00');
  const offset = (first.getDay() + 6) % 7;
  for (let i = 0; i < offset; i++) cur.push(null);
  for (const d of days) {
    cur.push(d);
    if (cur.length === 7) { weeks.push(cur); cur = []; }
  }
  if (cur.length) {
    while (cur.length < 7) cur.push(null);
    weeks.push(cur);
  }
  return weeks;
});
// 月视图：按周分行，含月首尾补白
const monthDays = computed(() => {
  if (!weekDate.value) return [];
  const d = new Date(weekDate.value + 'T00:00:00');
  if (Number.isNaN(d.getTime())) return [];
  const year = d.getFullYear();
  const month = d.getMonth();
  const first = new Date(year, month, 1);
  const last = new Date(year, month + 1, 0);
  const today = new Date().toISOString().slice(0, 10);
  const fmt = (x) => `${x.getFullYear()}-${String(x.getMonth() + 1).padStart(2, '0')}-${String(x.getDate()).padStart(2, '0')}`;
  // 从本月1号所在周的周一开始
  const firstDay = first.getDay();
  const leadOffset = firstDay === 0 ? -6 : 1 - firstDay;
  const start = new Date(first);
  start.setDate(first.getDate() + leadOffset);
  const weeks = [];
  let dt = new Date(start);
  while (dt <= last || weeks.length < 6) {
    const week = [];
    for (let i = 0; i < 7; i++) {
      const ds = fmt(dt);
      week.push({
        date: ds,
        dayNum: dt.getDate(),
        inMonth: dt.getMonth() === month,
        isToday: ds === today,
      });
      dt.setDate(dt.getDate() + 1);
    }
    weeks.push(week);
    if (weeks.length >= 6) break;
  }
  return weeks;
});
// 当前周期标签
const periodLabel = computed(() => {
  if (viewMode.value === 'range') {
    if (!range.value || !range.value[0] || !range.value[1]) return '未选择时间段';
    return `${String(range.value[0]).slice(0, 16)} ~ ${String(range.value[1]).slice(0, 16)}`;
  }
  if (!weekDate.value) return '';
  const d = new Date(weekDate.value + 'T00:00:00');
  if (viewMode.value === 'month') {
    return `${d.getFullYear()}年${d.getMonth() + 1}月`;
  }
  const day = d.getDay();
  const mondayOffset = day === 0 ? -6 : 1 - day;
  const monday = new Date(d); monday.setDate(d.getDate() + mondayOffset);
  const sunday = new Date(monday); sunday.setDate(monday.getDate() + 6);
  const fmt = (x) => `${x.getMonth() + 1}/${x.getDate()}`;
  return `${fmt(monday)} - ${fmt(sunday)}`;
});
function shiftPeriod(dir) {
  if (viewMode.value === 'range') {
    if (!range.value || !range.value[0] || !range.value[1]) { range.value = defaultRange(); return load(); }
    const s = new Date(String(range.value[0]).replace(' ', 'T'));
    const e = new Date(String(range.value[1]).replace(' ', 'T'));
    const span = Math.max(1, Math.round((e - s) / 86400000) + 1);
    s.setDate(s.getDate() + dir * span);
    e.setDate(e.getDate() + dir * span);
    range.value = [`${fmtDate(s)} ${String(range.value[0]).slice(11, 16)}:00`, `${fmtDate(e)} ${String(range.value[1]).slice(11, 16)}:00`];
    return load();
  }
  const d = new Date(weekDate.value + 'T00:00:00');
  if (viewMode.value === 'month') {
    d.setMonth(d.getMonth() + dir);
  } else {
    d.setDate(d.getDate() + dir * 7);
  }
  weekDate.value = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
  load();
}
function goToday() {
  if (viewMode.value === 'range') {
    range.value = defaultRange();
  } else {
    weekDate.value = new Date().toISOString().slice(0, 10);
  }
  load();
}
function onViewChange() {
  if (viewMode.value === 'range' && (!range.value || !range.value[0])) range.value = defaultRange();
  load();
}
function onRangeChange() {
  if (!range.value) range.value = defaultRange();
  load();
}
const dialog = ref(false);
const saving = ref(false);
const editId = ref(null);
const form = ref({});
const formRef = ref(null);
// 排班抽屉校验：必填 + 计划结束时间必须晚于计划开始时间
const rules = {
  schedule_date: [{ required: true, message: '请选择日期', trigger: 'change' }],
  start_at: [{ required: true, message: '请选择计划开始时间', trigger: 'change' }],
  end_at: [
    { required: true, message: '请选择计划结束时间', trigger: 'change' },
    { validator: (r, v, cb) => {
        if (v && form.value.start_at && v <= form.value.start_at) cb(new Error('计划结束时间必须晚于计划开始时间'));
        else cb();
      }, trigger: 'change' },
  ],
  platforms: [{ required: true, type: 'array', min: 1, message: '请至少选择一个平台', trigger: 'change' }],
  anchor_id: [{ required: true, message: '请选择主播', trigger: 'change' }],
  topic: [{ required: false, trigger: 'blur' }],
};
const importDialog = ref(false);
const importMode = ref('append');
const importFile = ref(null);
const importing = ref(false);

function platName(p) { return { DOUYIN: '抖音', SHIPINHAO: '视频号', XIAOHONGSHU: '小红书' }[p] || p; }
// 显示本地时间（HH:MM）；后端时间为UTC，需 new Date() 转本地时区
function hm(d) {
  if (!d) return '--';
  const dt = new Date(d);
  if (Number.isNaN(dt.getTime())) return String(d).slice(0, 16).replace('T', ' ');
  return `${String(dt.getHours()).padStart(2, '0')}:${String(dt.getMinutes()).padStart(2, '0')}`;
}

async function load() {
  const params = { view: viewMode.value, anchor_ids: q.value.anchor_ids.length ? q.value.anchor_ids.join(',') : undefined };
  if (viewMode.value === 'range') {
    if (!range.value || !range.value[0] || !range.value[1]) { daySlots.value = {}; return; }
    params.dateFrom = String(range.value[0]).slice(0, 10);
    params.dateTo = String(range.value[1]).slice(0, 10);
    // 时间范围：只保留与所选时段有重叠的排班（服务端按 time 比较）
    params.timeFrom = String(range.value[0]).slice(11, 16);
    params.timeTo = String(range.value[1]).slice(11, 16);
  } else {
    params.date = weekDate.value;
  }
  const d = await listSchedules(params);
  const map = {};
  for (const w of (d.week || [])) {
    const key = String(w.schedule_date || '').slice(0, 10);
    if (key) map[key] = (w.slots || []).slice();
  }
  daySlots.value = map;
}
function openDialog(row) {
  const dtToHm = (d) => {
    if (!d) return null;
    const dt = new Date(d);
    if (Number.isNaN(dt.getTime())) return String(d).slice(11, 16);
    return `${String(dt.getHours()).padStart(2, '0')}:${String(dt.getMinutes()).padStart(2, '0')}`;
  };
  if (row) {
    editId.value = row.id;
    form.value = {
      schedule_date: row.schedule_date,
      start_at: dtToHm(row.start_at),
      end_at: dtToHm(row.end_at),
      platforms: row.platforms && row.platforms.length ? [...row.platforms] : [row.platform],
      anchor_id: row.anchor_id,
      topic: row.topic || row.campaign_title || '',
      venue: row.venue || '',
      remark: row.remark || ''
    };
  } else {
    editId.value = null;
    form.value = {
      schedule_date: (viewMode.value === 'range' && range.value && range.value[0]) ? String(range.value[0]).slice(0, 10) : weekDate.value,
      platforms: ['DOUYIN'],
      start_at: null,
      end_at: null,
      anchor_id: null,
      topic: '',
      venue: '',
      remark: ''
    };
  }
  dialog.value = true;
}
async function save() {
  // 先过前端校验，未通过不提交
  try { await formRef.value.validate(); } catch { return; }
  saving.value = true;
  try {
    // 时间控件只选 HH:mm，需与日期字段组合成完整 datetime 提交
    const toFull = (h) => h ? `${form.value.schedule_date}T${h}:00` : null;
    const payload = { ...form.value, start_at: toFull(form.value.start_at), end_at: toFull(form.value.end_at) };
    if (editId.value) await updateSchedule(editId.value, { ...payload, version: slotVersion(editId.value) });
    else await createSchedule(payload);
    ElMessage.success('已保存');
    dialog.value = false;
    load();
  } finally { saving.value = false; }
}
function slotVersion(id) {
  for (const key of Object.keys(daySlots.value)) {
    const s = (daySlots.value[key] || []).find((x) => String(x.id) === String(id));
    if (s) return s.version != null ? s.version : 0;
  }
  return 0;
}
async function del(row) {
  await deleteSchedule(row.id);
  ElMessage.success('已删除');
  load();
}

// ---- 导出排班长图（周度 / 月度）----
const posterDialog = ref(false);
const posterImgUrl = ref('');
const posterGenerating = ref(false);
const copying = ref(false);
const posterFileName = ref('');
let cachedPosterCanvas = null;

const posterDialogTitle = computed(() => {
  const prefix = viewMode.value === 'week' ? '周度' : (viewMode.value === 'month' ? '月度' : '时间段');
  return `${prefix}排班长图 · ${periodLabel.value || ''}`;
});

async function exportPoster() {
  posterGenerating.value = true;
  try {
    let canvas;
    if (viewMode.value === 'week') {
      canvas = generateWeekPoster({
        title: '拾潮演示项目 · 直播排班表',
        periodRange: periodLabel.value,
        weekDays: weekDays.value,
        daySlots: daySlots.value,
      });
      posterFileName.value = `排班表_周度_${weekDate.value || '当周'}.png`;
    } else if (viewMode.value === 'month') {
      canvas = generateMonthPoster({
        title: '拾潮演示项目 · 月度直播排班表',
        monthLabel: periodLabel.value,
        monthDays: monthDays.value,
        daySlots: daySlots.value,
      });
      posterFileName.value = `排班表_月度_${periodLabel.value || '当月'}.png`;
    } else {
      // 时间段视图：保持周度版式，一行一周（周一起），多周上下堆叠
      if (!rangeWeeks.value.length) throw new Error('请先选择时间段');
      canvas = generateWeekPoster({
        title: '拾潮演示项目 · 直播排班表',
        periodPrefix: '时间段',
        periodRange: periodLabel.value,
        weekRows: rangeWeeks.value,
        daySlots: daySlots.value,
      });
      const d1 = range.value && range.value[0] ? String(range.value[0]).slice(0, 10) : '';
      const d2 = range.value && range.value[1] ? String(range.value[1]).slice(0, 10) : '';
      posterFileName.value = `排班表_时间段_${d1}_${d2}.png`;
    }
    cachedPosterCanvas = canvas;
    posterImgUrl.value = canvas.toDataURL('image/png');
    posterDialog.value = true;
    downloadCanvasImage(canvas, posterFileName.value);
    ElMessage.success('已生成排班长图并启动下载，弹窗中可一键复制图片');
  } catch (e) {
    ElMessage.error(e?.message || '生成排班长图失败');
  } finally {
    posterGenerating.value = false;
  }
}

async function copyPosterToClipboard() {
  if (!cachedPosterCanvas) return;
  copying.value = true;
  try {
    cachedPosterCanvas.toBlob(async (blob) => {
      if (!blob) {
        ElMessage.warning('图片数据生成中，请使用下载文件按钮');
        copying.value = false;
        return;
      }
      try {
        if (navigator.clipboard && window.ClipboardItem) {
          const item = new ClipboardItem({ 'image/png': blob });
          await navigator.clipboard.write([item]);
          ElMessage.success('已复制排班长图！可直接在微信聊天框中按 Ctrl+V 粘贴发送');
        } else {
          downloadCanvasImage(cachedPosterCanvas, posterFileName.value);
          ElMessage.info('当前浏览器不支持直接向系统剪贴板写入图片，已为您自动下载图片文件');
        }
      } catch (err) {
        downloadCanvasImage(cachedPosterCanvas, posterFileName.value);
        ElMessage.info('已为您下载图片文件，可直接将下载好的图片拖入微信窗口发送');
      } finally {
        copying.value = false;
      }
    }, 'image/png');
  } catch (e) {
    copying.value = false;
    ElMessage.error(e?.message || '复制失败');
  }
}

function downloadPosterAgain() {
  if (cachedPosterCanvas) {
    downloadCanvasImage(cachedPosterCanvas, posterFileName.value);
  }
}

// ---- 导入 / 导出 / 模板 ----
function downloadTemplate() {
  schedulesTemplate().then((blob) => {
    triggerDownload(blob, '主播排班导入模板.xlsx');
  }).catch(() => {});
}
function triggerDownload(blob, name) {
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a'); a.href = url; a.download = name; document.body.appendChild(a); a.click();
  URL.revokeObjectURL(url); a.remove();
}
async function doExport() {
  try {
    const blob = await exportSchedules();
    triggerDownload(blob, `排班导出-${weekDate.value}.csv`);
  } catch { /* 拦截器已提示 */ }
}
function openImport() { importDialog.value = true; importFile.value = null; importMode.value = 'append'; }
function onFileChange(file) { importFile.value = file.raw; }
function onFileRemove() { importFile.value = null; }
async function doImport() {
  if (!importFile.value) return ElMessage.warning('请选择文件');
  importing.value = true;
  try {
    const fd = new FormData();
    fd.append('file', importFile.value);
    fd.append('mode', importMode.value);
    const r = await importSchedules(fd);
    const ok = r.imported ?? 0;
    const conf = r.conflicted ?? 0;
    const skip = r.skipped ?? 0;
    // 汇总明细：冲突（重叠）+ 跳过（格式/缺主播等）
    const det = [];
    (r.conflicts || []).forEach((c) => det.push(`第${c.row}行【冲突】${c.date} ${c.platform} ${c.anchor || ''}：${c.reason}`));
    (r.skipped || []).forEach((c) => det.push(`第${c.row}行【跳过】${c.date || ''} ${c.platform || ''}：${c.reason || ''}`));
    const tail = [];
    if (r.anchors_created && r.anchors_created.length) tail.push(`自动新增主播：${r.anchors_created.join('、')}`);
    if (det.length) {
      const title = `导入结果：成功 ${ok} 条 · 冲突 ${conf} 条 · 跳过 ${skip} 条`;
      const body = (det.slice(0, 15).join('\n') + (det.length > 15 ? `\n… 还有 ${det.length - 15} 条` : '') + (tail.length ? '\n' + tail.join('\n') : ''))
        + '\n\n冲突=与本时段重叠未被导入；跳过=格式/缺主播未处理。请修正后重导或到列表改期。';
      ElMessageBox.alert(body, title, { confirmButtonText: '知道了', type: 'warning', customClass: 'import-result-msgbox' });
    } else {
      ElMessage.success(`导入完成：成功 ${ok} 条${tail.length ? '，' + tail.join('，') : ''}。已可编辑/删除调整。`);
    }
    importDialog.value = false;
    load();
  } finally { importing.value = false; }
}
async function backfill() {
  const r = await backfillHostAnchor();
  const msg = `已回填 ${r.updated} 条获客主播；有 ${r.conflicted} 条存在主播时间冲突待处理。`;
  if (r.conflicted > 0) {
    const sample = (r.conflictSample || []).slice(0, 10)
      .map((c) => `#${c.id} ${fmtDateTime(c.leave_time).slice(5)}【${c.anchors.join(' / ')}】`)
      .join('\n');
    ElMessageBox.alert('冲突线索未自动回填，请到【线索台账】逐条点“获客主播-设置”，选择覆盖原主播或双主播获得该客户。\n' + sample, `时间冲突 ${r.conflicted} 条`, { confirmButtonText: '知道了' });
  } else {
    ElMessage.success(msg);
  }
  load();
}
onMounted(async () => { anchors.value = (await optionsAnchors()).list; load(); });
</script>

<style scoped>
.period-label { font-size: 14px; font-weight: 600; color: var(--el-text-color-primary); white-space: nowrap; }
.week-grid {
  display: grid;
  grid-template-columns: repeat(7, 1fr);
  gap: 8px;
  min-height: 420px;
}
/* 时间段视图：按周分行，一行 7 天，上下堆叠 */
.range-weeks { display: flex; flex-direction: column; gap: 10px; }
.range-week { min-height: 300px; }
.range-week .week-col.is-empty-day { background: transparent; border: none; box-shadow: none; }
.week-col {
  display: flex;
  flex-direction: column;
  border: 1px solid var(--el-border-color-lighter);
  border-radius: 6px;
  overflow: hidden;
  background: var(--el-bg-color);
}
.week-col.is-weekend { background: #faf7fc; }
.week-col.is-today { border-color: var(--brand, #0e6e7e); }
.week-col-head {
  padding: 8px 6px;
  text-align: center;
  border-bottom: 1px solid var(--el-border-color-lighter);
  background: #f5f3f8;
}
.week-col.is-today .week-col-head { background: #efeaf6; }
.week-day-label { font-size: 12px; color: var(--el-text-color-secondary); }
.week-date { font-size: 16px; font-weight: 600; margin-top: 2px; }
.week-date.is-today-num { color: var(--brand, #0e6e7e); }
.week-col-body {
  flex: 1;
  padding: 6px;
  overflow-y: auto;
  min-height: 320px;
}
.slot-card {
  border: 1px solid var(--el-border-color-lighter);
  border-radius: 4px;
  padding: 6px 8px;
  margin-bottom: 6px;
  background: #fff;
  cursor: pointer;
  transition: box-shadow .15s;
}
.slot-card:hover { box-shadow: 0 1px 4px rgba(0,0,0,.1); border-color: var(--brand, #0e6e7e); }
.slot-time { font-size: 12px; font-weight: 600; color: var(--el-text-color-primary); }
.slot-anchor { font-size: 13px; margin: 2px 0; }
.slot-platforms { margin: 2px 0; }
.slot-venue { font-size: 11px; color: var(--el-text-color-secondary); margin-top: 2px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.slot-remark { font-size: 11px; color: var(--el-text-color-secondary); margin-top: 1px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.slot-ops { display: flex; gap: 4px; margin-top: 4px; border-top: 1px dashed var(--el-border-color-lighter); padding-top: 4px; }
.slot-empty { text-align: center; color: var(--el-text-color-placeholder); padding: 20px 0; font-size: 18px; }
/* 月视图 */
.month-grid { display: flex; flex-direction: column; border: 1px solid var(--el-border-color-lighter); border-radius: 6px; overflow: hidden; }
.month-head { display: grid; grid-template-columns: repeat(7, 1fr); background: #f5f3f8; border-bottom: 1px solid var(--el-border-color-lighter); }
.month-head-cell { padding: 8px 4px; text-align: center; font-size: 12px; color: var(--el-text-color-secondary); font-weight: 600; }
.month-row { display: grid; grid-template-columns: repeat(7, 1fr); border-bottom: 1px solid var(--el-border-color-lighter); }
.month-row:last-child { border-bottom: none; }
.month-cell { min-height: 100px; border-right: 1px solid var(--el-border-color-lighter); padding: 4px; overflow-y: auto; }
.month-cell:last-child { border-right: none; }
.month-cell.is-other-month { background: #fafafa; }
.month-cell.is-weekend { background: #faf7fc; }
.month-cell.is-today { background: #efeaf6; }
.month-cell-date { font-size: 13px; font-weight: 600; text-align: right; margin-bottom: 2px; }
.month-cell-date.is-today-num { color: var(--brand, #0e6e7e); }
.month-cell-body { display: flex; flex-direction: column; gap: 3px; }
.slot-card-mini { border: 1px solid var(--el-border-color-lighter); border-radius: 3px; padding: 3px 5px; background: #fff; cursor: pointer; font-size: 11px; }
.slot-card-mini:hover { box-shadow: 0 1px 3px rgba(0,0,0,.08); border-color: var(--brand, #0e6e7e); }
.slot-card-mini .slot-time { font-size: 11px; }
.slot-card-mini .slot-anchor { font-size: 11px; margin: 0; }
.slot-card-mini .slot-platforms { margin: 0; }
</style>