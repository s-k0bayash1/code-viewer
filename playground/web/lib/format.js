/** 金額を「¥1,234」の形にする */
export function formatPrice(value) {
  return `¥${Math.round(value).toLocaleString('ja-JP')}`;
}

/** 日付を「2026-01-31」の形にする */
export function formatDate(date) {
  return date.toISOString().slice(0, 10);
}
