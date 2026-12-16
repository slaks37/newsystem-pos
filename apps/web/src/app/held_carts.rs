use leptos::prelude::*;
use newsystem_pos_domain::validate_held_cart;
use newsystem_pos_shared_types::{
    format_wib_timestamp, new_uuid_v7, now_utc_rfc3339, AuthContextDto, HeldCart, HeldCartVersion,
    Permission,
};
use newsystem_pos_storage_indexeddb::LocalStore;
use wasm_bindgen_futures::spawn_local;

use super::{AppState, CartItem};

const BUTTON: &str =
    "rounded-lg border border-slate-300 px-2.5 py-1.5 text-xs font-semibold disabled:opacity-50";

#[derive(Clone, Copy)]
pub(super) struct HeldCarts {
    state: AppState,
    saved: RwSignal<Vec<HeldCart>>,
    busy: RwSignal<bool>,
    cash_input: RwSignal<String>,
    bank_confirmed: RwSignal<bool>,
}

impl HeldCarts {
    pub(super) fn new(
        state: AppState,
        busy: RwSignal<bool>,
        cash_input: RwSignal<String>,
        bank_confirmed: RwSignal<bool>,
    ) -> Self {
        Self {
            state,
            saved: RwSignal::new(Vec::new()),
            busy,
            cash_input,
            bank_confirmed,
        }
    }

    fn cashier(self) -> Option<AuthContextDto> {
        self.state
            .auth
            .get_untracked()
            .filter(|auth| auth.role.has_permission(Permission::SalesCreate))
    }

    fn same_cashier(self, expected: &AuthContextDto) -> bool {
        self.cashier().is_some_and(|found| {
            found.merchant_id == expected.merchant_id
                && found.outlet_id == expected.outlet_id
                && found.user_id == expected.user_id
        })
    }

    pub(super) fn reload(self) {
        let Some(auth) = self.cashier() else { return };
        spawn_local(async move {
            let result = async { LocalStore::open().await?.list_held_carts(&auth).await }.await;
            if self.same_cashier(&auth) {
                match result {
                    Ok(carts) => self.saved.set(carts),
                    Err(error) => self.state.notify(error.to_string(), true),
                }
            }
        });
    }

    fn hold(self, label: String) {
        if self.bank_confirmed.get_untracked() {
            self.state.notify(
                "Selesaikan pencatatan transfer sebelum menahan keranjang.",
                true,
            );
            return;
        }
        if self.busy.get_untracked() {
            return;
        }
        let Some(auth) = self.cashier() else { return };
        let selected = self.state.resumed_cart.get_untracked();
        let version = selected.map_or_else(
            || HeldCartVersion {
                id: new_uuid_v7(),
                revision: 0,
            },
            |cart| cart.version,
        );
        let cart = HeldCart {
            version,
            label: label.trim().to_owned(),
            items: self
                .state
                .cart
                .get_untracked()
                .iter()
                .map(CartItem::sale_line)
                .collect(),
            tax_bps: if self.state.apply_ppn.get_untracked() {
                1100
            } else {
                0
            },
            saved_at: now_utc_rfc3339(),
        };
        if let Err(error) = validate_held_cart(&cart) {
            self.state.notify(error.to_string(), true);
            return;
        }
        self.busy.set(true);
        spawn_local(async move {
            let result =
                async { LocalStore::open().await?.save_held_cart(&auth, cart).await }.await;
            if self.same_cashier(&auth) {
                match result {
                    Ok(()) => {
                        self.state.cart.set(Vec::new());
                        self.state.resumed_cart.set(None);
                        self.state.apply_ppn.set(false);
                        self.cash_input.set(String::new());
                        self.state
                            .notify("Keranjang ditahan di browser ini.", false);
                    }
                    Err(error) => self.state.notify(error.to_string(), true),
                }
                self.reload();
            }
            self.busy.set(false);
        });
    }

    fn resume(self, version: HeldCartVersion) {
        if self.busy.get_untracked() {
            return;
        }
        if !self.state.cart.with_untracked(Vec::is_empty) {
            self.state.notify(
                "Tahan atau kosongkan keranjang aktif sebelum melanjutkan keranjang lain.",
                true,
            );
            return;
        }
        let Some(auth) = self.cashier() else { return };
        self.busy.set(true);
        spawn_local(async move {
            let result = async { LocalStore::open().await?.list_held_carts(&auth).await }.await;
            if self.same_cashier(&auth) {
                match result {
                    Ok(carts) => {
                        if let Some(cart) = carts.iter().find(|cart| cart.version == version) {
                            let items = self.state.products.with_untracked(|products| {
                                cart.items
                                    .iter()
                                    .map(|line| {
                                        let product = products
                                            .iter()
                                            .find(|p| p.active && p.id == line.product_id)?;
                                        Some(CartItem::from_product(
                                            product.clone(),
                                            line.quantity_milli,
                                        ))
                                    })
                                    .collect::<Option<Vec<_>>>()
                            });
                            if let Some(items) = items {
                                self.state.cart.set(items);
                                self.state.resumed_cart.set(Some(cart.clone()));
                                self.state.apply_ppn.set(cart.tax_bps == 1100);
                                self.cash_input.set(String::new());
                            } else {
                                self.state.notify("Produk pada keranjang tertahan tidak tersedia di katalog saat ini.",true);
                            }
                        } else {
                            self.state.notify(
                                "Keranjang sudah berubah. Pilih dari daftar terbaru.",
                                true,
                            );
                        }
                        self.saved.set(carts);
                    }
                    Err(error) => self.state.notify(error.to_string(), true),
                }
            }
            self.busy.set(false);
        });
    }

