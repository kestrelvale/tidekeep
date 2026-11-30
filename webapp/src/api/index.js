import http from './client';

// ---- 选题雷达（OpenBiliClaw 外部 sidecar）----
export const listTopics = (params) => http.get('/topics', { params });
export const syncTopics = () => http.post('/topics/sync');
export const setTopicStatus = (id, status) => http.patch(`/topics/${id}`, { status });

// ---- 系统设置 ----
export const getSettings = () => http.get('/settings');
export const saveSettings = (body) => http.post('/settings', body);

// ---- 认证 ----
export const login = (body) => http.post('/auth/login', body);
export const logout = () => http.post('/auth/logout');
export const setPassword = (body) => http.post('/auth/set-password', body);
export const getMe = () => http.get('/auth/me');
export const smsCode = (mobile) => http.post('/auth/sms-code', { mobile });
export const forgotPassword = (body) => http.post('/auth/forgot-password', body);
export const inviteApply = (body) => http.post('/auth/invite-apply', body);
export const approveApply = (id, body) => http.post(`/auth/approve/${id}`, body);

// ---- 工作台 ----
export const workbenchToday = (params) => http.get('/workbench/today', { params });
export const workbenchTodo = (params) => http.get('/workbench/todo', { params });
export const workbenchMonitor = (params) => http.get('/workbench/monitor', { params });
export const workbenchAi = (body) => http.post('/workbench/ai/analyze', body);

// ---- 直播管理 ----
export const listCampaigns = (params) => http.get('/campaigns', { params });
export const createCampaign = (body) => http.post('/campaigns', body);
export const getCampaign = (id) => http.get(`/campaigns/${id}`);
export const updateCampaign = (id, body) => http.patch(`/campaigns/${id}`, body);
export const deleteCampaign = (id) => http.delete(`/campaigns/${id}`);
export const deleteCampaignByDate = (date) => http.delete(`/campaigns/by-date/${date}`);
export const listSessions = (params) => http.get('/sessions', { params });
export const getSession = (id) => http.get(`/sessions/${id}`);
export const updateSession = (id, body) => http.patch(`/sessions/${id}`, body);
export const sessionStatus = (id, body) => http.patch(`/sessions/${id}/status`, body);
export const sessionFill = (id, body) => http.post(`/sessions/${id}/fill`, body);
export const listSchedules = (params) => http.get('/schedules', { params });
export const createSchedule = (body) => http.post('/schedules', body);
export const updateSchedule = (id, body) => http.patch(`/schedules/${id}`, body);
export const deleteSchedule = (id) => http.delete(`/schedules/${id}`);
export const importSchedules = (formData) => http.post('/schedules/import', formData);
export const exportSchedules = () => http.get('/schedules/export', { responseType: 'blob' });
export const schedulesTemplate = () => http.get('/schedules/template', { responseType: 'blob' });
export const listAnchors = (params) => http.get('/anchors', { params });
export const createAnchor = (body) => http.post('/anchors', body);
export const updateAnchor = (id, body) => http.patch(`/anchors/${id}`, body);
export const anchorStatus = (id, body) => http.patch(`/anchors/${id}/status`, body);
export const anchorPerformance = (id, params) => http.get(`/anchors/${id}/performance`, { params });
export const listSpend = (params) => http.get('/spend', { params });
export const createSpend = (body) => http.post('/spend', body);
export const updateSpend = (id, body) => http.patch(`/spend/${id}`, body);
export const spendSettle = (id) => http.post(`/spend/${id}/settle`);
export const spendUnsettle = (id) => http.post(`/spend/${id}/unsettle`);
export const backfillHostAnchor = () => http.post('/schedules/backfill-host-anchor');
export const setLeadHostAnchor = (id, body) => http.patch(`/leads/${id}/host-anchor`, body);

