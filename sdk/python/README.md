# New System POS SDK for Python

SDK merchant untuk Python 3.11 ke atas. Tipe dan metode mengikuti kontrak OpenAPI New System POS. Paket memakai pustaka standar Python dan membutuhkan origin HTTPS, kecuali Worker lokal pada loopback.

## Instalasi

```sh
python -m pip install ./sdk/python
```

Paket ini tersedia dari repo. Peluncuran PyPI memerlukan izin penerbit.

## Penggunaan

Atur `NEWSYSTEM_POS_BASE_URL` dan `NEWSYSTEM_POS_TOKEN` pada proses aplikasi. URL default adalah origin produksi. Untuk pengujian, pilih origin QA yang diizinkan atau Worker lokal.

```python
from newsystem_pos import ApiError, PosClient

pos = PosClient.from_environment()

try:
    catalog = pos.list_products()
    print(catalog.request_id, len(catalog.data["products"]))
    for sale in pos.iterate_transactions(page_size=25):
        print(sale["receipt_number"], sale["grand_total_idr"])
except ApiError as error:
    print(error.status, error.code, error.request_id)
```

`ApiResponse` memberikan data bertipe, status, request ID dan metadata batas penggunaan apabila disediakan Worker. Nominal IDR dan kuantitas milli-unit dibaca sebagai bilangan bulat Python. Gunakan kunci idempotensi yang sama ketika mengulang perintah yang sama. Klien membatasi timeout dan percobaan ulang, menghormati `Retry-After`, dan memerlukan callback OAuth sesuai pendaftaran. Pengaturan opsional meliputi `NEWSYSTEM_POS_TIMEOUT_SECONDS`, `NEWSYSTEM_POS_MAX_RETRIES` dan `NEWSYSTEM_POS_MAX_RETRY_DELAY_SECONDS`.

## Otorisasi OAuth

Buat aplikasi integrasi dari New System POS. Simpan upaya PKCE bersama sesi pengguna di server dan buka URL persetujuan untuk pengelola merchant.

```python
from newsystem_pos import PkceAttempt, PosClient

pos = PosClient()
attempt = PkceAttempt.create()
authorize_url = pos.authorization_url(client_id, redirect_uri, "products:read sales:read", attempt)

# Dalam handler callback aplikasi
code = attempt.callback_code(redirect_uri, callback_url)
token_pair = pos.exchange_code(client_id, redirect_uri, code, attempt).data
pos.set_access_token(token_pair["access_token"])
```

`refresh_token(client_id, refresh_token)` mengembalikan pasangan baru. Ganti pasangan sebelumnya secara atomik di penyimpanan kredensial karena refresh merotasi keduanya. Pertukaran kode dan refresh melakukan satu percobaan. Untuk cabut akses gunakan `revoke_integration_connection(connection_id)` dengan token sesi pengelola merchant yang memiliki koneksi tersebut. Operasi persediaan dan keuangan khusus tetap memakai izin sesi cabang yang ditetapkan kontrak.

## Pengembangan

Jalankan generator dari root repo ketika kontrak berubah.

```sh
python sdk/python/generate_contract.py
python sdk/python/generate_contract.py --check
PYTHONPATH=sdk/python/src python -m unittest discover -s sdk/python/tests
```

Suite P0 menjalankan SDK terhadap Worker lokal. Pengujian cloud membatasi penulisan fixture ke target QA privat dengan commit Worker yang sudah dicocokkan. [OpenAPI](../../contracts/openapi.yaml)
