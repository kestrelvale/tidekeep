/**
 * 排班表长图生成器（Canvas 原生渲染，支持 Retina 2x 高清导出）
 * 支持周度排班表、月度排班表
 */
import { plat } from './plat';

function roundRect(ctx, x, y, w, h, r) {
  if (w < 2 * r) r = w / 2;
  if (h < 2 * r) r = h / 2;
  ctx.beginPath();
  ctx.moveTo(x + r, y);
  ctx.arcTo(x + w, y, x + w, y + h, r);
  ctx.arcTo(x + w, y + h, x, y + h, r);
  ctx.arcTo(x, y + h, x, y, r);
  ctx.arcTo(x, y, x + w, y, r);
  ctx.closePath();
}

function hm(d) {
  if (!d) return '--';
  const dt = new Date(d);
  if (Number.isNaN(dt.getTime())) return String(d).slice(11, 16);
  return `${String(dt.getHours()).padStart(2, '0')}:${String(dt.getMinutes()).padStart(2, '0')}`;
}

const PLAT_STYLE = {
  DOUYIN: { bg: '#FFF1F2', text: '#E11D48', border: '#FECDD3' },
  SHIPINHAO: { bg: '#F0FDF4', text: '#16A34A', border: '#BBF7D0' },
  XIAOHONGSHU: { bg: '#FEF2F2', text: '#DC2626', border: '#FECACA' },
};

function getPlatStyle(p) {
  return PLAT_STYLE[p] || { bg: '#F1F5F9', text: '#475569', border: '#CBD5E1' };
}

/**
 * 文本自动换行辅助函数
 */
function wrapLines(ctx, text, maxWidth) {
  const str = String(text || '').trim();
  if (!str) return [];
  const lines = [];
  let currentLine = '';
  for (let i = 0; i < str.length; i++) {
    const char = str[i];
    const testLine = currentLine + char;
    const m = ctx.measureText(testLine);
    if (m.width > maxWidth && currentLine.length > 0) {
      lines.push(currentLine);
      currentLine = char;
    } else {
      currentLine = testLine;
    }
  }
  if (currentLine) lines.push(currentLine);
  return lines;
}

/**
 * 预先计算单个卡片的自适应尺寸和绘制元素
 */
function measureSlotCard(ctx, s, cardW) {
  const innerW = cardW - 18;
  const elements = {};

  // 1. 时间条（加高以容纳更大字号）
  let curH = 12 + 32 + 9;

  // 2. 主播名
  curH += 22 + 9;

  // 3. 平台标签折行计算
  ctx.font = '13px "PingFang SC", sans-serif';
  const plats = (s.platforms && s.platforms.length ? s.platforms : [s.platform]).filter(Boolean);
  const tagLines = [];
  let curLine = [];
  let curLineWidth = 0;

  plats.forEach((p) => {
    const pName = plat(p);
    const tagW = ctx.measureText(pName).width + 14;
    if (curLineWidth + tagW > innerW && curLine.length > 0) {
      tagLines.push(curLine);
      curLine = [{ p, pName, tagW }];
      curLineWidth = tagW + 4;
    } else {
      curLine.push({ p, pName, tagW });
      curLineWidth += tagW + 4;
    }
  });
  if (curLine.length) tagLines.push(curLine);
  elements.tagLines = tagLines;
  curH += tagLines.length * 28 + 7;

  // 4. 开播地点（自适应完整换行，避免截断）
  if (s.venue) {
    ctx.font = '13px "PingFang SC", sans-serif';
    const venueLines = wrapLines(ctx, `📍 ${s.venue}`, innerW);
    elements.venueLines = venueLines;
    curH += venueLines.length * 19 + 7;
  }

  // 5. 备注（自适应完整换行）
  if (s.remark) {
    ctx.font = '13px "PingFang SC", sans-serif';
    const remarkLines = wrapLines(ctx, `💬 ${s.remark}`, innerW);
    elements.remarkLines = remarkLines;
    curH += remarkLines.length * 19 + 7;
  }

  // 底部留白
  curH += 8;
  elements.cardH = Math.max(100, curH);
  return elements;
}

