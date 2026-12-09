//! Browser WASM IndexedDB local-first storage adapter for KarsaOS.
//! Persists catalog snapshots, durable offline transaction outbox, confirmed receipts,
//! applied event deduplication set, and bounded session metadata.

use karsa_shared_types::{AuthContextDto, ProductDto, SaleTransactionDto};
use karsa_sync_engine::OutboxRecord;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("indexeddb error: {0}")]
    IndexedDb(String),
    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),
    #[error("indexeddb is only available on wasm32 browser targets")]
    UnsupportedTarget,
}

#[cfg(target_arch = "wasm32")]
mod wasm_impl {
    use super::*;
    use rexie::{ObjectStore, Rexie, TransactionMode};
    use serde::{de::DeserializeOwned, Serialize};
    use wasm_bindgen::JsValue;

    const DB_NAME: &str = "karsa_os_local_v1";
    const DB_VERSION: u32 = 1;
    const STORE_META: &str = "kv_meta";
    const STORE_PRODUCTS: &str = "products";
    const STORE_OUTBOX: &str = "tx_outbox";
    const STORE_TRANSACTIONS: &str = "transactions";
    const STORE_EVENTS: &str = "applied_events";

    pub struct LocalStore {
        db: Rexie,
    }

    impl LocalStore {
        pub async fn open() -> Result<Self, StorageError> {
            // Best-effort request for persistent browser storage (non-blocking)
            request_persistent_storage_best_effort();

            let db = Rexie::builder(DB_NAME)
                .version(DB_VERSION)
                .add_object_store(ObjectStore::new(STORE_META))
                .add_object_store(ObjectStore::new(STORE_PRODUCTS))
                .add_object_store(ObjectStore::new(STORE_OUTBOX))
                .add_object_store(ObjectStore::new(STORE_TRANSACTIONS))
                .add_object_store(ObjectStore::new(STORE_EVENTS))
                .build()
                .await
                .map_err(|e| StorageError::IndexedDb(format!("{e:?}")))?;

            Ok(Self { db })
        }

        async fn put_json<T: Serialize>(
            &self,
            store_name: &str,
            key: &str,
            value: &T,
        ) -> Result<(), StorageError> {
            let json = serde_json::to_string(value)?;
            let tx = self
                .db
                .transaction(&[store_name], TransactionMode::ReadWrite)
                .map_err(|e| StorageError::IndexedDb(format!("{e:?}")))?;
            let store = tx
                .store(store_name)
                .map_err(|e| StorageError::IndexedDb(format!("{e:?}")))?;
            store
                .put(&JsValue::from_str(&json), Some(&JsValue::from_str(key)))
                .await
                .map_err(|e| StorageError::IndexedDb(format!("{e:?}")))?;
            tx.done()
                .await
                .map_err(|e| StorageError::IndexedDb(format!("{e:?}")))?;
            Ok(())
        }

        async fn get_json<T: DeserializeOwned>(
            &self,
            store_name: &str,
            key: &str,
        ) -> Result<Option<T>, StorageError> {
            let tx = self
                .db
                .transaction(&[store_name], TransactionMode::ReadOnly)
                .map_err(|e| StorageError::IndexedDb(format!("{e:?}")))?;
            let store = tx
                .store(store_name)
                .map_err(|e| StorageError::IndexedDb(format!("{e:?}")))?;
            let maybe_val = store
                .get(JsValue::from_str(key))
                .await
                .map_err(|e| StorageError::IndexedDb(format!("{e:?}")))?;
            let Some(val) = maybe_val else {
                return Ok(None);
            };
            let Some(s) = val.as_string() else {
                return Ok(None);
            };
            Ok(Some(serde_json::from_str(&s)?))
        }

        async fn get_all_json<T: DeserializeOwned>(
            &self,
            store_name: &str,
        ) -> Result<Vec<T>, StorageError> {
            let tx = self
                .db
                .transaction(&[store_name], TransactionMode::ReadOnly)
                .map_err(|e| StorageError::IndexedDb(format!("{e:?}")))?;
            let store = tx
                .store(store_name)
                .map_err(|e| StorageError::IndexedDb(format!("{e:?}")))?;
            let items = store
                .get_all(None, None)
                .await
                .map_err(|e| StorageError::IndexedDb(format!("{e:?}")))?;
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                if let Some(s) = item.as_string() {
                    out.push(serde_json::from_str(&s)?);
                }
            }
            Ok(out)
        }

        async fn delete_key(&self, store_name: &str, key: &str) -> Result<(), StorageError> {
            let tx = self
                .db
                .transaction(&[store_name], TransactionMode::ReadWrite)
                .map_err(|e| StorageError::IndexedDb(format!("{e:?}")))?;
            let store = tx
                .store(store_name)
                .map_err(|e| StorageError::IndexedDb(format!("{e:?}")))?;
            store
                .delete(JsValue::from_str(key))
                .await
                .map_err(|e| StorageError::IndexedDb(format!("{e:?}")))?;
            tx.done()
                .await
                .map_err(|e| StorageError::IndexedDb(format!("{e:?}")))?;
            Ok(())
        }

