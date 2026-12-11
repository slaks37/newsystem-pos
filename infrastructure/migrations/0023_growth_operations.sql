ALTER TABLE outlets ADD COLUMN growth_create_key TEXT;
CREATE UNIQUE INDEX growth_outlets_request ON outlets(merchant_id,growth_create_key);

CREATE TABLE growth_operation_goals (
    id TEXT PRIMARY KEY NOT NULL,
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    created_by TEXT NOT NULL REFERENCES users(id),
    idempotency_key TEXT NOT NULL,
    label TEXT NOT NULL CHECK(length(label) BETWEEN 1 AND 80),
    metric TEXT NOT NULL CHECK(metric IN ('outlet_expansion','stock_accuracy','team_training')),
    target_value INTEGER NOT NULL CHECK(target_value BETWEEN 1 AND 10000),
    starts_on TEXT NOT NULL,
    due_on TEXT NOT NULL CHECK(due_on>=starts_on),
    baseline_start TEXT NOT NULL,
    baseline_end TEXT NOT NULL CHECK(baseline_end<starts_on AND baseline_end>=baseline_start),
    created_at TEXT NOT NULL,
    archived_at TEXT,
    achieved_through TEXT,
    achieved_at TEXT,
    achievement_json TEXT,
    CHECK (
        (achieved_through IS NULL AND achieved_at IS NULL AND achievement_json IS NULL)
        OR (achieved_through IS NOT NULL AND achieved_at IS NOT NULL AND achievement_json IS NOT NULL
            AND achieved_through BETWEEN starts_on AND due_on AND json_valid(achievement_json)
            AND json_extract(achievement_json,'$.metric') IS metric)
    ),
    UNIQUE(merchant_id,idempotency_key)
);
CREATE INDEX growth_operation_goals_by_state
    ON growth_operation_goals(merchant_id,archived_at,created_at DESC,id);

CREATE TRIGGER growth_operation_history_immutable
BEFORE UPDATE OF achieved_through,achieved_at,achievement_json,archived_at ON growth_operation_goals
WHEN (OLD.achievement_json IS NOT NULL AND (
    NEW.achievement_json IS NOT OLD.achievement_json OR NEW.achieved_at IS NOT OLD.achieved_at
    OR NEW.achieved_through IS NOT OLD.achieved_through))
    OR (OLD.archived_at IS NOT NULL AND NEW.archived_at IS NOT OLD.archived_at)
BEGIN SELECT RAISE(ABORT,'growth_operation_history_immutable'); END;

CREATE TABLE academy_quiz_passes (
    learner_id TEXT NOT NULL REFERENCES users(id),
    lesson_id TEXT NOT NULL REFERENCES academy_lessons(id),
    first_passed_at TEXT NOT NULL,
    PRIMARY KEY(learner_id,lesson_id)
);
CREATE INDEX academy_passes_learner_time ON academy_quiz_passes(learner_id,first_passed_at);

INSERT INTO academy_quiz_passes(learner_id,lesson_id,first_passed_at)
SELECT p.learner_id,p.lesson_id,p.updated_at
FROM academy_progress p JOIN users u ON u.id=p.learner_id
WHERE p.quiz_passed=1 AND p.quiz_score_pct IS NOT NULL;

CREATE TRIGGER academy_first_pass_on_insert
AFTER INSERT ON academy_progress WHEN NEW.quiz_passed=1 AND NEW.quiz_score_pct IS NOT NULL
BEGIN
    INSERT INTO academy_quiz_passes(learner_id,lesson_id,first_passed_at)
    VALUES(NEW.learner_id,NEW.lesson_id,NEW.updated_at)
    ON CONFLICT(learner_id,lesson_id) DO NOTHING;
END;

