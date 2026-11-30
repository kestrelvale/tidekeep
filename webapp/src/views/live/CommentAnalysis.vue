<template>
  <div>
    <PageHeader title="评论洞察">
      <template #toolbar>
        <el-select v-model="selectedSid" placeholder="选择直播场次" filterable style="width: 320px" @change="onSessionChange">
          <el-option v-for="s in sessionList" :key="s.id" :label="`${s.live_date} ${s.title} (${plat(s.platform)})`" :value="s.id" />
        </el-select>
      </template>
    </PageHeader>

    <el-empty v-if="!selectedSid" description="请先选择一场直播场次" :image-size="80" style="margin-top:60px" />

    <div v-else class="page-card">
      <el-empty v-if="siblingsLoading" description="加载场次信息..." :image-size="60" />
      <el-empty v-else-if="!siblings.length" description="未找到场次信息" :image-size="60" />

      <el-tabs v-else v-model="activePlatform" class="plat-tabs" @tab-change="onTabChange">
        <el-tab-pane v-for="sib in siblings" :key="sib.platform" :name="sib.platform">
          <template #label>
            <span>{{ platLabel(sib.platform) }}</span>
            <span class="tab-cnt">（{{ getState(sib.platform).cTotal || 0 }}）</span>
          </template>

          <!-- 分析结果区 -->
          <div v-if="getState(sib.platform).analysis" class="analysis-section">
            <div class="section-title">
              <span>{{ platLabel(sib.platform) }} · 高频问题与话术建议</span>
              <el-button size="small" type="primary" :loading="getState(sib.platform).analyzing" @click="runAnalyze(sib.platform)">重新分析</el-button>
            </div>
            <div class="analysis-stats">
              <el-statistic title="评论总数" :value="getState(sib.platform).analysis.total_comments" />
              <el-statistic title="提问数" :value="getState(sib.platform).analysis.question_count" />
              <el-statistic title="提问率" :value="getState(sib.platform).analysis.total_comments ? Math.round(getState(sib.platform).analysis.question_count / getState(sib.platform).analysis.total_comments * 100) : 0" suffix="%" />
            </div>

            <div class="top-questions">
              <div v-for="(q, i) in getState(sib.platform).analysis.top_questions" :key="i" class="faq-card">
                <div class="faq-rank">TOP {{ i + 1 }}</div>
                <div class="faq-cat">
                  <el-tag size="small" :type="catTagType(q.category)">{{ catLabel(q.category) }}</el-tag>
                  <span class="faq-count">{{ q.count }} 条同类提问</span>
                </div>
                <div class="faq-q">"{{ q.question }}"</div>
                <div class="faq-suggestion">
                  <b>解抗话术建议：</b>{{ q.suggestion }}
                </div>
              </div>
              <el-empty v-if="!getState(sib.platform).analysis.top_questions?.length" description="暂无提问类评论" :image-size="60" />
            </div>

            <div v-if="getState(sib.platform).analysis.category_dist && Object.keys(getState(sib.platform).analysis.category_dist).length" class="cat-dist">
              <div class="section-sub">{{ platLabel(sib.platform) }} · 问题分类分布</div>
              <div class="cat-bars">
                <div v-for="(cnt, cat) in getState(sib.platform).analysis.category_dist" :key="cat" class="cat-bar-item">
                  <span class="cat-name">{{ catLabel(cat) }}</span>
                  <div class="cat-bar-wrap"><div class="cat-bar" :style="{ width: (cnt / getState(sib.platform).analysis.total_comments * 100) + '%' }" :class="'cat-' + cat.toLowerCase()"></div></div>
                  <span class="cat-cnt">{{ cnt }}</span>
                </div>
              </div>
            </div>
          </div>
          <div v-else class="analysis-empty">
            <el-button type="primary" :loading="getState(sib.platform).analyzing" @click="runAnalyze(sib.platform)">生成{{ platLabel(sib.platform) }}分析</el-button>
          </div>

          <!-- 评论导入区 -->
          <div class="import-section">
            <div class="section-title">
              <span>{{ platLabel(sib.platform) }} · 评论导入</span>
              <span style="font-size:12px;color:var(--ink-3);font-weight:normal">每行一条评论，支持「用户名: 内容」格式；系统自动识别提问并分类</span>
            </div>
            <el-input v-model="getState(sib.platform).importText" type="textarea" :rows="6" placeholder="张三: 这个楼盘多少钱一平？&#10;李四: 位置在哪里呀&#10;王五: 有没有样板间可以看" />
            <div style="margin-top:8px;display:flex;align-items:center;gap:8px;flex-wrap:wrap">
              <el-button type="primary" :loading="getState(sib.platform).importing" @click="doImport(sib.platform)">导入评论</el-button>
              <el-button @click="getState(sib.platform).importText = ''">清空</el-button>
              <el-divider direction="vertical" />
              <el-upload
                :show-file-list="false"
                :auto-upload="true"
                :before-upload="(f) => beforeUploadExcel(sib.platform, f)"
                :http-request="(opt) => doImportExcel(sib.platform, opt)"
                accept=".xlsx,.xls,.csv"
              >
                <el-button type="success" :loading="getState(sib.platform).excelImporting">Excel 导入</el-button>
              </el-upload>
              <span style="font-size:12px;color:var(--ink-3)">Excel 列序：用户昵称、评论内容、评论时间</span>
            </div>
          </div>

          <!-- 评论存档区 -->
          <div class="comments-section">
            <div class="section-title">
              <span>{{ platLabel(sib.platform) }} · 评论存档</span>
              <el-checkbox v-model="getState(sib.platform).onlyQuestion" @change="loadComments(sib.platform)">仅看提问</el-checkbox>
            </div>
            <el-table :data="getState(sib.platform).comments" size="small" border :max-height="400">
              <el-table-column label="序号" type="index" width="50" :index="(i) => (getState(sib.platform).cPage - 1) * cSize + i + 1" />
              <el-table-column label="用户" prop="user_name" width="120">
                <template #default="{ row }">{{ row.user_name || '匿名' }}</template>
              </el-table-column>
              <el-table-column label="评论内容" prop="content" min-width="200" show-overflow-tooltip />
              <el-table-column label="评论时间" prop="comment_at" width="160">
                <template #default="{ row }">{{ formatCommentAt(row.comment_at) }}</template>
              </el-table-column>
              <el-table-column label="类型" width="80">
                <template #default="{ row }">
                  <el-tag v-if="row.is_question" size="small" type="warning">提问</el-tag>
                  <el-tag v-else size="small">评论</el-tag>
                </template>
              </el-table-column>
              <el-table-column label="分类" width="100">
                <template #default="{ row }">
                  <el-tag size="small" :type="catTagType(row.category)">{{ catLabel(row.category) }}</el-tag>
                </template>
              </el-table-column>
              <el-table-column label="操作" width="70">
                <template #default="{ row }">
                  <el-button size="small" text type="danger" @click="delComment(sib.platform, row)">删除</el-button>
                </template>
              </el-table-column>
            </el-table>
            <el-pagination v-model:current-page="getState(sib.platform).cPage" :page-size="cSize" :total="getState(sib.platform).cTotal" layout="total, prev, pager, next" @current-change="(p) => loadComments(sib.platform, p)" style="margin-top:8px" />
          </div>
        </el-tab-pane>
      </el-tabs>
    </div>
  </div>
