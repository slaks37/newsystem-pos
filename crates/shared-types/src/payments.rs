use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankTender {
    pub amount_idr: i64,
    pub reference: String,
}
