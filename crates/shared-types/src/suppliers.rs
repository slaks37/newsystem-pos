use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SupplierContact {
    pub name: String,
    pub contact_name: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Supplier {
    pub id: String,
    pub code: String,
    #[serde(flatten)]
    pub contact: SupplierContact,
    pub active: bool,
    pub revision: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SupplierPage {
    pub suppliers: Vec<Supplier>,
    pub next_after_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateSupplier {
    pub idempotency_key: String,
    pub code: String,
    #[serde(flatten)]
    pub contact: SupplierContact,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateSupplier {
    pub idempotency_key: String,
    pub revision: i64,
    pub active: bool,
    #[serde(flatten)]
    pub contact: SupplierContact,
}