</template>

<script setup>
import { ref, reactive, onMounted } from 'vue';
import { useRoute } from 'vue-router';
import PageHeader from '../../components/PageHeader.vue';
import { listSessions, sessionCommentsImport, sessionCommentsImportExcel, sessionComments, sessionCommentDel, sessionCommentAnalyze, sessionCommentAnalysis, sessionSiblings } from '../../api';
import { plat } from '../../utils/plat';
import { ElMessage } from 'element-plus';

const route = useRoute();
const sessionList = ref([]);
const selectedSid = ref(route.query.session_id ? Number(route.query.session_id) : null);
const siblings = ref([]);
const siblingsLoading = ref(false);
const activePlatform = ref('');

// 平台 → 状态对象（评论列表/分析/导入独立维护）
const platState = reactive({});
function getState(platKey) {
  if (!platState[platKey]) {
    platState[platKey] = {
      sid: null,
      comments: [], cPage: 1, cTotal: 0, onlyQuestion: false,
      analysis: null, analyzing: false,
      importText: '', importing: false, excelImporting: false,
    };
  }
  return platState[platKey];
}

const cSize = 50;

const CAT_LABEL = { PRICE: '价格', LOCATION: '区位', QUALITY: '产品', SERVICE: '服务', OTHER: '其他' };
const CAT_TAG = { PRICE: 'danger', LOCATION: 'primary', QUALITY: 'success', SERVICE: 'warning', OTHER: 'info' };
function catLabel(c) { return CAT_LABEL[c] || c || '其他'; }
function catTagType(c) { return CAT_TAG[c] || 'info'; }

