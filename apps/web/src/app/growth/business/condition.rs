use leptos::prelude::*;
use newsystem_pos_shared_types::{
    format_wib_timestamp, new_uuid_v7, BusinessBaseline, BusinessCondition, BusinessPriority,
    MoneyIdr, OwnerBaselineContext, SaveBusinessBaseline,
};

use super::{BusinessWorkspace, RetentionEvidence};
use crate::{
    api,
    app::growth::{percent, FIELD, PRIMARY},
};

const NONE: &str = "Belum cukup data";

fn money(value: Option<i64>) -> String {
    value
        .map(|amount| MoneyIdr(amount).format_idr())
        .unwrap_or_else(|| NONE.into())
}

fn rows(data: &BusinessCondition) -> [(&'static str, String); 11] {
    let profit = &data.operating_profit;
    [
        ("Omzet bersih tunai", money(profit.net_sales_idr)),
        (
            "Margin kotor",
            data.gross_margin_bps
                .map(percent)
                .unwrap_or_else(|| NONE.into()),
        ),
        ("Laba operasional", money(profit.amount_idr)),
        (
            "Saldo tercatat di jurnal kas dan bank",
            money(data.cash_reserve_idr),
        ),
        ("Outlet tercatat", data.registered_outlets.to_string()),
        ("Staf aktif di POS", data.active_staff.to_string()),
        (
            "Penjualan terkonfirmasi",
            format!(
                "{} transaksi · {} hari",
                profit.confirmed_sales, data.sale_days
            ),
        ),
        (
            "Penjualan dengan HPP lengkap",
            format!("{} dari {}", profit.sales_with_hpp, profit.confirmed_sales),
        ),
        (
            "Biaya operasional tercatat",
            format!("{} entri", profit.expense_records),
        ),
        (
            "Transaksi terverifikasi tanpa rekonsiliasi terbuka",
            format!("{} dari {}", data.reconciled_sales, data.recorded_sales),
        ),
        (
            "Baris stok opname cocok",
            format!(
                "{} dari {}",
                data.matching_stocktake_lines, data.stocktake_lines
            ),
        ),
    ]
}

#[component]
pub(super) fn BaselinePanel(workspace: BusinessWorkspace) -> impl IntoView {
    view! {
        <section id="growth-baseline" aria-labelledby="growth-baseline-title"
            class="scroll-mt-4 space-y-3 rounded-xl border border-slate-200 bg-white p-4">
            <h2 id="growth-baseline-title" class="text-lg font-bold">"Baseline kondisi usaha"</h2>
            {move || workspace.data.get().map(|data| {
                let reference = data.baseline.as_ref().map(|row|rows(&row.verified));
                let range = data.baseline.as_ref().map(|row|
                    format!("{} sampai {} WIB",row.verified.period_start,row.verified.period_end));
                let current = rows(&data.current);
                let allowed = data.current.sale_days >= data.baseline_minimum_days
                    && data.current.operating_profit.confirmed_sales >= data.baseline_minimum_sales;
                let end_date = data.current.period_end.clone();
                let has_reference = data.baseline.is_some();
                let threshold = format!("Untuk menyimpan baseline, catat minimal {} transaksi terkonfirmasi pada {} hari berbeda.",
                    data.baseline_minimum_sales,data.baseline_minimum_days);
                view! {
                    <p class="text-sm text-slate-600">
                        {format!("Kondisi terkini {} sampai {} WIB · diperiksa {}",data.current.period_start,data.current.period_end,
                            format_wib_timestamp(&data.current.evaluated_at))}
                    </p>
                    {range.map(|range|view! {
                        <p class="text-sm text-slate-700" data-testid="growth-baseline-period">{format!("Periode baseline tersimpan {range}")}</p>
                    })}
                    <div class="overflow-x-auto">
                        <table class="w-full table-fixed text-left text-sm">
                            <thead class="bg-slate-100 text-xs text-slate-700">
                                <tr>
                                    <th scope="col" class="w-[44%] break-words px-2 py-2">"Ukuran dari POS"</th>
                                    {has_reference.then(||view! {<th scope="col" class="break-words px-2 py-2">"Baseline"</th>})}
                                    <th scope="col" class="break-words px-2 py-2">"Terkini"</th>
                                </tr>
                            </thead>
                            <tbody class="divide-y divide-slate-200">
                                {current.into_iter().enumerate().map(|(index,(name,value))| {
                                    let old = reference.as_ref().map(|rows|rows[index].1.clone());
                                    view! {
                                        <tr>
                                            <th scope="row" class="break-words px-2 py-2 font-medium">{name}</th>
                                            {old.map(|value|view! {<td class="break-words px-2 py-2 text-slate-700">{value}</td>})}
                                            <td class="break-words px-2 py-2 tabular-nums">{value}</td>
                                        </tr>
                                    }
                                }).collect_view()}
                            </tbody>
                        </table>
                    </div>
                    <p class="text-xs text-slate-600">
                        "Sumbernya penjualan, HPP, jurnal, catatan biaya, profil cabang dan staf, serta stok opname POS. Jumlah cabang dan staf mengikuti keadaan pada saat diperiksa."
                    </p>
                    {data.current.latest_sale_at.map(|date| view! {
                        <p class="text-xs text-slate-600">{format!("Penjualan terkonfirmasi terakhir {}",format_wib_timestamp(&date))}</p>
                    })}
                    <details class="rounded-lg border border-slate-200 p-3">
                        <summary class="cursor-pointer text-sm font-semibold">"Bukti retensi pelanggan"</summary>
                        <div class="mt-2"><RetentionEvidence report=data.current.retention /></div>
                    </details>
                    {match data.baseline {
                        Some(baseline)=>view! {<SavedContext baseline=baseline />}.into_any(),
                        None=>view! {
                            {(!allowed).then(||view! {<p class="text-sm text-slate-700" data-testid="growth-baseline-threshold">{threshold}</p>})}
                            <BaselineForm workspace=workspace end_date=end_date eligible=allowed />
                        }.into_any(),
                    }}
                }
            })}
        </section>
    }
}

#[component]
fn SavedContext(baseline: BusinessBaseline) -> impl IntoView {
    let selected = baseline
        .verified
        .active_priorities
        .iter()
        .map(|priority| priority.label())
        .collect::<Vec<_>>();
    view! {
        <div class="space-y-2 rounded-lg bg-teal-50 p-3 text-sm" data-testid="growth-baseline-saved">
            <p class="font-semibold text-teal-950">{format!("Baseline awal tersimpan {} · metode v{}",
                format_wib_timestamp(&baseline.recorded_at),baseline.rule_version)}</p>
            {(!selected.is_empty()).then(||view! {
                <p class="text-slate-700">{format!("Target yang tercatat saat menyimpan baseline · {}",selected.join(", "))}</p>
            })}
            <p class="text-slate-700">
                {format!("Retensi pada baseline · {}",
                    baseline.verified.retention.retention_bps.map(percent).unwrap_or_else(||NONE.into()))}
            </p>
            {baseline.owner_context.priority.map(|value|view! {
                <p class="text-slate-700">{format!("Prioritas pilihan pemilik · {}",value.label())}</p>
            })}
            {baseline.owner_context.note.map(|note|view! {
                <div><p class="font-semibold">"Catatan dari pemilik"</p><p class="whitespace-pre-wrap break-words">{note}</p></div>
            })}
        </div>
    }
}

#[component]
fn BaselineForm(workspace: BusinessWorkspace, end_date: String, eligible: bool) -> impl IntoView {
    let note = RwSignal::new(String::new());
    let priority = RwSignal::new(None::<BusinessPriority>);
    let key = RwSignal::new(new_uuid_v7());
    view! {
        <form class="space-y-2" on:submit=move |event| {
            event.prevent_default();
            if !eligible {return;}
            let input = SaveBusinessBaseline {
                idempotency_key:key.get_untracked(),
                period_end:end_date.clone(),
                owner_context:OwnerBaselineContext {
                    priority:priority.get_untracked(),
                    note:Some(note.get_untracked()),
                },
            };
            workspace.run("Baseline awal tersimpan.", move |token| async move {
                let _: BusinessBaseline = api::send_json("POST","/api/v1/growth/baseline",Some(&token),Some(&input)).await?;
                Ok(())
            });
        }>
            <fieldset class="grid gap-3 text-sm" disabled=move || !eligible || workspace.unavailable()>
                <legend class="font-semibold">"Konteks dari pemilik (opsional)"</legend>
                <label class="grid gap-1">"Prioritas usaha"
                    <select class=FIELD prop:value=move ||priority.get().map(BusinessPriority::code).unwrap_or("")
                        on:change=move |event|{
                            let code=event_target_value(&event);
                            priority.set(BusinessPriority::ALL.into_iter().find(|item|item.code()==code));
                            key.set(new_uuid_v7());
                        }>
                        <option value="">"Pilih prioritas"</option>
                        {BusinessPriority::ALL.into_iter().map(|item|view! {
                            <option value=item.code()>{item.label()}</option>
                        }).collect_view()}
                    </select>
                </label>
                <label class="grid gap-1">"Catatan kondisi usaha"
                    <textarea class=FIELD rows="2" maxlength="500" prop:value=move ||note.get() on:input=move |event|{
                        note.set(event_target_value(&event));
                        key.set(new_uuid_v7());
                    }></textarea>
                </label>
                <div><button class=PRIMARY type="submit">"Simpan baseline awal"</button></div>
            </fieldset>
        </form>
    }
}
