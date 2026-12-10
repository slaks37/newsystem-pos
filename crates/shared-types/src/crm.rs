use serde::{Deserialize, Serialize};

use crate::{Permission, Role};

pub fn can_manage_customers(role: Role) -> bool {
    role.has_permission(Permission::CatalogWrite) || role.has_permission(Permission::FinanceWrite)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomerContact {
    pub name: String,
    pub phone: Option<String>,
    pub member_code: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Customer {
    pub id: String,
    pub revision: i64,
    #[serde(flatten)]
    pub contact: CustomerContact,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomerPage {
    pub customers: Vec<Customer>,
    pub next_after: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveCustomer {
    pub idempotency_key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<i64>,
    #[serde(flatten)]
    pub contact: CustomerContact,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateReceivable {
    pub idempotency_key: String,
    pub customer_id: String,
    pub reference: String,
    pub amount_idr: i64,
    pub due_on: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomerReceivable {
    pub id: String,
    pub customer_id: String,
    pub customer_name: String,
    pub reference: String,
    pub amount_idr: i64,
    pub due_on: String,
    pub paid_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReceivablePage {
    pub receivables: Vec<CustomerReceivable>,
    pub next_after: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomerMembership {
    pub customer_id: String,
    pub member_code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LookupMembership {
    pub member_code: String,
}