const PLAT_LABEL = { DOUYIN: '抖音', SHIPINHAO: '视频号', XIAOHONGSHU: '小红书' };
function platLabel(p) { return PLAT_LABEL[p] || p || '其他'; }

// 项目启动日固定为 2026-07-16；单页最多返回 100 条（parsePage 上限），
// 需按页循环拉取才能覆盖从 07-16 起的全部已结束场次。
const SESSION_DATE_FROM = '2026-07-16';

async function loadSessions() {
  try {
    const seen = new Set();
    const acc = [];
    const size = 100;
    for (let page = 1; page <= 30; page += 1) {
      const d = await listSessions({ page, size, statuses: 'ENDED', dateFrom: SESSION_DATE_FROM });
      const list = d.list || [];
      if (!list.length) break;
      for (const s of list) {
        if (s.id == null || seen.has(s.id)) continue;
        seen.add(s.id);
        acc.push({
          id: s.id,
          title: s.campaign_title || s.topic || `场次#${s.id}`,
          platform: s.platform,
          live_date: s.start_at ? new Date(s.start_at).toISOString().slice(0, 10) : '',
        });
      }
    }
    acc.sort((a, b) => (a.live_date < b.live_date ? 1 : a.live_date > b.live_date ? -1 : b.id - a.id));
    sessionList.value = acc;
  } catch (e) { ElMessage.error(e?.message || '加载场次失败'); }
}

async function loadSiblings(sid) {
  siblingsLoading.value = true;
  try {
    const d = await sessionSiblings(sid);
    siblings.value = d.list || [];
    // 初始化每个平台 state 并记录场次 id
    siblings.value.forEach((s) => {
      const st = getState(s.platform);
      st.sid = s.id;
    });
    // 默认激活 self_platform（或第一个平台）
    activePlatform.value = d.self_platform || (siblings.value[0] && siblings.value[0].platform) || '';
  } catch (e) {
    ElMessage.error(e?.message || '加载场次信息失败');
    siblings.value = [];
  } finally {
    siblingsLoading.value = false;
  }
}

function onSessionChange() {
  // 切换场次：重置所有平台 state
  Object.keys(platState).forEach((k) => delete platState[k]);
  siblings.value = [];
  activePlatform.value = '';
  if (!selectedSid.value) return;
  loadSiblings(selectedSid.value).then(() => {
    if (activePlatform.value) {
      loadComments(activePlatform.value);
      loadAnalysis(activePlatform.value);
    }
  });
}

function onTabChange(platKey) {
  if (!platKey) return;
  loadComments(platKey);
  loadAnalysis(platKey);
}

async function loadComments(platKey, page) {
  const st = getState(platKey);
  if (!st.sid) return;
  if (page) st.cPage = page;
  try {
    const d = await sessionComments(st.sid, { page: st.cPage, size: cSize, question: st.onlyQuestion ? '1' : '0' });
    st.comments = d.rows || [];
    st.cTotal = d.total || 0;
  } catch (e) { ElMessage.error(e?.message || '加载评论失败'); }
}

async function doImport(platKey) {
  const st = getState(platKey);
  if (!st.sid) { ElMessage.warning('平台场次缺失'); return; }
  if (!st.importText.trim()) { ElMessage.warning('请输入评论内容'); return; }
  st.importing = true;
  try {
    const d = await sessionCommentsImport(st.sid, { text: st.importText });
    ElMessage.success(`成功导入 ${d.imported} 条评论`);
    st.importText = '';
    loadComments(platKey);
    runAnalyze(platKey);
  } catch (e) { ElMessage.error(e?.message || '导入失败'); }
  finally { st.importing = false; }
}

