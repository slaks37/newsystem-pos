use newsystem_pos_shared_types::SupplierContact;

use crate::DomainError;

pub fn supplier_code(raw: &str) -> Result<String, DomainError> {
    let code = raw.trim().to_ascii_uppercase();
    if !(1..=32).contains(&code.len())
        || !code
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
    {
        return Err(DomainError::Validation(
            "Kode pemasok harus berisi 1–32 huruf, angka, tanda hubung atau garis bawah".into(),
        ));
    }
    Ok(code)
}

fn optional_text(raw: Option<String>, max: usize) -> Result<Option<String>, DomainError> {
    raw.map(|text| {
        let text = text.trim();
        if text.len() > max || text.chars().any(|char| char.is_control() && char != '\n') {
            return Err(DomainError::Validation(
                "Data kontak pemasok melebihi batas atau tidak valid".into(),
            ));
        }
        Ok((!text.is_empty()).then(|| text.to_owned()))
    })
    .transpose()
    .map(Option::flatten)
}

pub fn normalize_supplier_contact(raw: SupplierContact) -> Result<SupplierContact, DomainError> {
    let name = optional_text(Some(raw.name), 120)?
        .filter(|name| !name.contains('\n'))
        .ok_or_else(|| DomainError::Validation("Nama pemasok wajib diisi".into()))?;
    let email = optional_text(raw.email, 254)?;
    if email.as_deref().is_some_and(|email| {
        email.chars().any(char::is_whitespace)
            || email.split_once('@').is_none_or(|(local, domain)| {
                local.is_empty() || domain.is_empty() || domain.contains('@')
            })
    }) {
        return Err(DomainError::Validation(
            "Alamat email pemasok tidak valid".into(),
        ));
    }
    let phone = optional_text(raw.phone, 40)?;
    if phone.as_deref().is_some_and(|phone| {
        !phone
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'+' | b'-' | b' ' | b'(' | b')'))
            || !phone.bytes().any(|byte| byte.is_ascii_digit())
    }) {
        return Err(DomainError::Validation(
            "Nomor telepon pemasok tidak valid".into(),
        ));
    }
    Ok(SupplierContact {
        name,
        contact_name: optional_text(raw.contact_name, 120)?,
        email,
        phone,
        note: optional_text(raw.note, 600)?,
    })
}
