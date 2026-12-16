//! Browser WASM IndexedDB local-first storage adapter for New System POS.
//! Persists catalog snapshots, durable offline transaction outbox, confirmed receipts,
//! applied event deduplication set, and bounded session metadata.

use newsystem_pos_shared_types::{AuthContextDto, ProductDto, SaleTransactionDto};
use newsystem_pos_sync_engine::OutboxRecord;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("indexeddb error: {0}")]
    IndexedDb(String),
    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),
    #[error("Keranjang sudah berubah, dibayar, atau dibatalkan. Muat ulang daftar keranjang.")]
    HeldCartChanged,
    #[error("Maksimal 50 keranjang tertahan per kasir pada browser ini.")]
    HeldCartLimit,
    #[error("indexeddb is only available on wasm32 browser targets")]
    UnsupportedTarget,
}

#[cfg(target_arch = "wasm32")]
mod wasm_impl {
    use super::*;
    use newsystem_pos_shared_types::{HeldCart, HeldCartVersion, MAX_HELD_CARTS};
    use rexie::{ObjectStore, Rexie, Store, TransactionMode};
    use serde::{de::DeserializeOwned, Serialize};
    use wasm_bindgen::JsValue;

    #[wasm_bindgen::prelude::wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_name = newSystemPosDatabase, js_namespace = globalThis)]
        fn database_name() -> String;
    }

    const DB_VERSION: u32 = 1;
    const STORE_META: &str = "kv_meta";
    const STORE_PRODUCTS: &str = "products";
    const STORE_OUTBOX: &str = "tx_outbox";
    const STORE_TRANSACTIONS: &str = "transactions";
    const STORE_EVENTS: &str = "applied_events";
    const HELD_CART_PREFIX: &str = "held_carts:";

    impl From<rexie::Error> for StorageError {
        fn from(error: rexie::Error) -> Self {
            Self::IndexedDb(format!("{error:?}"))
        }
    }

    pub struct LocalStore {
        db: Rexie,
    }

    impl LocalStore {
        pub async fn open() -> Result<Self, StorageError> {
            // Best-effort request for persistent browser storage (non-blocking)
            request_persistent_storage_best_effort();

            let db = Rexie::builder(&database_name())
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

        fn held_cart_key(auth: &AuthContextDto) -> JsValue {
            JsValue::from_str(&format!(
                "{HELD_CART_PREFIX}{}:{}:{}",
                auth.merchant_id, auth.outlet_id, auth.user_id
            ))
        }

        async fn read_held_carts(
            store: &Store,
            key: &JsValue,
        ) -> Result<Vec<HeldCart>, StorageError> {
            let Some(value) = store.get(key.clone()).await? else {
                return Ok(Vec::new());
            };
            let raw = value
                .as_string()
                .ok_or_else(|| StorageError::IndexedDb("Invalid held carts value".into()))?;
            Ok(serde_json::from_str(&raw)?)
        }

        pub async fn list_held_carts(
            &self,
            auth: &AuthContextDto,
        ) -> Result<Vec<HeldCart>, StorageError> {
            let transaction = self
                .db
                .transaction(&[STORE_META], TransactionMode::ReadOnly)?;
            let store = transaction.store(STORE_META)?;
            Self::read_held_carts(&store, &Self::held_cart_key(auth)).await
        }

        async fn change_held_carts(
            &self,
            auth: &AuthContextDto,
            edit: impl FnOnce(&mut Vec<HeldCart>) -> Result<(), StorageError>,
        ) -> Result<(), StorageError> {
            let transaction = self
                .db
                .transaction(&[STORE_META], TransactionMode::ReadWrite)?;
            let result = async {
                let store = transaction.store(STORE_META)?;
                let key = Self::held_cart_key(auth);
                let mut carts = Self::read_held_carts(&store, &key).await?;
                edit(&mut carts)?;
                store
                    .put(
                        &JsValue::from_str(&serde_json::to_string(&carts)?),
                        Some(&key),
                    )
                    .await?;
                Ok::<_, StorageError>(())
            }
            .await;
            if let Err(error) = result {
                let _ = transaction.abort().await;
                return Err(error);
            }
            transaction.done().await?;
            Ok(())
        }

        pub async fn save_held_cart(
            &self,
            auth: &AuthContextDto,
            mut cart: HeldCart,
        ) -> Result<(), StorageError> {
            self.change_held_carts(auth, |carts| {
                let existing = carts
                    .iter()
                    .position(|saved| saved.version.id == cart.version.id);
                if let Some(index) = existing {
                    if carts[index].version != cart.version {
                        return Err(StorageError::HeldCartChanged);
                    }
                    carts.remove(index);
                } else if cart.version.revision != 0 {
                    return Err(StorageError::HeldCartChanged);
                } else if carts.len() >= MAX_HELD_CARTS {
                    return Err(StorageError::HeldCartLimit);
                }
                cart.version.revision = cart
                    .version
                    .revision
                    .checked_add(1)
                    .ok_or(StorageError::HeldCartChanged)?;
                carts.insert(0, cart);
                Ok(())
            })
            .await
        }

        pub async fn cancel_held_cart(
            &self,
            auth: &AuthContextDto,
            version: &HeldCartVersion,
        ) -> Result<(), StorageError> {
            self.change_held_carts(auth, |carts| {
                let index = carts
                    .iter()
                    .position(|cart| &cart.version == version)
                    .ok_or(StorageError::HeldCartChanged)?;
                carts.remove(index);
                Ok(())
            })
            .await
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
            self.persist_local_sale(record, None).await
        }

        /// Consume the saved cart in the same IndexedDB transaction as checkout.
        pub async fn record_held_sale(
            &self,
            auth: &AuthContextDto,
            version: &HeldCartVersion,
            record: &OutboxRecord,
        ) -> Result<(), StorageError> {
            if record.id != version.id
                || record.command.held_cart_id.as_deref() != Some(version.id.as_str())
            {
                return Err(StorageError::HeldCartChanged);
            }
            self.persist_local_sale(record, Some((auth, version))).await
        }

        async fn persist_local_sale(
            &self,
            record: &OutboxRecord,
            held: Option<(&AuthContextDto, &HeldCartVersion)>,
        ) -> Result<(), StorageError> {
            let pending = serde_json::to_string(record)?;
            let receipt = serde_json::to_string(&record.local_receipt_preview)?;
            let key = JsValue::from_str(&record.id);
            let stores: &[&str] = if held.is_some() {
                &[STORE_META, STORE_OUTBOX, STORE_TRANSACTIONS]
            } else {
                &[STORE_OUTBOX, STORE_TRANSACTIONS]
            };
            let tx = self.db.transaction(stores, TransactionMode::ReadWrite)?;
            let result = async {
                if let Some((auth, version)) = held {
                    let store = tx.store(STORE_META)?;
                    let held_key = Self::held_cart_key(auth);
                    let mut carts = Self::read_held_carts(&store, &held_key).await?;
                    let row = carts
                        .iter()
                        .position(|cart| &cart.version == version)
                        .ok_or(StorageError::HeldCartChanged)?;
                    carts.remove(row);
                    store
                        .put(
                            &JsValue::from_str(&serde_json::to_string(&carts)?),
                            Some(&held_key),
                        )
                        .await?;
                }
                tx.store(STORE_OUTBOX)?
                    .put(&JsValue::from_str(&pending), Some(&key))
                    .await?;
                tx.store(STORE_TRANSACTIONS)?
                    .put(&JsValue::from_str(&receipt), Some(&key))
                    .await?;
                Ok::<_, StorageError>(())
            }
            .await;
            if let Err(error) = result {
                let _ = tx.abort().await;
                return Err(error);
            }
            tx.done().await?;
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
            for name in stores {
                let store = tx.store(name)?;
                if name == STORE_META {
                    // Held carts are explicitly bound to merchant, outlet and cashier.
                    for key in store.get_all_keys(None, None).await? {
                        if !key
                            .as_string()
                            .is_some_and(|key| key.starts_with(HELD_CART_PREFIX))
                        {
                            store.delete(key).await?;
                        }
                    }
                } else {
                    store.clear().await?;
                }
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
