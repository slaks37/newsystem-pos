use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankTender {
    pub amount_idr: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub full_method: Option<super::PaymentMethod>,
    pub reference: String,
}

impl BankTender {
    pub fn method_code(&self) -> &'static str {
        use super::PaymentMethod::*;
        match self.full_method {
            Some(QrisStaticManual) => "QRIS_STATIC_MANUAL",
            Some(BankTransfer) => "BANK_TRANSFER",
            Some(Card) => "CARD",
            Some(EWallet) => "E_WALLET",
            None => "SPLIT",
            _ => "INVALID",
        }
    }
}
