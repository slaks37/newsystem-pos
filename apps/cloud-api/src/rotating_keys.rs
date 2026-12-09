use std::collections::BTreeMap;

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde::Deserialize;
use worker::Env;

use crate::db::ApiFailure;

#[derive(Deserialize)]
struct KeyConfiguration {
    active: String,
    keys: BTreeMap<String, String>,
}

pub struct KeyRing {
    active: String,
    keys: BTreeMap<String, [u8; 32]>,
}

impl KeyRing {
    pub fn from_env(env: &Env, name: &str) -> Result<Option<Self>, ApiFailure> {
        env.secret(name)
            .ok()
            .map(|configured| Self::parse(&configured.to_string(), name))
            .transpose()
    }

    fn parse(data: &str, name: &str) -> Result<Self, ApiFailure> {
        let invalid = || ApiFailure::internal(format!("Konfigurasi kunci {name} tidak valid"));
        let configuration: KeyConfiguration = serde_json::from_str(data).map_err(|_| invalid())?;
        let mut keys = BTreeMap::new();
        for (id, encoded) in configuration.keys {
            if !matches!(id.len(), 1..=32)
                || !id
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
            {
                return Err(invalid());
            }
            let key: [u8; 32] = URL_SAFE_NO_PAD
                .decode(encoded)
                .ok()
                .and_then(|decoded| decoded.try_into().ok())
                .ok_or_else(invalid)?;
            if keys.values().any(|existing| existing == &key) {
                return Err(invalid());
            }
            keys.insert(id, key);
        }
        if !keys.contains_key(&configuration.active) || keys.len() > 16 {
            return Err(invalid());
        }
        Ok(Self {
            active: configuration.active,
            keys,
        })
    }

    pub fn active(&self) -> (&str, &[u8; 32]) {
        (&self.active, &self.keys[&self.active])
    }

    pub fn get(&self, key_id: &str) -> Option<&[u8; 32]> {
        self.keys.get(key_id)
    }
}
