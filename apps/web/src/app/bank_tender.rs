use newsystem_pos_shared_types::{BankTender, MoneyIdr, PaymentMethod};

use leptos::prelude::*;

use super::browser_is_online;

#[derive(Clone, Copy)]
pub(super) struct BankCheckout {
    pub method: RwSignal<String>,
    pub enabled: RwSignal<bool>,
    pub confirmed: RwSignal<bool>,
    amount: RwSignal<String>,
    reference: RwSignal<String>,
}

impl BankCheckout {
    pub(super) fn new() -> Self {
        Self {
            method: RwSignal::new(String::new()),
            enabled: RwSignal::new(false),
            confirmed: RwSignal::new(false),
            amount: RwSignal::new(String::new()),
            reference: RwSignal::new(String::new()),
        }
    }

    fn parse_amount(raw: &str) -> Option<i64> {
        raw.trim().parse().ok()
    }

    pub(super) fn cash_due(self, total: i64) -> i64 {
        if self.full() {
            return 0;
        }
        if self.enabled.get() {
            if let Some(amount) = self
                .amount
                .with(|raw| Self::parse_amount(raw))
                .filter(|bank| (1..total).contains(bank))
            {
                return total - amount;
            }
        }
        total
    }

    pub(super) fn full(self) -> bool {
        self.enabled.get() && !self.method.get().is_empty()
    }
    pub(super) fn clear(self) {
        self.method.set(String::new());
        self.enabled.set(false);
        self.confirmed.set(false);
        self.amount.set(String::new());
        self.reference.set(String::new());
    }

    pub(super) fn selection(self, total: i64) -> Result<Option<BankTender>, &'static str> {
        if !self.enabled.get_untracked() {
            return Ok(None);
        }
        if !browser_is_online() {
            return Err("Sambungkan perangkat untuk mencatat pembayaran nontunai.");
        }
        if !self.confirmed.get_untracked() {
            return Err("Konfirmasikan penerimaan pembayaran sebelum menyimpan.");
        }
        let full_method = match self.method.get_untracked().as_str() {
            "bank" | "deposit" => Some(PaymentMethod::BankTransfer),
            "qris" => Some(PaymentMethod::QrisStaticManual),
            "card" => Some(PaymentMethod::Card),
            "wallet" => Some(PaymentMethod::EWallet),
            _ => None,
        };
        let amount_idr = if full_method.is_some() {
            total
        } else {
            let Some(amount_idr) = self
                .amount
                .with_untracked(|raw| Self::parse_amount(raw))
                .filter(|bank| (1..total).contains(bank))
            else {
                return Err("Isi porsi transfer yang positif dan lebih kecil dari total.");
            };
            amount_idr
        };
        let reference = self.reference.get_untracked().trim().to_owned();
        if self.method.get_untracked() == "deposit" && !reference.starts_with("NS:") {
            return Err("Tempel kode pelunasan DP dari Beranda.");
        }
        if reference.is_empty() || reference.len() > 100 || reference.chars().any(char::is_control)
        {
            return Err("Isi referensi transfer bank yang valid.");
        }
        Ok(Some(BankTender {
            full_method,
            amount_idr,
            reference,
        }))
    }
}

#[component]
pub(super) fn BankTenderFields(
    bank: BankCheckout,
    busy: RwSignal<bool>,
    offline: Signal<bool>,
    cash_due: Memo<i64>,
) -> impl IntoView {
    const FIELD: &str = "min-w-0 rounded-lg border border-slate-300 px-2.5 py-1.5 text-xs";
    view! {
        <fieldset class="space-y-2 rounded-lg bg-slate-50 p-2" disabled=move || busy.get()>
            <label class="flex items-center gap-2 text-xs font-medium">
                <input type="checkbox" data-testid="pos-bank-enabled"
                    prop:checked=move || bank.enabled.get()
                    disabled=move || offline.get() && !bank.enabled.get()
                    on:change=move |event| {
                        if event_target_checked(&event) { bank.enabled.set(true); } else { bank.clear(); }
                    } />
                "Pembayaran nontunai, campuran atau DP"
            </label>
            {move || bank.enabled.get().then(|| view! {
                <label class="grid gap-1 text-xs">"Metode pembayaran"
                    <select class=FIELD data-testid="manual-method" on:change=move |ev|{bank.method.set(event_target_value(&ev));bank.confirmed.set(false);bank.reference.set(String::new());}>
                        <option value="">"Tunai + transfer"</option>
                        <option value="qris">"QRIS statis"</option>
                        <option value="bank">"Transfer penuh"</option>
                        <option value="deposit">"Pelunasan DP"</option>
                        <option value="card">"Kartu"</option>
                        <option value="wallet">"Dompet digital"</option>
                    </select>
                </label>
                <p class="text-xs">{move ||if bank.method.get()=="deposit"{"Gunakan kode dari tagihan lunas. Jangan minta pembayaran baru."}else{"Pencatatan manual. Periksa dana masuk di aplikasi penerima atau mesin EDC."}}</p>
                <div class="grid gap-2 sm:grid-cols-2">
                    <label class:hidden=move ||bank.full() class="grid gap-1 text-xs">"Nominal transfer (Rp)"
                        <input class=FIELD inputmode="numeric" maxlength="16" prop:value=move || bank.amount.get() on:input=move |event| {
                            bank.amount.set(event_target_value(&event));
                            bank.confirmed.set(false);
                        } />
                    </label>
                    <label class="grid gap-1 text-xs">{move ||if bank.method.get()=="deposit"{"Kode pelunasan DP"}else{"Referensi pembayaran masuk"}}
                        <input class=FIELD maxlength="100" prop:value=move || bank.reference.get() on:input=move |event| {
                            bank.reference.set(event_target_value(&event));
                            bank.confirmed.set(false);
                        } />
                    </label>
                </div>
                <label class="flex items-center gap-2 text-xs">
                    <input type="checkbox" data-testid="pos-bank-confirmed" prop:checked=move || bank.confirmed.get()
                        disabled=move || offline.get()
                        on:change=move |event| bank.confirmed.set(event_target_checked(&event)) />
                    "Dana sudah diterima"
                </label>
                <p class="text-xs font-semibold" data-testid="pos-cash-due">
                    "Porsi tunai " {move || MoneyIdr(cash_due.get()).format_idr()}
                </p>
            })}
        </fieldset>
    }
}
