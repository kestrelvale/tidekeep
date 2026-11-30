<template>
  <div>
    <PageHeader :title="'直播活动'">
      <template #actions>
        <el-button v-if="canWrite" type="primary" @click="openDialog()">新建场次</el-button>
      </template>
      <template #toolbar>
        <el-date-picker v-model="q.date" type="date" value-format="YYYY-MM-DD" placeholder="选择日期" clearable style="width: var(--ctl-date)" @change="load" />
        <el-input v-model="q.keyword" placeholder="输入「主题」或「主播」查询" clearable style="width: var(--ctl-lg)" @keyup.enter="load" />
        <el-select v-model="q.platforms" multiple collapse-tags placeholder="平台（多选）" clearable style="width: var(--ctl-md)" @change="load">
          <el-option v-for="p in platforms" :key="p.code" :label="p.name" :value="p.code" />
        </el-select>
        <el-button type="primary" @click="load">查询</el-button>
      </template>
    </PageHeader>

    <div class="page-card">
    <el-table :data="list" size="default">
      <el-table-column type="index" label="序号" width="70" :index="seq" />
      <el-table-column label="直播日期" width="120">
        <template #default="{ row }">{{ row.live_date }}</template>
      </el-table-column>
      <el-table-column label="场次数量" width="100">
        <template #default="{ row }"><span>{{ row.session_count }}</span><span style="color:var(--ink-3)">场</span></template>
      </el-table-column>
      <el-table-column label="平台" min-width="160">
        <template #default="{ row }">
          <el-tag v-for="(p, i) in row.platform_names.split(',').filter(Boolean)" :key="i" size="small" effect="plain" style="margin-right: 4px">{{ plat(p) }}</el-tag>
          <span v-if="!row.platform_names" style="color:var(--ink-3)">--</span>
        </template>
      </el-table-column>
      <el-table-column label="平台数" width="90"><template #default="{ row }">{{ row.platform_count || '-' }}</template></el-table-column>
      <el-table-column label="状态" width="100">
        <template #default="{ row }">
          <el-tag :type="row.started ? 'success' : 'info'" size="small">{{ row.started ? '已开播' : '未开播' }}</el-tag>
        </template>
      </el-table-column>
      <el-table-column label="留资" width="80"><template #default="{ row }">{{ row.lead_count ?? 0 }}</template></el-table-column>
      <el-table-column label="花费" width="110"><template #default="{ row }"><span v-if="row.spend_amount != null" class="money">{{ row.spend_amount }}</span><span v-else>待对账</span></template></el-table-column>
      <el-table-column label="操作" width="170" fixed="right">
        <template #default="{ row }">
          <div class="tbl-ops">
            <el-button class="op-view" size="small" @click="goDetail(row)">详情</el-button>
            <el-popconfirm
              v-if="canManager"
              :disabled="row.started"
              :title="`排班表已存在 ${row.session_count} 场直播，删除会影响部分报表的数据统计和展示，是否删除？`"
              confirm-button-text="确认删除"
              cancel-button-text="取消"
              @confirm="del(row)"
            >
              <template #reference>
                <el-button class="op-danger" size="small" :disabled="row.started">删除</el-button>
              </template>
            </el-popconfirm>
          </div>
        </template>
      </el-table-column>
    </el-table>
    <el-empty v-if="!list.length" description="暂无直播活动" :image-size="70" />
    <el-pagination v-model:current-page="page" :page-size="size" :total="total" layout="total, prev, pager, next" @current-change="load" />
    </div>

    <el-drawer v-model="dialog" title="新建场次" size="480px" direction="rtl" destroy-on-close>
      <el-form :model="form" label-width="100px">
        <el-form-item label="直播日期" required>
          <el-date-picker v-model="form.date" type="date" value-format="YYYY-MM-DD" style="width: 100%" placeholder="选择直播日期" />
        </el-form-item>
        <el-form-item label="直播平台" required>
          <el-select v-model="form.platform" style="width: 100%">
            <el-option v-for="p in platforms" :key="p.code" :label="p.name" :value="p.code" />
          </el-select>
        </el-form-item>
        <el-form-item label="备注"><el-input v-model="form.remark" type="textarea" /></el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="dialog = false">取消</el-button>
        <el-button type="primary" :loading="saving" @click="save">保存</el-button>
      </template>
    </el-drawer>
  </div>
</template>

<script setup>
import { ref, onMounted } from 'vue';
import { useRouter } from 'vue-router';
import PageHeader from '../../components/PageHeader.vue';
import { useAuthStore } from '../../stores/auth';
import { listCampaigns, createCampaign, deleteCampaignByDate, metaPlatforms } from '../../api';
import { plat } from '../../utils/plat';
import { ElMessage } from 'element-plus';

const router = useRouter();
const auth = useAuthStore();
const canWrite = auth.roleCodes.some((r) => ['SUPER_ADMIN', 'OP_MANAGER', 'OPERATOR'].includes(r));
const canManager = auth.roleCodes.some((r) => ['SUPER_ADMIN', 'OP_MANAGER'].includes(r));

const q = ref({ date: '', keyword: '', platforms: [] });
const list = ref([]);
const total = ref(0);
const page = ref(1);
const seq = (i) => (page.value - 1) * size + i + 1;
const size = 20;
const platforms = ref([]);
const dialog = ref(false);
const saving = ref(false);
const form = ref({});

function goDetail(row) { router.push({ path: '/live/sessions', query: { date: row.live_date } }); }
function openDialog() { form.value = { date: '', platform: '', remark: '' }; dialog.value = true; }

async function load() {
  const d = await listCampaigns({
    date: q.value.date || undefined,
    keyword: q.value.keyword || undefined,
    platforms: q.value.platforms && q.value.platforms.length ? q.value.platforms.join(',') : undefined,
    page: page.value, size,
  });
  list.value = d.list; total.value = d.total;
}
async function save() {
  if (!form.value.date || !form.value.platform) { ElMessage.warning('请选择直播日期和直播平台'); return; }
  saving.value = true;
  try {
    await createCampaign({ project_id: 1, date: form.value.date, platform: form.value.platform, remark: form.value.remark });
    ElMessage.success('已保存');
    dialog.value = false;
    load();
  } finally { saving.value = false; }
}
async function del(row) {
  const d = await deleteCampaignByDate(row.live_date);
  ElMessage.success(`已删除，共 ${d.session_count ?? 0} 场`);
  load();
}
onMounted(() => { load(); metaPlatforms().then((r) => { platforms.value = r.platforms || []; }).catch(() => {}); });
</script>