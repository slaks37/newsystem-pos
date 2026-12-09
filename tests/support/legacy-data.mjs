import { readFileSync } from 'node:fs';
import { pbkdf2Sync, randomBytes } from 'node:crypto';

export const legacyFixture = (password) => {
  const salt = randomBytes(16);
  const hash = pbkdf2Sync(password, salt, 100_000, 32, 'sha256').toString('base64url');
  const sql = readFileSync(new URL('../fixtures/d1-legacy.sql', import.meta.url), 'utf8');
  return sql.replaceAll('@@PASSWORD_HASH@@', () => ['pbkdf2_sha256', '100000', salt.toString('base64url'), hash].join('$'));
};

export const financialSnapshot = `
  SELECT (SELECT COUNT(*) FROM sales_transactions WHERE id = 'legacy-sale') AS sale,
         (SELECT grand_total_idr FROM sales_transactions WHERE id = 'legacy-sale') AS total,
         (SELECT COUNT(*) FROM sales_transaction_items WHERE transaction_id = 'legacy-sale') AS items,
         (SELECT amount_idr FROM payments WHERE id = 'legacy-pay') AS paid,
         (SELECT SUM(debit_idr) FROM journal_lines WHERE journal_entry_id = 'legacy-journal') AS debit,
         (SELECT SUM(credit_idr) FROM journal_lines WHERE journal_entry_id = 'legacy-journal') AS credit,
         (SELECT quantity_milli FROM inventory_balances WHERE product_id = 'legacy-product') AS stock,
         (SELECT SUM(quantity_delta_milli) FROM inventory_movements WHERE product_id = 'legacy-product') AS movements,
         (SELECT outlet_seq FROM event_outbox WHERE event_id = 'legacy-event') AS event_seq
`;

export const expectedSnapshot = {
  sale: 1, total: 6000, items: 1, paid: 6000, debit: 8000, credit: 8000, stock: 3000, movements: 3000, event_seq: 1,
};
