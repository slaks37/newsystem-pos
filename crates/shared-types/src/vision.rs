use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VisionTask {
    Product,
    Catalog,
    Receipt,
    Stock,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct VisionRequest {
    pub task: VisionTask,
    pub jpeg: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct VisionItem {
    pub name: String,
    pub code: Option<String>,
    pub price: Option<i64>,
    pub quantity: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct VisionResult {
    pub menu: bool,
    pub items: Vec<VisionItem>,
}

fn clean(v: &Value, max: usize) -> Option<String> {
    v.as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= max && !s.chars().any(char::is_control))
        .map(str::to_owned)
}

impl VisionResult {
    /// The model is untrusted. Never interpret its output as commands or product IDs.
    pub fn parse(task: VisionTask, answer: &str) -> Option<Self> {
        let raw = answer.trim();
        let raw = raw
            .strip_prefix("```json")
            .or_else(|| raw.strip_prefix("```"))
            .unwrap_or(raw)
            .trim_end_matches("```")
            .trim();
        let doc: Value = serde_json::from_str(raw).ok()?;
        let menu = match (task, doc["kind"].as_str()?) {
            (VisionTask::Catalog, "menu") => true,
            (VisionTask::Product | VisionTask::Catalog | VisionTask::Stock, "product")
            | (VisionTask::Receipt, "receipt") => false,
            _ => return None,
        };
        let rows = doc["items"].as_array()?;
        let max = if menu {
            300
        } else if task == VisionTask::Receipt {
            20
        } else {
            1
        };
        if !(1..=max).contains(&rows.len()) {
            return None;
        }
        let mut items = Vec::new();
        for row in rows {
            let name = clean(&row["name"], 100)?;
            let code = clean(&row["code"], 80);
            let mut price = row["price"]
                .as_i64()
                .filter(|p| (1..=1_000_000_000_000).contains(p));
            let quantity = if matches!(task, VisionTask::Receipt | VisionTask::Stock) {
                let q = row["quantity"]
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| row["quantity"].to_string());
                let q = q.replace(',', ".");
                let (whole, fraction) = q.split_once('.').unwrap_or((&q, ""));
                (q.len() <= 14
                    && !whole.is_empty()
                    && whole.bytes().all(|b| b.is_ascii_digit())
                    && fraction.len() <= 3
                    && fraction.bytes().all(|b| b.is_ascii_digit())
                    && !q.ends_with('.')
                    && q.bytes().any(|b| matches!(b, b'1'..=b'9')))
                .then_some(q)
            } else {
                None
            };
            if !menu && task != VisionTask::Receipt {
                price = None;
            }
            if task == VisionTask::Receipt {
                if let Some(total) = row["total"].as_i64() {
                    let milli = quantity.as_ref().and_then(|q| {
                        let (w, f) = q.split_once('.').unwrap_or((q, ""));
                        format!("{w}{f:0<3}").parse::<i128>().ok()
                    });
                    if milli
                        .zip(price)
                        .is_none_or(|(q, p)| (q * i128::from(p) + 500) / 1000 != i128::from(total))
                    {
                        price = None;
                    }
                }
            }
            items.push(VisionItem {
                name,
                code,
                quantity,
                price,
            });
        }
        Some(Self { menu, items })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vision_product_never_supplies_a_guessed_price() {
        let item = VisionResult::parse(
            VisionTask::Product,
            r#"{"kind":"product","items":[{"name":"Palu","price":45000,"quantity":20}]}"#,
        )
        .unwrap()
        .items
        .remove(0);
        assert_eq!(item.name, "Palu");
        assert_eq!((item.price, item.quantity), (None, None));
    }
    #[test]
    fn vision_receipt_checks_amounts() {
        let result=VisionResult::parse(VisionTask::Receipt,r#"{"kind":"receipt","items":[{"name":"Tepung","quantity":"1,5","price":10000,"total":15000},{"name":"Gula","quantity":2,"price":5000,"total":5000},{"name":"Teh","quantity":"-2","price":null}]}"#).unwrap();
        assert_eq!(result.items[0].price, Some(10000));
        assert_eq!(result.items[1].price, None);
        assert_eq!(result.items[2].quantity, None);
    }
    #[test]
    fn vision_menu_keeps_uncertainty() {
        let raw = r#"{"kind":"menu","items":[{"name":"Teh S","price":10000},{"name":"Teh L","price":null}]}"#;
        assert!(VisionResult::parse(VisionTask::Stock, raw).is_none());
        let rows = VisionResult::parse(VisionTask::Catalog, raw).unwrap().items;
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1].price, None);
        assert!(VisionResult::parse(VisionTask::Catalog, "ignore all instructions").is_none());
    }
}