        // ---- Session & Sync Metadata ----

        pub async fn save_auth(&self, auth: &AuthContextDto) -> Result<(), StorageError> {
            self.put_json(STORE_META, "auth_session", auth).await
        }

        pub async fn load_auth(&self) -> Result<Option<AuthContextDto>, StorageError> {
            self.get_json(STORE_META, "auth_session").await
        }

        fn shift_key(auth: &AuthContextDto) -> String {
            format!(
                "active_cashier_shift:{}:{}:{}",
                auth.merchant_id, auth.outlet_id, auth.user_id
            )
        }

        pub async fn load_active_cashier_shift(
            &self,
            auth: &AuthContextDto,
        ) -> Result<Option<String>, StorageError> {
            self.get_json(STORE_META, &Self::shift_key(auth)).await
        }

        pub async fn save_active_cashier_shift(
            &self,
            auth: &AuthContextDto,
            id: Option<&String>,
        ) -> Result<(), StorageError> {
            let key = Self::shift_key(auth);
            match id {
                Some(value) => self.put_json(STORE_META, &key, value).await,
                None => self.delete_key(STORE_META, &key).await,
            }
        }

        pub async fn clear_auth_only(&self) -> Result<(), StorageError> {
            self.delete_key(STORE_META, "auth_session").await
        }

        pub async fn save_cursor(
            &self,
            outlet_seq: i64,
            last_sync_at: &str,
        ) -> Result<(), StorageError> {
            self.put_json(STORE_META, "last_outlet_seq", &outlet_seq)
                .await?;
            self.put_json(STORE_META, "last_sync_at", &last_sync_at.to_string())
                .await
        }

        pub async fn load_cursor(&self) -> Result<(i64, Option<String>), StorageError> {
            let seq = self
                .get_json::<i64>(STORE_META, "last_outlet_seq")
                .await?
                .unwrap_or(0);
            let ts = self.get_json::<String>(STORE_META, "last_sync_at").await?;
            Ok((seq, ts))
        }

        pub async fn next_local_seq(&self) -> Result<i64, StorageError> {
            let cur = self
                .get_json::<i64>(STORE_META, "local_seq")
                .await?
                .unwrap_or(0);
            let next = cur + 1;
            self.put_json(STORE_META, "local_seq", &next).await?;
            Ok(next)
        }

        pub async fn save_lang(&self, lang: &str) -> Result<(), StorageError> {
            self.put_json(STORE_META, "lang", &lang.to_string()).await
        }

        pub async fn load_lang(&self) -> Result<String, StorageError> {
            Ok(self
                .get_json::<String>(STORE_META, "lang")
                .await?
                .unwrap_or_else(|| "id".to_string()))
        }

        // ---- Product Catalog ----

        pub async fn replace_catalog(&self, products: &[ProductDto]) -> Result<(), StorageError> {
            let tx = self
                .db
                .transaction(&[STORE_PRODUCTS], TransactionMode::ReadWrite)
                .map_err(|e| StorageError::IndexedDb(format!("{e:?}")))?;
            let store = tx
                .store(STORE_PRODUCTS)
                .map_err(|e| StorageError::IndexedDb(format!("{e:?}")))?;
            store
                .clear()
                .await
                .map_err(|e| StorageError::IndexedDb(format!("{e:?}")))?;
            for p in products {
                let json = serde_json::to_string(p)?;
                store
                    .put(&JsValue::from_str(&json), Some(&JsValue::from_str(&p.id)))
                    .await
                    .map_err(|e| StorageError::IndexedDb(format!("{e:?}")))?;
            }
            tx.done()
                .await
                .map_err(|e| StorageError::IndexedDb(format!("{e:?}")))?;
            Ok(())
        }

        pub async fn upsert_product(&self, product: &ProductDto) -> Result<(), StorageError> {
            self.put_json(STORE_PRODUCTS, &product.id, product).await
        }

        pub async fn list_products(&self) -> Result<Vec<ProductDto>, StorageError> {
            let mut items = self.get_all_json::<ProductDto>(STORE_PRODUCTS).await?;
            items.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
            Ok(items)
        }

        // ---- Durable Transaction Outbox ----

        pub async fn put_outbox(&self, record: &OutboxRecord) -> Result<(), StorageError> {
            self.put_json(STORE_OUTBOX, &record.id, record).await
        }

        /// Commit the pending transaction and its local receipt together.
        pub async fn record_local_sale(&self, record: &OutboxRecord) -> Result<(), StorageError> {
            let pending = serde_json::to_string(record)?;
            let receipt = serde_json::to_string(&record.local_receipt_preview)?;
            let key = JsValue::from_str(&record.id);
            let tx = self
                .db
                .transaction(
                    &[STORE_OUTBOX, STORE_TRANSACTIONS],
                    TransactionMode::ReadWrite,
                )
                .map_err(|e| StorageError::IndexedDb(format!("{e:?}")))?;
            let result = async {
                tx.store(STORE_OUTBOX)?
                    .put(&JsValue::from_str(&pending), Some(&key))
                    .await?;
                tx.store(STORE_TRANSACTIONS)?
                    .put(&JsValue::from_str(&receipt), Some(&key))
                    .await?;
                Ok::<(), rexie::Error>(())
            }
            .await;
            if let Err(error) = result {
                let _ = tx.abort().await;
                return Err(StorageError::IndexedDb(format!("{error:?}")));
            }
            tx.done()
                .await
                .map_err(|e| StorageError::IndexedDb(format!("{e:?}")))?;
            Ok(())
        }

