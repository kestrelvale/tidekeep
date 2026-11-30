<template>
  <div>
    <PageHeader :title="'用户与角色'" />
    <el-tabs v-model="tab">
      <el-tab-pane label="用户管理" name="users">
        <div class="toolbar">
          <el-input v-model="uKeyword" placeholder="账号/姓名" clearable style="width: 200px" @keyup.enter="loadUsers" />
          <el-select v-model="uStatus" placeholder="状态" clearable style="width: 130px" @change="loadUsers">
            <el-option label="启用" value="ACTIVE" />
            <el-option label="锁定" value="LOCKED" />
            <el-option label="停用" value="DISABLED" />
          </el-select>
          <el-button type="primary" @click="loadUsers">查询</el-button>
          <div style="flex: 1"></div>
          <el-button v-if="isSuper" type="primary" @click="openUserDialog()">新增用户</el-button>
        </div>
        <el-table :data="users" size="default">
          <el-table-column type="index" label="序号" width="70" />
          <el-table-column prop="user_account" label="账号" min-width="120" />
          <el-table-column prop="user_name" label="姓名" width="100" />
          <el-table-column prop="user_phone" label="手机号" width="130" />
          <el-table-column label="角色" min-width="150">
            <template #default="{ row }"><el-tag v-for="r in row.role_codes" :key="r" size="small" style="margin-right: 4px">{{ r }}</el-tag></template>
          </el-table-column>
          <el-table-column prop="user_status" label="状态" width="100">
            <template #default="{ row }"><el-tag :type="row.user_status === 'ACTIVE' ? 'success' : 'danger'" size="small">{{ userStatus(row.user_status) }}</el-tag></template>
          </el-table-column>
          <el-table-column prop="last_login_at" label="最后登录" width="160"><template #default="{ row }">{{ fmtDateTime(row.last_login_at) }}</template></el-table-column>
          <el-table-column label="操作" width="150" fixed="right">
            <template #default="{ row }">
              <div class="tbl-ops" v-if="isSuper">
                <el-button class="op-edit" size="small" @click="openUserDialog(row)">编辑</el-button>
                <el-button class="op-danger" size="small" @click="resetPwd(row)">重置密码</el-button>
              </div>
            </template>
          </el-table-column>
        </el-table>
      </el-tab-pane>
      <el-tab-pane label="角色管理" name="roles">
        <div class="toolbar">
          <el-button v-if="isSuper" type="primary" @click="openRoleDialog()">新建角色</el-button>
        </div>
        <el-table :data="roles" size="default">
          <el-table-column prop="role_code" label="角色编码" min-width="140" />
          <el-table-column prop="role_name" label="名称" width="140" />
          <el-table-column prop="data_scope_type" label="数据范围" width="130" />
          <el-table-column prop="user_ref_count" label="引用数" width="80" />
          <el-table-column prop="is_system" label="系统预置" width="90">
            <template #default="{ row }"><el-tag :type="row.is_system ? 'info' : 'success'" size="small">{{ row.is_system ? '是' : '否' }}</el-tag></template>
          </el-table-column>
          <el-table-column label="操作" width="120">
            <template #default="{ row }">
              <div class="tbl-ops">
                <el-button v-if="isSuper && !row.is_system" class="op-edit" size="small" @click="openRoleDialog(row)">编辑</el-button>
              </div>
            </template>
          </el-table-column>
        </el-table>
      </el-tab-pane>
    </el-tabs>

    <el-dialog v-model="userDialog" :title="userForm.id ? '编辑用户' : '新增用户'" width="520px">
      <el-form :model="userForm" label-width="90px">
        <el-form-item label="账号" required><el-input v-model="userForm.user_account" :disabled="!!userForm.id" /></el-form-item>
        <el-form-item v-if="!userForm.id" label="初始密码" required><el-input v-model="userForm.password" type="password" show-password /></el-form-item>
        <el-form-item label="姓名" required><el-input v-model="userForm.user_name" /></el-form-item>
        <el-form-item label="手机号"><el-input v-model="userForm.user_phone" maxlength="11" /></el-form-item>
        <el-form-item label="角色">
          <el-select v-model="userForm.role_codes" multiple style="width: 100%">
            <el-option v-for="r in ['SUPER_ADMIN','LEADER','OP_MANAGER','OPERATOR','CONSULTANT','SUPPORT']" :key="r" :label="r" :value="r" />
          </el-select>
        </el-form-item>
      </el-form>
      <template #footer><el-button @click="userDialog = false">取消</el-button><el-button type="primary" :loading="saving" @click="saveUser">保存</el-button></template>
    </el-dialog>

    <el-dialog v-model="roleDialog" title="新建角色" width="480px">
      <el-form :model="roleForm" label-width="90px">
        <el-form-item label="角色编码" required><el-input v-model="roleForm.role_code" /></el-form-item>
        <el-form-item label="角色名称" required><el-input v-model="roleForm.role_name" /></el-form-item>
        <el-form-item label="数据范围">
          <el-select v-model="roleForm.data_scope_type" style="width: 100%"><el-option v-for="s in ['PROJECT','ORGANIZATION','ROLE']" :key="s" :label="s" :value="s" /></el-select>
        </el-form-item>
      </el-form>
      <template #footer><el-button @click="roleDialog = false">取消</el-button><el-button type="primary" :loading="saving" @click="saveRole">保存</el-button></template>
    </el-dialog>
  </div>
</template>

<script setup>
import { ref, onMounted, computed } from 'vue';
import PageHeader from '../../components/PageHeader.vue';
import { useAuthStore } from '../../stores/auth';
import { listUsers, createUser, listRoles, createRole, resetPassword } from '../../api';
import { userStatus } from '../../utils/plat';
import { fmtDateTime } from '../../utils/datetime';
import { ElMessage, ElMessageBox } from 'element-plus';

const auth = useAuthStore();
const isSuper = computed(() => auth.isSuper);
const tab = ref('users');
const uKeyword = ref('');
const uStatus = ref('');
const users = ref([]);
const roles = ref([]);
const userDialog = ref(false);
const roleDialog = ref(false);
const saving = ref(false);
const userForm = ref({});
const roleForm = ref({});

async function loadUsers() {
  const d = await listUsers({ keyword: uKeyword.value || undefined, user_status: uStatus.value || undefined, size: 100 });
  users.value = d.list;
}
async function loadRoles() { roles.value = (await listRoles()).list; }
function openUserDialog(row) { userForm.value = row ? { ...row, password: '' } : { user_account: '', password: '', user_name: '', user_phone: '', role_codes: [] }; userDialog.value = true; }
async function saveUser() {
  saving.value = true;
  try {
    await createUser(userForm.value);
    ElMessage.success('已创建');
    userDialog.value = false;
    loadUsers();
  } finally { saving.value = false; }
}
async function resetPwd(row) {
  const { value } = await ElMessageBox.prompt('新密码（≥8位）', '重置密码', { inputType: 'password' });
  await resetPassword(row.id, { new_password: value });
  ElMessage.success('已重置');
}
function openRoleDialog(row) { roleForm.value = row ? { ...row } : { role_code: '', role_name: '', data_scope_type: 'ORGANIZATION' }; roleDialog.value = true; }
async function saveRole() {
  saving.value = true;
  try {
    await createRole(roleForm.value);
    ElMessage.success('已创建');
    roleDialog.value = false;
    loadRoles();
  } finally { saving.value = false; }
}
onMounted(() => { loadUsers(); loadRoles(); });
</script>
