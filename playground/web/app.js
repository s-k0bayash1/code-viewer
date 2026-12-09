import { formatPrice as price, formatDate } from './lib/format.js';
import * as legacy from './legacy/format.js';

const TAX = 0.1;

export function checkout(items, { coupon = null } = {}) {
  let total = 0;
  for (const item of items) {
    total += item.price * (1 + TAX);
  }
  if (coupon) total -= coupon.amount;
  return `${price(total)} (${formatDate(new Date())}) ${legacy.formatPrice(total)}`;
}
