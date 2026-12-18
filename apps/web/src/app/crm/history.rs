use super::*;
use newsystem_pos_shared_types::{format_wib_timestamp, ContactLog, CustomerHistory, FollowUp};

#[component]
pub(super) fn FollowUps(workspace: Workspace, refresh: RwSignal<u32>) -> impl IntoView {
    let due = RwSignal::new(Vec::<FollowUp>::new());
    Effect::new(move |_| {
        let version = refresh.get();
        let Some(auth) = workspace.app.auth.get_untracked() else {
            return;
        };
        spawn_local(async move {
            let result = api::send_json::<(), Vec<FollowUp>>(
                "GET",
                "/api/v1/crm/follow-ups",
                Some(&auth.token),
                None,
            )
            .await;
            if refresh.try_get_untracked() != Some(version) {
                return;
            }
            match result {
                Ok(list) => due.set(list),
                Err(e) => workspace.app.notify(e.display_message(), true),
            }
        });
    });
    view! {
    <Show when=move ||due.with(|rows|!rows.is_empty())>
    <details class="rounded-xl bg-white border p-3"><summary class="cursor-pointer font-semibold">{move ||due.with(|rows|format!("Perlu dihubungi · {} jadwal terdekat",rows.len()))}</summary>
    {move ||due.get().into_iter().map(|r|{
    let id=r.customer_id;
    view!{<button class="block w-full text-left text-sm py-2 border-t break-words" disabled=move ||workspace.busy.get() on:click=move |_|{
    let id=id.clone();
    workspace.run(move |token|async move{
    let record:Customer=api::send_json::<(),_>("GET",&format!("{CUSTOMERS}/{id}"),Some(&token),None).await?;
    if workspace.selected.try_set(Some(record)).is_none(){
    workspace.current_customer_only.set(true);
    workspace.receivables.set(None);
    workspace.load_receivables(&token,None).await?;
    }
    Ok(())
    });
    }><strong>{format!("{} · {}",r.follow_up,r.name)}</strong><br/>{r.message}</button>}
    }).collect_view()}
    </details>
    </Show>}
}

#[component]
pub(super) fn Profile(
    workspace: Workspace,
    customer: Customer,
    refresh: RwSignal<u32>,
) -> impl IntoView {
    let path = StoredValue::new(format!("/api/v1/crm/history/{}", customer.id));
    let data = RwSignal::new(None::<CustomerHistory>);
    let message = RwSignal::new(String::new());
    let day = RwSignal::new(String::new());
    let phone = customer
        .contact
        .phone
        .unwrap_or_default()
        .chars()
        .filter(char::is_ascii_digit)
        .collect::<String>();
    let phone = phone
        .strip_prefix('0')
        .map(|p| format!("62{p}"))
        .unwrap_or(phone);
    Effect::new(move |_| {
        let Some(auth) = workspace.app.auth.get_untracked() else {
            return;
        };
        spawn_local(async move {
            match api::send_json::<(), CustomerHistory>(
                "GET",
                &path.get_value(),
                Some(&auth.token),
                None,
            )
            .await
            {
                Ok(history) => {
                    let _ = data.try_set(Some(history));
                }
                Err(e) => workspace.app.notify(e.display_message(), true),
            }
        });
    });
    view! {
    <section class="p-3 rounded-xl bg-teal-50 space-y-2 text-sm break-words">
    <strong>{customer.contact.name}</strong>
    {(phone.len()>=9&&phone.len()<=15).then(||view!{<a class="block underline" href=format!("https://wa.me/{phone}") target="_blank" rel="noopener noreferrer">"Buka WhatsApp"</a>})}
    {move ||data.get().map(|h|{
    let total=h.sales.iter().map(|s|s.grand_total_idr as i128).sum::<i128>();
    let amount=i64::try_from(total).map(|n|MoneyIdr(n).format_idr()).unwrap_or_default();
    view!{
    <details><summary class="cursor-pointer">{format!("{} pembelian terakhir · {}",h.sales.len(),amount)}</summary>
    {h.sales.into_iter().map(|s|view!{<p>{format!("{} · {} · {}",format_wib_timestamp(&s.accepted_at),s.receipt_number,MoneyIdr(s.grand_total_idr).format_idr())}</p>}).collect_view()}
    </details>
    <details><summary class="cursor-pointer">"Riwayat kontak"</summary>
    {h.contacts.into_iter().map(|l|view!{<p class="py-2 border-t">{format!("{} · {}",format_wib_timestamp(&l.recorded_at),l.message)}</p>}).collect_view()}
    </details>
    }
    })}
    <form class="grid gap-2" on:submit=move |e|{
    e.prevent_default();
    let text=message.get_untracked();
    let date=day.get_untracked();
    let log=ContactLog{id:workspace.request_key(serde_json::json!([path.get_value(),text,date]).to_string()),message:text,follow_up:(!date.is_empty()).then_some(date),recorded_at:String::new()};
    workspace.run(move |token|async move{
    let history:CustomerHistory=api::send_json("POST",&path.get_value(),Some(&token),Some(&log)).await?;
    if data.try_set(Some(history)).is_none(){
    message.set(String::new());day.set(String::new());workspace.pending.set(None);refresh.update(|v|*v+=1);
    workspace.app.notify("Kontak tercatat",false);
    }
    Ok(())
    });
    }>
    <label>"Hasil komunikasi"<input class=FIELD required maxlength="300" prop:value=move ||message.get() on:input=move |e|message.set(event_target_value(&e)) /></label>
    <label>"Hubungi lagi"<input type="date" class=FIELD prop:value=move ||day.get() on:input=move |e|day.set(event_target_value(&e)) /></label>
    <small>"Tanggal baru mengganti jadwal lama. Kosongkan jika sudah selesai."</small>
    <button class=BUTTON disabled=move ||workspace.busy.get()||data.with(|h|h.is_none())>"Catat kontak"</button>
    </form></section>}
}
