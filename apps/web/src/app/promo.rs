use super::*;
use newsystem_pos_shared_types::OutletPromo;
const URL: &str = "/api/v1/crm/promos";
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Deal {
    Cash(i64),
    Percent(i64),
    Code(OutletPromo),
}
impl Deal {
    pub fn amount(&self, items: &[CartItem], sub: i64) -> i64 {
        let value = match self {
            Self::Cash(n) => *n,
            Self::Percent(n) => ((sub as i128 * *n as i128 + 50) / 100) as i64,
            Self::Code(p) => {
                if sub < p.minimum {
                    return 0;
                }
                match (&p.first_product, &p.second_product) {
                    (Some(a), Some(b)) => {
                        let price = |id: &String| {
                            items
                                .iter()
                                .find(|i| &i.product_id == id && i.quantity_milli >= 1000)
                                .map(|i| i.unit_price_idr)
                        };
                        match (price(a), price(b)) {
                            (Some(x), Some(y)) => p.amount.min(x.saturating_add(y)),
                            _ => 0,
                        }
                    }
                    (None, None) => p.amount,
                    _ => 0,
                }
            }
        };
        value.clamp(0, sub.max(0))
    }
    pub fn label(&self) -> String {
        match self {
            Self::Cash(_) => "Diskon".into(),
            Self::Percent(n) => format!("Diskon {n}%"),
            Self::Code(p) => format!("Promo {}", p.code),
        }
    }
}
#[derive(Clone, Copy)]
struct Offers {
    app: AppState,
    list: RwSignal<Vec<OutletPromo>>,
    busy: RwSignal<bool>,
}
impl Offers {
    fn request(self, method: &'static str, body: Option<serde_json::Value>) {
        if self.busy.get_untracked() {
            return;
        }
        let Some(auth) = self.app.auth.get_untracked() else {
            return;
        };
        self.busy.set(true);
        spawn_local(async move {
            let result = api::send_json::<_, Vec<OutletPromo>>(
                method,
                URL,
                Some(&auth.token),
                body.as_ref(),
            )
            .await;
            if self.busy.try_set(false).is_some() {
                return;
            }
            match result {
                Ok(list) => {
                    if let Deal::Code(p) = self.app.discount.get_untracked() {
                        if !list.contains(&p) {
                            self.app.discount.set(Deal::Cash(0));
                            self.app.notify("Promo sudah berakhir", true);
                        }
                    }
                    self.list.set(list);
                    if method != "GET" {
                        self.app.notify("Daftar promo diperbarui", false);
                    }
                }
                Err(e) => self.app.notify(e.display_message(), true),
            }
        });
    }
}

