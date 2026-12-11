import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { DatabaseSync } from 'node:sqlite';
import { expectedSnapshot, financialSnapshot, legacyFixture } from '../support/legacy-data.mjs';

const db = new DatabaseSync(':memory:');
const migrations = new URL('../../infrastructure/migrations/', import.meta.url);
function migrate(name) {
  db.exec(readFileSync(new URL(name, migrations), 'utf8'));
}
migrate('0001_initial_schema.sql');
migrate('0002_ecosystem_platform.sql');
db.exec(legacyFixture('LocalFixtureOnly-2026!'));
db.exec(`
  INSERT INTO academy_courses(id,slug,title,category,description,published,created_by,created_at,updated_at)
  VALUES ('legacy-course','legacy-course','Pelatihan lama','Tim','Materi lama',1,'Fixture','2026-01-01T00:00:00Z','2026-01-01T00:00:00Z');
  INSERT INTO academy_lessons(id,course_id,slug,title,summary,body_markdown,published,updated_at)
  VALUES ('legacy-lesson','legacy-course','legacy-lesson','Kuis lama','Uji','Materi lama',1,'2026-01-01T00:00:00Z');
  INSERT INTO academy_progress(id,learner_id,course_id,lesson_id,completed,quiz_score_pct,quiz_passed,updated_at)
  VALUES ('legacy-progress','legacy-cashier','legacy-course','legacy-lesson',1,80,1,'2026-01-02T00:00:00Z');
`);
assert.deepEqual({ ...db.prepare(financialSnapshot).get() }, expectedSnapshot);
for (const name of readdirSync(migrations).filter(name => /^\d{4}_.*\.sql$/.test(name)).sort().slice(2)) {
  migrate(name);
}
assert.deepEqual({ ...db.prepare(financialSnapshot).get() }, expectedSnapshot);
assert.equal(db.prepare("SELECT mfa_enrolled FROM platform_users WHERE id = 'legacy-owner'").get().mfa_enrolled, 0);
assert.ok(db.prepare("SELECT revoked_at FROM platform_sessions WHERE id = 'legacy-session'").get().revoked_at);
assert.equal(db.prepare('SELECT singleton FROM platform_bootstrap').get().singleton, 1);
assert.equal(db.prepare("SELECT integrity_mac FROM privileged_access_logs WHERE id = 'legacy-log'").get().integrity_mac, null);
assert.throws(() => db.exec("UPDATE privileged_access_logs SET purpose = 'something else'"), /privileged_audit_append_only/);
assert.throws(() => db.exec('DELETE FROM privileged_access_logs'), /privileged_audit_append_only/);
const legacyPass = db.prepare("SELECT first_passed_at FROM academy_quiz_passes WHERE learner_id='legacy-cashier' AND lesson_id='legacy-lesson'");
assert.equal(legacyPass.get().first_passed_at, '2026-01-02T00:00:00Z');
db.exec("UPDATE academy_progress SET quiz_passed=0,quiz_score_pct=30 WHERE id='legacy-progress'");
db.exec("UPDATE academy_progress SET quiz_passed=1,quiz_score_pct=100,updated_at='2026-01-03T00:00:00Z' WHERE id='legacy-progress'");
assert.equal(legacyPass.get().first_passed_at, '2026-01-02T00:00:00Z');
assert.deepEqual(db.prepare('PRAGMA foreign_key_check').all(), []);
db.close();
console.log('Legacy upgrade preserved the sale, line items, payment, balance, inventory ledger, outbox and audit. Old platform sessions were revoked.');