// ---- 线索中心 ----
export const listLeads = (params) => http.get('/leads', { params });
export const getLead = (id) => http.get(`/leads/${id}`);
export const createLead = (body) => http.post('/leads', body);
export const updateLeadExtra = (id, body) => http.patch(`/leads/${id}/extra`, body);
export const leadsMine = (params) => http.get('/leads/mine', { params });
export const leadsQueue = (params) => http.get('/leads/queue', { params });
export const leadsOverview = (params) => http.get('/leads/overview', { params });
export const leadsBoard = (params) => http.get('/leads/board', { params });
export const leadsTrend = (params) => http.get('/leads/trend', { params });
export const assignLead = (id, body) => http.post(`/leads/${id}/assign`, body);
export const batchAssign = (body) => http.post('/leads/batch-assign', body);
export const addFollowup = (id, body) => http.post(`/leads/${id}/followups`, body);
export const leadStatus = (id, body) => http.patch(`/leads/${id}/status`, body);
export const getCustomer = (id) => http.get(`/customers/${id}`);
export const mergeCustomer = (id, body) => http.post(`/customers/${id}/merge`, body);
export const customerTags = (id, body) => http.patch(`/customers/${id}/tags`, body);

// ---- 数据分析 ----
export const anaOverview = (params) => http.get('/analytics/overview', { params });
export const anaLive = (params) => http.get('/analytics/live', { params });
export const anaLeads = (params) => http.get('/analytics/leads', { params });
export const anaRoi = (params) => http.get('/analytics/roi', { params });
export const anaForecast = (params) => http.get('/analytics/forecast', { params });
export const metricSnapshots = (params) => http.get('/metrics/snapshots', { params });
export const anaTimeslot = (params) => http.get('/analytics/timeslot', { params });
export const anaAnchor = (params) => http.get('/analytics/anchor', { params });
export const anaComment = (params) => http.get('/analytics/comment', { params });
export const anaAnalyze = (body) => http.post('/analytics/ai/analyze', body);

// ---- 报告中心 ----
export const listReports = (params) => http.get('/reports', { params });
export const generateReport = (body) => http.post('/reports/generate', body);
export const reviewGenerate = (body) => http.post('/reports/review-generate', body);
export const createReport = (body) => http.post('/reports', body);
export const getReport = (id, params) => http.get(`/reports/${id}`, { params });
export const updateReport = (id, body) => http.patch(`/reports/${id}`, body);
export const deleteReport = (id) => http.delete(`/reports/${id}`);
export const reportStatus = (id, body) => http.patch(`/reports/${id}/status`, body);
export const reportVersions = (id, params) => http.get(`/reports/${id}/versions`, { params });
export const reportDiff = (id, v, params) => http.get(`/reports/${id}/versions/${v}/diff`, { params });
export const reportSend = (id, body) => http.post(`/reports/${id}/send`, body);
export const sessionMetricOverride = (id, body) => http.post(`/sessions/${id}/metric-override`, body);
export const sessionMetricOverrideDel = (id, key) => http.delete(`/sessions/${id}/metric-override/${key}`);
export const sessionMetricOverrideBatch = (id, body) => http.post(`/sessions/${id}/metric-override/batch`, body);
export const sessionOcrUpload = (id, formData) => http.post(`/sessions/${id}/ocr-upload`, formData, { headers: { 'Content-Type': 'multipart/form-data' } });
export const sessionCommentsImport = (id, body) => http.post(`/sessions/${id}/comments/import`, body);
export const sessionCommentsImportExcel = (id, formData) => http.post(`/sessions/${id}/comments/import-excel`, formData, { headers: { 'Content-Type': 'multipart/form-data' } });
export const sessionComments = (id, params) => http.get(`/sessions/${id}/comments`, { params });
export const sessionCommentDel = (id, cid) => http.delete(`/sessions/${id}/comments/${cid}`);
export const sessionCommentAnalyze = (id) => http.post(`/sessions/${id}/comments/analyze`);
export const sessionCommentAnalysis = (id) => http.get(`/sessions/${id}/comment-analysis`);
export const sessionSiblings = (id) => http.get(`/sessions/${id}/siblings`);
export const lastCollect = () => http.get('/options/last-collect');
export const listTemplates = (params) => http.get('/templates', { params });
export const createTemplate = (body) => http.post('/templates', body);
export const updateTemplate = (id, body) => http.patch(`/templates/${id}`, body);
export const deleteTemplate = (id) => http.delete(`/templates/${id}`);

