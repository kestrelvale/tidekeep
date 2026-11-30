import axios from 'axios';
import { ElMessage } from 'element-plus';
import router from '../router';
import { demoHeader } from '../utils/demo';

const http = axios.create({
  baseURL: '/api',
  timeout: 30000,
  // 统一丢弃 undefined / null / 空串 参数，避免把 "undefined" 等脏值带进查询（曾导致线索台账被误过滤为空）
  paramsSerializer: (params) => {
    const sp = new URLSearchParams();
    for (const k of Object.keys(params || {})) {
      const v = params[k];
      if (v === undefined || v === null || v === '') continue;
      if (Array.isArray(v)) {
        for (const item of v) {
          if (item === undefined || item === null || item === '') continue;
          sp.append(k, item);
        }
      } else {
        sp.append(k, v);
      }
    }
    return sp.toString();
  },
});

http.interceptors.request.use((cfg) => {
  cfg.headers['X-Demo-Mode'] = demoHeader();
  const token = localStorage.getItem('dl_token');
  if (token) cfg.headers.Authorization = `Bearer ${token}`;
  const idem = localStorage.getItem('dl_idem');
  if (idem && ['post', 'put', 'patch'].includes((cfg.method || '').toLowerCase())) {
    cfg.headers['X-Idempotency-Key'] = idem;
  }
  return cfg;
});

http.interceptors.response.use(
  (res) => {
    const body = res.data;
    if (body && body.code === 0) return body.data;
    if (body && body.code !== undefined) {
      if (body.code === 401) {
        localStorage.removeItem('dl_token');
        localStorage.removeItem('dl_refresh');
        router.push('/login');
      }
      ElMessage.error(body.message || '请求失败');
      return Promise.reject(new Error(body.message || '请求失败'));
    }
    return res.data;
  },
  (err) => {
    const st = err.response?.status;
    const msg = err.response?.data?.message || err.message || '网络错误';
    if (st === 401) {
      localStorage.removeItem('dl_token');
      localStorage.removeItem('dl_refresh');
      router.push('/login');
    }
    ElMessage.error(msg);
    return Promise.reject(err);
  }
);

export default http;
