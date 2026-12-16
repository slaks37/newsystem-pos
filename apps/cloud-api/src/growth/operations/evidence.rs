use chrono::{Days, NaiveDate};
use newsystem_pos_domain::stock_accuracy;
use newsystem_pos_shared_types::{OperationEvidence, OperationMetric};
use serde::Deserialize;
use worker::{D1Database, D1PreparedStatement, D1Result};

use crate::{
    db::{d1_str, ApiFailure},
    growth_score::utc_start,
};

use super::super::first;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Window {
    pub metric: OperationMetric,
    pub from: NaiveDate,
    pub through: NaiveDate,
}

impl Window {
    pub(super) fn prepare(
        self,
        db: &D1Database,
        merchant: &str,
    ) -> Result<D1PreparedStatement, ApiFailure> {
        let sql = match self.metric {
            OperationMetric::OutletExpansion => "WITH openings AS MATERIALIZED (
                     SELECT o.id,o.created_at,
                         (SELECT s.accepted_at FROM sales_transactions s
                          WHERE s.merchant_id=o.merchant_id AND s.outlet_id=o.id
                            AND s.accepted_at>=o.created_at AND s.accepted_at<?3
                            AND s.grand_total_idr>s.tax_idr AND s.status='COMPLETED'
                            AND s.payment_verification='PAID_VERIFIED' AND s.reconciliation_required=0
                          ORDER BY s.accepted_at LIMIT 1) AS first_sale
                     FROM outlets o WHERE o.merchant_id=?1 AND o.created_at<?3
                 )
                 SELECT COUNT(*) AS registered_outlets, COUNT(first_sale) AS operating_outlets,
                     COUNT(CASE WHEN first_sale>=?2
                         AND id<>(SELECT id FROM openings ORDER BY created_at,id LIMIT 1)
                         THEN 1 END) AS new_outlets
                 FROM openings",
            OperationMetric::StockAccuracy => "WITH eligible AS MATERIALIZED (
                     SELECT id,outlet_id FROM products WHERE merchant_id=?1 AND active=1 AND created_at<?3
                 ), checks AS (
                     SELECT l.product_id,q.value=l.book_milli AS matches,
                         ROW_NUMBER() OVER (PARTITION BY l.product_id ORDER BY p.created_at DESC,p.id DESC) AS rank
                     FROM stocktakes s JOIN stocktake_postings p ON p.stocktake_id=s.id AND p.action='APPLIED'
                     JOIN stocktake_lines l ON l.stocktake_id=s.id
                     JOIN eligible e ON e.id=l.product_id AND e.outlet_id=s.outlet_id
                     JOIN json_each(s.counted_json) q ON q.key=l.product_id AND q.type='integer'
                     WHERE s.merchant_id=?1 AND p.created_at>=?2 AND p.created_at<?3
                 )
                 SELECT (SELECT COUNT(*) FROM eligible) AS eligible_products, COUNT(*) AS checked_products,
                     COUNT(CASE WHEN matches THEN 1 END) AS matching_products FROM checks WHERE rank=1",
            OperationMetric::TeamTraining => "SELECT COUNT(*) AS eligible_staff,
                     COUNT(CASE WHEN EXISTS (
                         SELECT 1 FROM academy_quiz_passes a WHERE a.learner_id=u.id
                           AND a.first_passed_at>=?2 AND a.first_passed_at<?3
                     ) THEN 1 END) AS trained_staff
                 FROM users u WHERE u.merchant_id=?1 AND u.active=1 AND u.role<>'owner' AND u.created_at<?3",
        };
        Ok(db.prepare(sql).bind(&[
            d1_str(merchant),
            d1_str(&utc_start(self.from)),
            d1_str(&utc_start(self.through + Days::new(1))),
        ])?)
    }

    pub(super) fn read(self, result: &D1Result) -> Result<OperationEvidence, ApiFailure> {
        let missing = || ApiFailure::internal("Bukti target operasional tidak tersedia");
        Ok(match self.metric {
            OperationMetric::OutletExpansion => {
                #[derive(Deserialize)]
                struct Row {
                    new_outlets: u64,
                    operating_outlets: u64,
                    registered_outlets: u64,
                }
                let row = first::<Row>(result)?.ok_or_else(missing)?;
                OperationEvidence::OutletExpansion {
                    new_outlets: row.new_outlets,
                    operating_outlets: row.operating_outlets,
                    registered_outlets: row.registered_outlets,
                }
            }
            OperationMetric::StockAccuracy => {
                #[derive(Deserialize)]
                struct Row {
                    eligible_products: u64,
                    checked_products: u64,
                    matching_products: u64,
                }
                let row = first::<Row>(result)?.ok_or_else(missing)?;
                let (minimum_products, accuracy_bps) = stock_accuracy(
                    row.eligible_products,
                    row.checked_products,
                    row.matching_products,
                );
                OperationEvidence::StockAccuracy {
                    eligible_products: row.eligible_products,
                    checked_products: row.checked_products,
                    matching_products: row.matching_products,
                    minimum_products,
                    accuracy_bps,
                }
            }
            OperationMetric::TeamTraining => {
                #[derive(Deserialize)]
                struct Row {
                    eligible_staff: u64,
                    trained_staff: u64,
                }
                let row = first::<Row>(result)?.ok_or_else(missing)?;
                OperationEvidence::TeamTraining {
                    eligible_staff: row.eligible_staff,
                    trained_staff: row.trained_staff,
                }
            }
        })
    }
}