function formatCommentAt(v) {
  if (!v) return '—';
  const d = new Date(v);
  if (Number.isNaN(d.getTime())) return '—';
  const pad = (n) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

function beforeUploadExcel(platKey, file) {
  const st = getState(platKey);
  if (!st.sid) { ElMessage.warning('平台场次缺失'); return false; }
  const name = (file?.name || '').toLowerCase();
  if (!/\.(xlsx|xls|csv)$/.test(name)) {
    ElMessage.error('仅支持 .xlsx / .xls / .csv 文件');
    return false;
  }
  if (file.size > 5 * 1024 * 1024) {
    ElMessage.error('文件大小不能超过 5MB');
    return false;
  }
  return true;
}

async function doImportExcel(platKey, opt) {
  const st = getState(platKey);
  const file = opt?.file;
  if (!file) return;
  st.excelImporting = true;
  try {
    const fd = new FormData();
    fd.append('file', file);
    const d = await sessionCommentsImportExcel(st.sid, fd);
    const msg = `成功导入 ${d.imported} 条评论${d.skipped ? `（跳过 ${d.skipped} 条无效行）` : ''}`;
    ElMessage.success(msg);
    loadComments(platKey);
    runAnalyze(platKey);
  } catch (e) {
    ElMessage.error(e?.message || 'Excel 导入失败');
  } finally {
    st.excelImporting = false;
  }
}

async function delComment(platKey, row) {
  const st = getState(platKey);
  try {
    await sessionCommentDel(st.sid, row.id);
    ElMessage.success('已删除');
    loadComments(platKey);
  } catch (e) { ElMessage.error(e?.message || '删除失败'); }
}

async function runAnalyze(platKey) {
  const st = getState(platKey);
  if (!st.sid) return;
  st.analyzing = true;
  try {
    const d = await sessionCommentAnalyze(st.sid);
    st.analysis = d;
    ElMessage.success(`${platLabel(platKey)} 分析完成`);
  } catch (e) { ElMessage.error(e?.message || '分析失败'); }
  finally { st.analyzing = false; }
}

async function loadAnalysis(platKey) {
  const st = getState(platKey);
  if (!st.sid) return;
  try {
    const d = await sessionCommentAnalysis(st.sid);
    st.analysis = d || null;
  } catch { /* ignore */ }
}

onMounted(() => {
  loadSessions();
  if (selectedSid.value) {
    loadSiblings(selectedSid.value).then(() => {
      if (activePlatform.value) {
        loadComments(activePlatform.value);
        loadAnalysis(activePlatform.value);
      }
    });
  }
});
</script>

<style scoped>
.page-card > div { margin-bottom: 24px; }
.plat-tabs { margin-bottom: 8px; }
.tab-cnt { font-size: 12px; color: var(--ink-3); margin-left: 4px; font-weight: normal; }
.section-title { display: flex; align-items: center; justify-content: space-between; margin-bottom: 12px; font-size: 15px; font-weight: 600; color: var(--ink-1); }
.section-sub { font-size: 14px; font-weight: 600; color: var(--ink-1); margin-bottom: 8px; }
.analysis-section, .import-section, .comments-section { margin-bottom: 24px; }
.analysis-empty { padding: 16px 0; }
.analysis-stats { display: flex; gap: 32px; margin-bottom: 16px; }
.top-questions { display: flex; flex-direction: column; gap: 12px; }
.faq-card { border: 1px solid var(--border); border-radius: 8px; padding: 14px 16px; background: #FAFBFC; }
.faq-rank { font-weight: 700; color: var(--brand); font-size: 14px; margin-bottom: 6px; }
.faq-cat { display: flex; align-items: center; gap: 8px; margin-bottom: 8px; }
.faq-count { font-size: 12px; color: var(--ink-3); }
.faq-q { font-size: 14px; color: var(--ink-1); margin-bottom: 8px; line-height: 1.6; }
.faq-suggestion { font-size: 13px; color: var(--ink-2); line-height: 1.7; background: #FFF8E6; padding: 8px 12px; border-radius: 6px; border-left: 3px solid #E6A23C; }
.cat-dist { margin-top: 16px; }
.cat-bars { display: flex; flex-direction: column; gap: 8px; }
.cat-bar-item { display: flex; align-items: center; gap: 10px; font-size: 13px; }
.cat-name { width: 60px; color: var(--ink-2); }
.cat-bar-wrap { flex: 1; height: 16px; background: #F0F0F0; border-radius: 8px; overflow: hidden; }
.cat-bar { height: 100%; border-radius: 8px; min-width: 2px; }
.cat-price { background: #F56C6C; }
.cat-location { background: #409EFF; }
.cat-quality { background: #67C23A; }
.cat-service { background: #E6A23C; }
.cat-other { background: #909399; }
.cat-cnt { width: 40px; text-align: right; color: var(--ink-2); }
</style>