/**
 * 绘制周度排班海报
 * @param {Object} options
 * @param {string} options.title 标题
 * @param {string} options.periodRange 周期文字，如 "2026/10/05 - 2026/10/11"
 * @param {Array} options.weekDays [{ date, md, weekLabel, isToday, isWeekend }]
 * @param {Object} options.daySlots { [date]: [slot1, slot2...] }
 * @param {Array} [options.weekRows] 多周二维数组（时间段视图），每行 7 个元素，缺省日期为 null
 * @param {string} [options.periodPrefix] 周期前缀，默认「周度」
 * @returns {HTMLCanvasElement}
 */
export function generateWeekPoster({ title = '拾潮演示项目 · 直播排班表', periodRange = '', weekDays = [], daySlots = {}, weekRows = null, periodPrefix = '周度' }) {
  const scale = 2; // 2x Retina 高清
  const width = 1460;
  const paddingX = 26;
  const colGap = 10;
  const colWidth = Math.floor((width - paddingX * 2 - colGap * 6) / 7); // ~198px
  const cardW = colWidth - 14;
  const headerHeight = 110;
  const colHeaderHeight = 56;
  const footerHeight = 44;

  // 临时 canvas 用于预先精确计算文字尺寸与卡片高度
  const measureCanvas = document.createElement('canvas');
  const mCtx = measureCanvas.getContext('2d');

  // 支持多周渲染：weekRows 为空时退化为单周 [weekDays]
  const rows = (Array.isArray(weekRows) && weekRows.length) ? weekRows : [weekDays];

  // 计算每行每列的自适应高度
  const measuredRows = rows.map((row) => {
    let maxColContentHeight = 0;
    const days = (row || []).map((day) => {
      if (!day) return null; // 时间段视图首尾补白格
      const slots = daySlots[day.date] || [];
      let colH = 0;
      const measuredSlots = slots.map((s) => {
        const measured = measureSlotCard(mCtx, s, cardW);
        colH += measured.cardH + 10;
        return { ...s, ...measured };
      });
      maxColContentHeight = Math.max(maxColContentHeight, colH);
      return { ...day, measuredSlots };
    });
    return { days, bodyHeight: Math.max(rows.length > 1 ? 120 : 420, maxColContentHeight + 24) };
  });

  const rowGap = 16;
  const bodyTotalHeight = measuredRows.reduce((acc, r) => acc + colHeaderHeight + r.bodyHeight + rowGap, 0);
  const totalHeight = headerHeight + bodyTotalHeight + footerHeight;

  const canvas = document.createElement('canvas');
  canvas.width = width * scale;
  canvas.height = totalHeight * scale;
  const ctx = canvas.getContext('2d');
  ctx.scale(scale, scale);

  // 1. 全局柔和灰底
  ctx.fillStyle = '#F8FAFC';
  ctx.fillRect(0, 0, width, totalHeight);

  // 2. 头部品牌区域 (深蓝渐变 + 金色边)
  const grad = ctx.createLinearGradient(0, 0, width, 0);
  grad.addColorStop(0, '#1E293B');
  grad.addColorStop(0.5, '#0F172A');
  grad.addColorStop(1, '#1E293B');
  ctx.fillStyle = grad;
  ctx.fillRect(0, 0, width, headerHeight);

  // 优雅烫金色细装饰线
  ctx.fillStyle = '#C9A24B';
  ctx.fillRect(0, headerHeight - 4, width, 4);

  // 头部主标题
  ctx.fillStyle = '#FFFFFF';
  ctx.font = 'bold 30px "PingFang SC", "Microsoft YaHei", sans-serif';
  ctx.fillText(title, paddingX + 8, 48);

  // 周期
  ctx.fillStyle = '#94A3B8';
  ctx.font = '16px "PingFang SC", "Microsoft YaHei", sans-serif';
  ctx.fillText(`${periodPrefix}排班周期：${periodRange}`, paddingX + 8, 82);

  // 头部右侧提示
  ctx.textAlign = 'right';
  ctx.fillStyle = '#E2E8F0';
  ctx.font = '15px "PingFang SC", "Microsoft YaHei", sans-serif';
  ctx.fillText(`导出时间：${new Date().toLocaleString('zh-CN', { hour12: false })}`, width - paddingX - 8, 48);
  ctx.fillStyle = '#FBBF24';
  ctx.fillText('★ 请主播提前 15 分钟到场调试设备与对稿', width - paddingX - 8, 82);
  ctx.textAlign = 'left';

  // 3. 7 列排班网格（支持多周上下堆叠）
  let rowTop = headerHeight + 14;

  measuredRows.forEach((row) => {
    const gridTop = rowTop;
    const bodyHeight = row.bodyHeight;
    (row.days || []).forEach((day, i) => {
    if (!day) return; // 时间段视图首尾补白格不绘制
    const colX = paddingX + i * (colWidth + colGap);
    const slots = day.measuredSlots || [];
    const isWeekend = day.isWeekend != null ? day.isWeekend : i >= 5;

    // 列容器背景
    ctx.fillStyle = isWeekend ? '#F1F5F9' : '#FFFFFF';
    roundRect(ctx, colX, gridTop, colWidth, colHeaderHeight + bodyHeight, 8);
    ctx.fill();
    ctx.strokeStyle = day.isToday ? '#C9A24B' : '#E2E8F0';
    ctx.lineWidth = day.isToday ? 2 : 1;
    ctx.stroke();

    // 列头（周几 + 日期）
    ctx.fillStyle = day.isToday ? '#C9A24B' : (isWeekend ? '#E2E8F0' : '#F8FAFC');
    roundRect(ctx, colX, gridTop, colWidth, colHeaderHeight, 8);
    ctx.fill();

    // 星期与日期文字
    ctx.textAlign = 'center';
    ctx.fillStyle = day.isToday ? '#FFFFFF' : '#0F172A';
    ctx.font = 'bold 18px "PingFang SC", "Microsoft YaHei", sans-serif';
    ctx.fillText(day.weekLabel, colX + colWidth / 2, gridTop + 24);

    ctx.fillStyle = day.isToday ? '#FFFBEB' : '#64748B';
    ctx.font = '15px "PingFang SC", "Microsoft YaHei", sans-serif';
    ctx.fillText(day.md, colX + colWidth / 2, gridTop + 45);
    ctx.textAlign = 'left';

    // 列内排班卡片渲染
    let cardY = gridTop + colHeaderHeight + 10;

    if (!slots.length) {
      ctx.textAlign = 'center';
      ctx.fillStyle = '#94A3B8';
      ctx.font = '15px "PingFang SC", "Microsoft YaHei", sans-serif';
      ctx.fillText('— 休播 —', colX + colWidth / 2, cardY + 38);
      ctx.textAlign = 'left';
    } else {
      slots.forEach((s) => {
        const cardX = colX + 7;
        const cardH = s.cardH;

        // 卡片底色与投影质感
        ctx.fillStyle = '#FFFFFF';
        roundRect(ctx, cardX, cardY, cardW, cardH, 6);
        ctx.fill();
        ctx.strokeStyle = '#E2E8F0';
        ctx.lineWidth = 1;
        ctx.stroke();

        let innerY = cardY + 10;

        // 顶部时段条
        ctx.fillStyle = '#EEF2FF';
        roundRect(ctx, cardX + 6, innerY, cardW - 12, 30, 4);
        ctx.fill();
        ctx.fillStyle = '#4338CA';
        ctx.font = 'bold 15px "PingFang SC", sans-serif';
        ctx.textAlign = 'center';
        ctx.fillText(`${hm(s.start_at)} - ${hm(s.end_at)}`, cardX + cardW / 2, innerY + 21);
        ctx.textAlign = 'left';
        innerY += 30 + 9;

        // 主播名
        ctx.fillStyle = '#0F172A';
        ctx.font = 'bold 17px "PingFang SC", sans-serif';
        ctx.fillText(`主播：${s.anchor_name || '--'}`, cardX + 8, innerY + 17);
        innerY += 22 + 9;

        // 平台标签（折行绘制）
        if (s.tagLines && s.tagLines.length) {
          s.tagLines.forEach((line) => {
            let tagX = cardX + 8;
            line.forEach((item) => {
              const st = getPlatStyle(item.p);
              ctx.fillStyle = st.bg;
              roundRect(ctx, tagX, innerY, item.tagW, 24, 3);
              ctx.fill();
              ctx.strokeStyle = st.border;
              ctx.lineWidth = 1;
              ctx.stroke();

              ctx.fillStyle = st.text;
              ctx.font = '13px "PingFang SC", sans-serif';
              ctx.fillText(item.pName, tagX + 6, innerY + 17);
              tagX += item.tagW + 4;
            });
            innerY += 24 + 5;
          });
          innerY += 5;
        }

        // 开播地点（自适应多行，彻底避免遮挡）
        if (s.venueLines && s.venueLines.length) {
          ctx.fillStyle = '#475569';
          ctx.font = '13px "PingFang SC", sans-serif';
          s.venueLines.forEach((line) => {
            ctx.fillText(line, cardX + 8, innerY + 14);
            innerY += 19;
          });
          innerY += 5;
        }

        // 备注（自适应多行）
        if (s.remarkLines && s.remarkLines.length) {
          ctx.fillStyle = '#C2410C';
          ctx.font = '13px "PingFang SC", sans-serif';
          s.remarkLines.forEach((line) => {
            ctx.fillText(line, cardX + 8, innerY + 14);
            innerY += 19;
          });
        }

        cardY += cardH + 10;
      });
    }
    });
    rowTop += colHeaderHeight + row.bodyHeight + rowGap;
  });

  // 4. 底部右侧提示（左下角文案已完全去除）
  const footerY = totalHeight - 16;
  ctx.textAlign = 'right';
  ctx.fillStyle = '#94A3B8';
  ctx.font = '12px "PingFang SC", "Microsoft YaHei", sans-serif';
  ctx.fillText('如有排班冲突或请假，请提前联系运营负责人变更', width - paddingX - 8, footerY);
  ctx.textAlign = 'left';

  return canvas;
}