CREATE TRIGGER academy_first_pass_on_update
AFTER UPDATE OF quiz_passed ON academy_progress WHEN NEW.quiz_passed=1 AND NEW.quiz_score_pct IS NOT NULL
BEGIN
    INSERT INTO academy_quiz_passes(learner_id,lesson_id,first_passed_at)
    VALUES(NEW.learner_id,NEW.lesson_id,NEW.updated_at)
    ON CONFLICT(learner_id,lesson_id) DO NOTHING;
END;

INSERT INTO academy_courses(id,slug,title,category,description,level,published,created_by,created_at,updated_at)
VALUES('starter-pos-ops','operasional-pos-dasar','Operasional POS Dasar','Operasional',
       'Latihan gratis untuk memulai shift, mencocokkan stok, dan menjaga ketepatan transaksi tim.','Pemula',
       1,'New System POS',strftime('%Y-%m-%dT%H:%M:%fZ','now'),strftime('%Y-%m-%dT%H:%M:%fZ','now'))
ON CONFLICT(slug) DO NOTHING;

INSERT INTO academy_lessons(id,course_id,slug,title,summary,body_markdown,access_level,sort_order,published,
                           quiz_json,passing_score_pct,published_at,updated_at)
SELECT 'starter-pos-shift',id,'shift-kasir','Buka dan tutup shift kasir',
       'Mulai dengan saldo yang benar dan cocokkan kas pada akhir shift.',
       'Hitung uang laci sebelum membuka shift. Catat saldo awal berdasarkan hitungan fisik. Gunakan akun sendiri supaya setiap transaksi dapat ditelusuri. Di akhir shift, hitung lagi uang laci dan catat selisih agar penanggung jawab bisa memeriksa penyebabnya.',
       'PUBLIC',1,1,
       '[{"id":"saldo-awal","prompt":"Apa sumber saldo awal shift?","options":["Perkiraan omzet hari ini","Uang fisik yang dihitung di laci","Saldo penjualan kemarin"],"correct_index":1},{"id":"tutup-shift","prompt":"Apa yang dilakukan jika kas fisik dan catatan POS berbeda?","options":["Catat selisih dan periksa penyebabnya","Hapus transaksi terakhir","Ubah saldo awal tanpa catatan"],"correct_index":0}]',70,
       strftime('%Y-%m-%dT%H:%M:%fZ','now'),strftime('%Y-%m-%dT%H:%M:%fZ','now')
FROM academy_courses WHERE id='starter-pos-ops'
ON CONFLICT(course_id,slug) DO NOTHING;

INSERT INTO academy_lessons(id,course_id,slug,title,summary,body_markdown,access_level,sort_order,published,
                           quiz_json,passing_score_pct,published_at,updated_at)
SELECT 'starter-pos-stock',id,'stok-opname','Cocokkan stok fisik',
       'Gunakan satuan yang benar dan catat selisih sebelum koreksi.',
       'Hitung persediaan fisik per produk dengan satuan yang tertera di POS. Masukkan jumlah hasil hitungan, termasuk nol jika produk habis. Jika stok berubah saat penghitungan, perbarui pemeriksaan sebelum memposting. Posting menyimpan bukti dan menyesuaikan saldo sesuai hitungan.',
       'PUBLIC',2,1,
       '[{"id":"jumlah-fisik","prompt":"Angka apa yang dimasukkan saat stok opname?","options":["Jumlah yang tampil di POS","Jumlah yang biasa dipesan","Hasil penghitungan fisik dengan satuan yang sesuai"],"correct_index":2},{"id":"cek-ulang","prompt":"Apa yang dilakukan saat transaksi mengubah stok di tengah penghitungan?","options":["Periksa ulang produk yang berubah sebelum posting","Ubah harga produk","Abaikan perubahan stok"],"correct_index":0}]',70,
       strftime('%Y-%m-%dT%H:%M:%fZ','now'),strftime('%Y-%m-%dT%H:%M:%fZ','now')
FROM academy_courses WHERE id='starter-pos-ops'
ON CONFLICT(course_id,slug) DO NOTHING;