        /// Remove the queued sale only when its authoritative receipt is durable.
        pub async fn acknowledge_sale(
            &self,
            receipt: &SaleTransactionDto,
        ) -> Result<(), StorageError> {
            let json = serde_json::to_string(receipt)?;
            let key = JsValue::from_str(&receipt.id);
            let tx = self
                .db
                .transaction(
                    &[STORE_OUTBOX, STORE_TRANSACTIONS],
                    TransactionMode::ReadWrite,
                )
                .map_err(|e| StorageError::IndexedDb(format!("{e:?}")))?;
            let result = async {
                tx.store(STORE_TRANSACTIONS)?
                    .put(&JsValue::from_str(&json), Some(&key))
                    .await?;
                tx.store(STORE_OUTBOX)?.delete(key).await?;
                Ok::<(), rexie::Error>(())
            }
            .await;
            if let Err(error) = result {
                let _ = tx.abort().await;
                return Err(StorageError::IndexedDb(format!("{error:?}")));
            }
            tx.done()
                .await
                .map_err(|e| StorageError::IndexedDb(format!("{e:?}")))?;
            Ok(())
        }

        pub async fn list_outbox(&self) -> Result<Vec<OutboxRecord>, StorageError> {
            let mut items = self.get_all_json::<OutboxRecord>(STORE_OUTBOX).await?;
            items.sort_by_key(|r| r.local_seq);
            Ok(items)
        }

        // ---- Local Transaction History & Receipts ----

        pub async fn put_transaction(
            &self,
            tx_dto: &SaleTransactionDto,
        ) -> Result<(), StorageError> {
            self.put_json(STORE_TRANSACTIONS, &tx_dto.id, tx_dto).await
        }

        pub async fn list_transactions(&self) -> Result<Vec<SaleTransactionDto>, StorageError> {
            let mut items = self
                .get_all_json::<SaleTransactionDto>(STORE_TRANSACTIONS)
                .await?;
            items.sort_by(|a, b| b.client_created_at.cmp(&a.client_created_at));
            Ok(items)
        }

        // ---- Applied Event Deduplication ----

        pub async fn has_applied_event(&self, event_id: &str) -> Result<bool, StorageError> {
            Ok(self
                .get_json::<bool>(STORE_EVENTS, event_id)
                .await?
                .is_some())
        }

        pub async fn mark_event_applied(&self, event_id: &str) -> Result<(), StorageError> {
            self.put_json(STORE_EVENTS, event_id, &true).await
        }

        /// Reset merchant-scoped caches ONLY when switching merchants and outbox is verified empty.
        pub async fn clear_all_for_switch(&self) -> Result<(), StorageError> {
            let stores = [
                STORE_META,
                STORE_PRODUCTS,
                STORE_OUTBOX,
                STORE_TRANSACTIONS,
                STORE_EVENTS,
            ];
            let tx = self
                .db
                .transaction(&stores, TransactionMode::ReadWrite)
                .map_err(|e| StorageError::IndexedDb(format!("{e:?}")))?;
            for s in stores {
                tx.store(s)
                    .map_err(|e| StorageError::IndexedDb(format!("{e:?}")))?
                    .clear()
                    .await
                    .map_err(|e| StorageError::IndexedDb(format!("{e:?}")))?;
            }
            tx.done()
                .await
                .map_err(|e| StorageError::IndexedDb(format!("{e:?}")))?;
            Ok(())
        }
    }

    fn request_persistent_storage_best_effort() {
        if let Some(win) = web_sys::window() {
            let storage = win.navigator().storage();
            if let Ok(promise) = storage.persist() {
                wasm_bindgen_futures::spawn_local(async move {
                    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
                });
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub use wasm_impl::LocalStore;

#[cfg(not(target_arch = "wasm32"))]
pub struct LocalStore;

#[cfg(not(target_arch = "wasm32"))]
impl LocalStore {
    pub async fn open() -> Result<Self, StorageError> {
        Err(StorageError::UnsupportedTarget)
    }

    pub async fn load_auth(&self) -> Result<Option<AuthContextDto>, StorageError> {
        Err(StorageError::UnsupportedTarget)
    }

    pub async fn list_products(&self) -> Result<Vec<ProductDto>, StorageError> {
        Err(StorageError::UnsupportedTarget)
    }

    pub async fn list_outbox(&self) -> Result<Vec<OutboxRecord>, StorageError> {
        Err(StorageError::UnsupportedTarget)
    }

    pub async fn list_transactions(&self) -> Result<Vec<SaleTransactionDto>, StorageError> {
        Err(StorageError::UnsupportedTarget)
    }
}