// ---- 系统与治理 ----
export const listConnectors = (params) => http.get('/connectors', { params });
export const createConnector = (body) => http.post('/connectors', body);
export const testConnector = (id) => http.post(`/connectors/${id}/test`);
export const enableConnector = (id) => http.post(`/connectors/${id}/enable`);
export const disableConnector = (id) => http.post(`/connectors/${id}/disable`);
export const revealCredential = (id) => http.post(`/connectors/${id}/reveal-credential`, { confirm: true });
export const listCollectTasks = (params) => http.get('/collect-tasks', { params });
export const createCollectTask = (body) => http.post('/collect-tasks', body);
export const updateCollectTask = (id, body) => http.patch(`/collect-tasks/${id}`, body);
export const runCollectTask = (id) => http.post(`/collect-tasks/${id}/run`);
export const collectTaskHistory = (id, params) => http.get(`/collect-tasks/${id}/history`, { params });
export const collectHealth = (params) => http.get('/collect-tasks/health', { params });
export const resolveVerify = (id, body) => http.post(`/verify-queue/${id}/resolve`, body);
export const listUsers = (params) => http.get('/users', { params });
export const createUser = (body) => http.post('/users', body);
export const resetPassword = (id, body) => http.post(`/users/${id}/reset-password`, body);
export const listRoles = () => http.get('/roles');
export const createRole = (body) => http.post('/roles', body);
export const roleGrant = (id, body) => http.post(`/roles/${id}/grant`, body);
export const listMenus = () => http.get('/menus');
export const notifyLogs = (params) => http.get('/notifications/logs', { params });
export const notifyLogDetail = (id) => http.get(`/notifications/logs/${id}`);
export const notifyResend = (id) => http.post(`/notifications/${id}/resend`);
export const notifyUnread = () => http.get('/notifications/unread-count');
export const notifyRead = (id) => http.post(`/notifications/${id}/read`);
export const notifyReadAll = () => http.post('/notifications/read-all');
export const notifyDelete = (id) => http.delete(`/notifications/${id}`);
// 分发中心（配置管理）
export const listDispatchConfigs = (params) => http.get('/dispatch/configs', { params });
export const createDispatchConfig = (body) => http.post('/dispatch/configs', body);
export const updateDispatchConfig = (id, body) => http.put(`/dispatch/configs/${id}`, body);
export const deleteDispatchConfig = (id) => http.delete(`/dispatch/configs/${id}`);
export const testDispatchConfig = (id) => http.post(`/dispatch/configs/${id}/test`);
export const getDispatchFields = (eventType) => http.get('/dispatch/fields', { params: { event_type: eventType } });
export const previewDispatch = (body) => http.post('/dispatch/preview', body);
export const listConfigs = (params) => http.get('/config', { params });
export const createConfig = (body) => http.post('/config', body);
export const updateConfig = (id, body) => http.patch(`/config/${id}`, body);
export const deleteConfig = (id) => http.delete(`/config/${id}`);
export const getWecomWebhook = () => http.get('/config/wecom');
export const saveWecomWebhook = (webhook) => http.put('/config/wecom', { webhook });
export const listAudit = (params) => http.get('/audit', { params });
export const listKnowledge = (params) => http.get('/knowledge', { params });
export const createKnowledge = (body) => http.post('/knowledge/docs', body);

// ---- 旧数据与公共 ----
export const listLegacy = (params) => http.get('/legacy/leads', { params });
export const stagingSessions = (params) => http.get('/staging/sessions', { params });
export const stagingLeads = (params) => http.get('/staging/leads', { params });
export const stagingStatus = (params) => http.get('/staging/status', { params });
export const stagingAnomalies = (params) => http.get('/staging/anomalies', { params });
export const stagingAnomalyResolve = (id, body) => http.patch(`/staging/anomalies/${id}`, body);
export const metaEnums = () => http.get('/meta/enums');
export const metaPlatforms = () => http.get('/meta/platforms');
export const optionsProjects = () => http.get('/options/projects');
export const optionsAnchors = () => http.get('/options/anchors');
export const optionsConsultants = () => http.get('/options/consultants');