    fn cancel(self, version: HeldCartVersion) {
        if self.busy.get_untracked() {
            return;
        }
        let Some(auth) = self.cashier() else { return };
        if !web_sys::window().is_some_and(|window| {
            window
                .confirm_with_message("Batalkan keranjang tersimpan ini?")
                .unwrap_or(false)
        }) {
            return;
        }
        self.busy.set(true);
        spawn_local(async move {
            let result = async {
                LocalStore::open()
                    .await?
                    .cancel_held_cart(&auth, &version)
                    .await
            }
            .await;
            if self.same_cashier(&auth) {
                match result {
                    Ok(()) => self.state.notify("Keranjang tersimpan dibatalkan.", false),
                    Err(error) => self.state.notify(error.to_string(), true),
                }
                self.reload();
            }
            self.busy.set(false);
        });
    }
}

#[component]
pub(super) fn HeldCartsView(workspace: HeldCarts) -> impl IntoView {
    let label = RwSignal::new(String::new());
    Effect::new(move |_| {
        label.set(
            workspace
                .state
                .resumed_cart
                .get()
                .map(|cart| cart.label)
                .unwrap_or_default(),
        );
    });
    view! {
        <section class="space-y-2 border-t border-slate-100 pt-3" aria-label="Keranjang tertahan">
            {move || workspace.state.resumed_cart.get().map(|cart| view! {
                <p data-testid="held-cart-active" class="text-xs font-medium text-teal-900">
                    "Sedang dilanjutkan · " {if cart.label.is_empty() { "Keranjang tersimpan".into() } else { cart.label }}
                </p>
            })}
            {move || workspace.bank_confirmed.get().then(|| view! { <p class="text-xs text-slate-600">
                "Selesaikan pencatatan transfer sebelum menahan keranjang."
            </p> })}
            <form class="flex flex-wrap items-end gap-2" on:submit=move |event| {
                event.prevent_default();
                workspace.hold(label.get_untracked());
            }>
                <label class="grid flex-1 gap-1 text-xs">"Nama keranjang (opsional)"
                    <input class="min-w-0 rounded-lg border border-slate-300 px-2.5 py-1.5 text-xs"
                        maxlength="80" prop:value=move || label.get()
                        on:input=move |event| label.set(event_target_value(&event)) />
                </label>
                <button type="submit" class=BUTTON data-testid="btn-hold-cart"
                    disabled=move || workspace.busy.get() || workspace.bank_confirmed.get() || workspace.state.cart.with(Vec::is_empty)>
                    {move || if workspace.state.resumed_cart.with(Option::is_some) { "Simpan kembali" } else { "Tahan keranjang" }}
                </button>
            </form>
            {move || {
                let carts = workspace.saved.get();
                (!carts.is_empty()).then(|| view! {
                    <details open class="rounded-lg bg-slate-50 p-2">
                        <summary class="cursor-pointer text-xs font-medium">{format!("Keranjang tertahan ({})",carts.len())}</summary>
                        <ul class="mt-1 divide-y divide-slate-200">
                            {carts.into_iter().map(|cart| {
                                let current = cart.version;
                                let resume = current.clone();
                                let cancel = current.clone();
                                let current_id = StoredValue::new(current.id);
                                let selected = move || workspace.state.resumed_cart.with(|selection|
                                    selection.as_ref().is_some_and(|cart| current_id.with_value(|id| &cart.version.id == id)));
                                view! {
                                    <li class="grid gap-1 py-2" data-testid="held-cart-row">
                                        <strong class="break-words text-xs">{if cart.label.is_empty() { "Keranjang tersimpan".into() } else { cart.label }}</strong>
                                        <p class="text-xs text-slate-600">{format!("{} produk · {}",cart.items.len(),format_wib_timestamp(&cart.saved_at))}</p>
                                        <div class="flex flex-wrap gap-2">
                                            <button type="button" class=BUTTON disabled=move || workspace.busy.get() || selected()
                                                on:click=move |_| workspace.resume(resume.clone())>"Lanjutkan"</button>
                                            <button type="button" class=BUTTON disabled=move || workspace.busy.get() || selected()
                                                on:click=move |_| workspace.cancel(cancel.clone())>"Batalkan"</button>
                                        </div>
                                    </li>
                                }
                            }).collect_view()}
                        </ul>
                    </details>
                })
            }}
        </section>
    }
}
