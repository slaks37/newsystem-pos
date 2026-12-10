use crate::{render_layout, PageMeta};

pub fn render_demo(origin: &str) -> String {
    render_layout(origin, &PageMeta {
        title: "Demo Kasir Tunai Gratis | New System POS",
        description: "Coba simulasi kasir. Pilih jenis usaha, atur keranjang, bayar tunai dan lihat struk contoh tanpa membuat akun.",
        canonical_path: "/demo",
        og_type: "website",
        json_ld: None,
    }, include_str!("../content/demo.html"))
}