/**
 * 绘制月度排班海报
 * @param {Object} options
 * @param {string} options.title 标题
 * @param {string} options.monthLabel 如 "2026年10月"
 * @param {Array} options.monthDays 二维数组 [ [day1..day7], [week2]... ]
 * @param {Object} options.daySlots { [date]: [slot1, slot2...] }
 * @returns {HTMLCanvasElement}
 */
export function generateMonthPoster({ title = '拾潮演示项目 · 月度直播排班表', monthLabel = '', monthDays = [], daySlots = {} }) {
  const scale = 2; // 2x Retina
  const width = 1460;
  const paddingX = 26;
  const headerHeight = 110;
  const colHeaderHeight = 44;
  const cellWidth = Math.floor((width - paddingX * 2) / 7);
  const cellHeight = 120;
  const rowCount = monthDays.length || 5;
  const gridHeight = rowCount * cellHeight;
  const footerHeight = 44;
  const totalHeight = headerHeight + colHeaderHeight + gridHeight + footerHeight + 14;

  const canvas = document.createElement('canvas');
  canvas.width = width * scale;
  canvas.height = totalHeight * scale;
  const ctx = canvas.getContext('2d');
  ctx.scale(scale, scale);

  // 1. 全局背景
  ctx.fillStyle = '#F8FAFC';
  ctx.fillRect(0, 0, width, totalHeight);

  // 2. 头部品牌区域
  const grad = ctx.createLinearGradient(0, 0, width, 0);
  grad.addColorStop(0, '#1E293B');
  grad.addColorStop(0.5, '#0F172A');
  grad.addColorStop(1, '#1E293B');
  ctx.fillStyle = grad;
  ctx.fillRect(0, 0, width, headerHeight);

  // 金色装饰线
  ctx.fillStyle = '#C9A24B';
  ctx.fillRect(0, headerHeight - 4, width, 4);

  // 头部文字
  ctx.fillStyle = '#FFFFFF';
  ctx.font = 'bold 26px "PingFang SC", "Microsoft YaHei", sans-serif';
  ctx.fillText(title, paddingX + 8, 48);

  ctx.fillStyle = '#94A3B8';
  ctx.font = '14px "PingFang SC", "Microsoft YaHei", sans-serif';
  ctx.fillText(`排班月份：${monthLabel}`, paddingX + 8, 82);

  ctx.textAlign = 'right';
  ctx.fillStyle = '#E2E8F0';
  ctx.font = '13px "PingFang SC", "Microsoft YaHei", sans-serif';
  ctx.fillText(`导出时间：${new Date().toLocaleString('zh-CN', { hour12: false })}`, width - paddingX - 8, 48);
  ctx.fillStyle = '#FBBF24';
  ctx.fillText('★ 全月排班概览 · 实际开播以临近当周详细排班为准', width - paddingX - 8, 82);
  ctx.textAlign = 'left';

  // 3. 表头（周一到周日）
  const weekLabels = ['周一', '周二', '周三', '周四', '周五', '周六', '周日'];
  const gridTop = headerHeight + 12;

  weekLabels.forEach((label, i) => {
    const colX = paddingX + i * cellWidth;
    ctx.fillStyle = i >= 5 ? '#E2E8F0' : '#0F172A';
    roundRect(ctx, colX, gridTop, cellWidth - 4, colHeaderHeight, 6);
    ctx.fillStyle = i >= 5 ? '#F1F5F9' : '#FFFFFF';
    ctx.fill();
    ctx.strokeStyle = '#CBD5E1';
    ctx.lineWidth = 1;
    ctx.stroke();

    ctx.textAlign = 'center';
    ctx.fillStyle = i >= 5 ? '#DC2626' : '#1E293B';
    ctx.font = 'bold 15px "PingFang SC", sans-serif';
    ctx.fillText(label, colX + (cellWidth - 4) / 2, gridTop + 27);
    ctx.textAlign = 'left';
  });

  // 4. 日期单元格网格
  const cellsTop = gridTop + colHeaderHeight + 6;

  monthDays.forEach((week, r) => {
    week.forEach((day, c) => {
      const cellX = paddingX + c * cellWidth;
      const cellY = cellsTop + r * cellHeight;
      const slots = daySlots[day.date] || [];

      // 单元格背景
      ctx.fillStyle = !day.inMonth ? '#F8FAFC' : (day.isToday ? '#FEFCE8' : (c >= 5 ? '#FAFAFA' : '#FFFFFF'));
      roundRect(ctx, cellX, cellY, cellWidth - 4, cellHeight - 6, 6);
      ctx.fill();
      ctx.strokeStyle = day.isToday ? '#C9A24B' : (!day.inMonth ? '#E2E8F0' : '#CBD5E1');
      ctx.lineWidth = day.isToday ? 2 : 1;
      ctx.stroke();

      // 日期号
      ctx.fillStyle = !day.inMonth ? '#CBD5E1' : (day.isToday ? '#B45309' : (c >= 5 ? '#DC2626' : '#0F172A'));
      ctx.font = day.isToday ? 'bold 14px "PingFang SC", sans-serif' : '13px "PingFang SC", sans-serif';
      ctx.fillText(String(day.dayNum), cellX + 8, cellY + 20);

      if (day.isToday) {
        ctx.fillStyle = '#C9A24B';
        ctx.font = '11px "PingFang SC", sans-serif';
        ctx.fillText('今日', cellX + 30, cellY + 19);
      }

      // 排班摘要卡片（最多展示 2 场，多出的显示 +N 场）
      if (day.inMonth && slots.length) {
        let slotY = cellY + 30;
        slots.slice(0, 2).forEach((s) => {
          ctx.fillStyle = '#EEF2FF';
          roundRect(ctx, cellX + 6, slotY, cellWidth - 16, 28, 4);
          ctx.fill();

          ctx.fillStyle = '#3730A3';
          ctx.font = 'bold 11px "PingFang SC", sans-serif';
          ctx.fillText(`${hm(s.start_at)} ${s.anchor_name || '--'}`, cellX + 10, slotY + 18);

          const p = (s.platforms && s.platforms.length ? s.platforms[0] : s.platform) || '';
          if (p) {
            ctx.fillStyle = '#6366F1';
            ctx.font = '10px "PingFang SC", sans-serif';
            ctx.textAlign = 'right';
            ctx.fillText(plat(p), cellX + cellWidth - 14, slotY + 18);
            ctx.textAlign = 'left';
          }

          slotY += 32;
        });

        if (slots.length > 2) {
          ctx.fillStyle = '#64748B';
          ctx.font = '10px "PingFang SC", sans-serif';
          ctx.fillText(`共 ${slots.length} 场直播`, cellX + 10, cellY + cellHeight - 12);
        }
      }
    });
  });

  // 5. 底部右侧提示（左下角文案已完全去除）
  const footerY = totalHeight - 16;
  ctx.textAlign = 'right';
  ctx.fillStyle = '#94A3B8';
  ctx.font = '12px "PingFang SC", "Microsoft YaHei", sans-serif';
  ctx.fillText('实际开播时间以当周详细排班表为准', width - paddingX - 8, footerY);
  ctx.textAlign = 'left';

  return canvas;
}

/**
 * 触发下载 Canvas 生成的图片
 */
export function downloadCanvasImage(canvas, filename = '排班表.png') {
  const url = canvas.toDataURL('image/png');
  const a = document.createElement('a');
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  document.body.removeChild(a);
}
