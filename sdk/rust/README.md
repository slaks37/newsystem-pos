# New System POS SDK untuk Rust

Tambahkan `newsystem-pos-sdk = { path = "sdk/rust" }` dari root monorepo atau sesuaikan lokasi relatif. Atur `NEWSYSTEM_POS_TOKEN` di lingkungan proses dan `NEWSYSTEM_POS_BASE_URL` bila memakai Worker lokal atau staging.

```rust
use newsystem_pos_sdk::{ClientOptions, PosClient};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = PosClient::new(ClientOptions::from_env())?;
    let page = client.list_transactions(None, Some(25)).await?;
    println!("{} transaksi, request {:?}", page.data.sales.len(), page.request_id);
    Ok(())
}
```

Halaman berikutnya memakai `page.data.next_before_seq`. Daftar produk, jurnal, stok dan ringkasan keuangan mengacu pada cabang di token. Gunakan `ClientOptions` untuk menyesuaikan timeout dan kebijakan retry. `exchange_code` dan `refresh_token` mengembalikan kredensial baru tanpa retry otomatis. [Panduan SDK workspace](../../docs/SDK_GUIDE.md)