#[component]
pub(super) fn PromoPanel(app: AppState, sub: Signal<i64>) -> impl IntoView {
    let offers = Offers {
        app,
        list: RwSignal::new(vec![]),
        busy: RwSignal::new(false),
    };
    let owner = app
        .auth
        .get_untracked()
        .is_some_and(|a| a.role == Role::Owner);
    let code = RwSignal::new(String::new());
    let value = RwSignal::new(String::new());
    let min = RwSignal::new(String::new());
    let bundle = RwSignal::new(false);
    let a = RwSignal::new(String::new());
    let b = RwSignal::new(String::new());
    let voucher = RwSignal::new(String::new());
    let field = "w-full min-w-0 border rounded-lg p-2";
    let pick = move |name: &'static str, id: RwSignal<String>| {
        view! {
        <label>{name}<select class=field on:change=move |e|id.set(event_target_value(&e))>
        <option value="">"Pilih barang"</option>
        {move ||app.products.get().into_iter().filter(|p|p.active).map(|p|view!{<option value=p.id.clone() selected=id.get_untracked()==p.id>{p.name}</option>}).collect_view()}
        </select></label>}
    };
    let apply = move |offer: OutletPromo| {
        let deal = Deal::Code(offer);
        if deal.amount(&app.cart.get_untracked(), sub.get_untracked()) == 0 {
            app.notify("Keranjang belum memenuhi syarat promo", true);
        } else {
            app.discount.set(deal);
        }
    };
    view! {
    <details class="rounded-xl border p-3 text-sm space-y-2" on:toggle=move |ev|{if event_target::<web_sys::Element>(&ev).has_attribute("open"){offers.request("GET",None);}}>
    <summary class="font-semibold cursor-pointer">"Promo & diskon"</summary>
    <div class="grid grid-cols-2 gap-2">
    <label>"Diskon (Rp)"<input class=field type="number" min="0" prop:value=move ||match app.discount.get(){Deal::Cash(n) if n>0=>n.to_string(),_=>String::new()} on:input=move |e|app.discount.set(Deal::Cash(event_target_value(&e).parse::<i64>().unwrap_or(0).clamp(0,999999999999))) /></label>
    <label>"Diskon (%)"<input class=field type="number" min="0" max="100" prop:value=move ||match app.discount.get(){Deal::Percent(n)=>n.to_string(),_=>String::new()} on:input=move |e|app.discount.set(Deal::Percent(event_target_value(&e).parse::<i64>().unwrap_or(0).clamp(0,100))) /></label>
    </div>
    <div class="flex gap-2"><input class=field aria-label="Kode voucher" placeholder="Kode voucher" on:input=move |e|voucher.set(event_target_value(&e)) />
    <button type="button" disabled=move ||offers.busy.get() on:click=move |_|{
    let q=voucher.get_untracked().trim().to_ascii_uppercase();
    match offers.list.get_untracked().into_iter().find(|p|p.code==q&&p.first_product.is_none()){Some(p)=>apply(p),None=>app.notify("Voucher tidak ditemukan",true)}
    }>"Pakai"</button></div>
    {move ||offers.list.get().into_iter().filter(|p|owner||p.first_product.is_some()).map(|p|{
    let products=app.products.get();
    let name=|id:&String|products.iter().find(|i|&i.id==id).map(|i|i.name.clone()).unwrap_or_else(||"Produk tidak aktif".into());
    let desc=match (&p.first_product,&p.second_product){(Some(x),Some(y))=>format!("{} + {}",name(x),name(y)),_=>"Voucher".into()};
    let label=format!("{} · {} · hemat {} · min. {}",p.code,desc,MoneyIdr(p.amount).format_idr(),MoneyIdr(p.minimum).format_idr());
    let key=p.code.clone();
    view!{<div class="grid gap-1 border-t pt-2"><button type="button" class="text-left" on:click=move |_|apply(p.clone())>{label}</button>
    {owner.then(||view!{<button type="button" class="text-xs" disabled=move ||offers.busy.get() on:click=move |_|offers.request("PUT",Some(serde_json::json!(key)))>"Akhiri promo"</button>})}</div>}
    }).collect_view()}
    {owner.then(||view!{
    <details class="space-y-2"><summary class="cursor-pointer">"Buat voucher atau paket"</summary>
    <p>"Berlaku berulang di outlet ini. Satu potongan per transaksi."</p>
    <label>"Kode promo"<input class=field maxlength="32" placeholder="HEMAT10" on:input=move |e|code.set(event_target_value(&e)) /></label>
    <label>"Potongan (Rp)"<input class=field type="number" min="1" on:input=move |e|value.set(event_target_value(&e)) /></label>
    <label>"Minimum belanja (Rp)"<input class=field type="number" min="0" placeholder="0" on:input=move |e|min.set(event_target_value(&e)) /></label>
    <label><input type="checkbox" on:change=move |e|bundle.set(event_target_checked(&e)) />" Paket dua produk (masing-masing minimal satu)"</label>
    <Show when=move ||bundle.get()>{pick("Produk pertama",a)}{pick("Produk kedua",b)}</Show>
    <button type="button" disabled=move ||offers.busy.get() on:click=move |_|{
    let minimum=min.get_untracked();
    let p=OutletPromo{code:code.get_untracked().trim().to_ascii_uppercase(),amount:value.get_untracked().parse().unwrap_or(0),minimum:if minimum.is_empty(){0}else{minimum.parse().unwrap_or(-1)},first_product:bundle.get_untracked().then(||a.get_untracked()),second_product:bundle.get_untracked().then(||b.get_untracked())};
    offers.request("POST",Some(serde_json::json!(p)));
    }>"Simpan promo"</button></details>})}
    </details>
    }
}
