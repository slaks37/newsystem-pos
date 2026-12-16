use serde::{Deserialize, Serialize};

use crate::SaleLineInputDto;

pub const MAX_HELD_CARTS: usize = 50;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeldCartVersion {
    pub id: String,
    pub revision: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeldCart {
    pub version: HeldCartVersion,
    pub label: String,
    pub items: Vec<SaleLineInputDto>,
    pub tax_bps: i32,
    pub saved_at: String,
}
