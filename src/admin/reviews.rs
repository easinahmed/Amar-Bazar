use super::*;
use crate::api::reviews::*;

const TILES: [(&str, &str, &str); 4] = [
    ("", "All", "সব"),
    ("pending", "Pending", "অপেক্ষমাণ"),
    ("approved", "Approved", "অনুমোদিত"),
    ("rejected", "Rejected", "বাতিল"),
];

#[component]
pub fn Reviews() -> impl IntoView {
    let tab = RwSignal::new("pending".to_string());
    let search = RwSignal::new(String::new());
    let q = RwSignal::new(String::new());
    let stars = RwSignal::new(0i64);
    let list = Resource::new(move || (tab.get(), q.get(), stars.get()), |(s, q, st)| admin_reviews(s, q, st));
    let summary = Resource::new(|| (), |_| review_summary());
    let error = RwSignal::new(String::new());
    let set = Action::new(|(id, s): &(String, String)| set_review_status(id.clone(), s.clone()));
    let del = Action::new(|id: &String| delete_review(id.clone()));
    Effect::new(move |_| match set.value().get().or_else(|| del.value().get()) {
        Some(Ok(_)) => {
            list.refetch();
            summary.refetch();
        }
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let l = expect_context::<Lang>().0;
    let stats = move || summary.get().and_then(Result::ok);
    view! {
        <div class="space-y-4">
            <h1 class="text-2xl font-bold">{t("Reviews", "রিভিউ")}</h1>
            <Transition fallback=|| ()>
                <div class="grid gap-3 lg:grid-cols-[2fr_1fr]">
                    <div class="grid grid-cols-2 gap-3 sm:grid-cols-5">
                        {TILES.iter().map(|(k, en, bn)| {
                            let (k, en, bn) = (*k, *en, *bn);
                            view! {
                                <Tile label=Signal::derive(move || if l.get() { bn } else { en })
                                    value=Signal::derive(move || stats().map(|s| match k {
                                        "pending" => s.pending,
                                        "approved" => s.approved,
                                        "rejected" => s.rejected,
                                        _ => s.all,
                                    }.to_string()).unwrap_or_else(|| "—".into()))
                                    active=Signal::derive(move || tab.get() == k)
                                    on_click=Callback::new(move |_| tab.set(k.to_string()))/>
                            }
                        }).collect_view()}
                        <Tile label=Signal::derive(t("Average rating", "গড় রেটিং"))
                            value=Signal::derive(move || stats().map(|s| format!("{:.1} ★", s.average)).unwrap_or_else(|| "—".into()))/>
                    </div>
                    <div class=format!("{CARD} space-y-1.5")>
                        {move || {
                            let s = stats().unwrap_or_default();
                            (0..5).map(|i| {
                                let n = s.distribution[i];
                                let pct = if s.all == 0 { 0 } else { n * 100 / s.all };
                                view! {
                                    <div class="flex items-center gap-2 text-xs">
                                        <span class="w-8 shrink-0 font-semibold">{5 - i}" ★"</span>
                                        <div class="h-2 flex-1 bg-gray-200">
                                            <div class="h-full bg-brand" style=format!("width:{pct}%")></div>
                                        </div>
                                        <span class="w-14 shrink-0 text-right text-gray-500">{n}" ("{pct}"%)"</span>
                                    </div>
                                }
                            }).collect_view()
                        }}
                    </div>
                </div>
            </Transition>
            <div class="flex flex-wrap items-center gap-3">
                <input class=format!("{INPUT} max-w-sm") placeholder=t("Search reviewer, product, comment — Enter", "রিভিউয়ার, পণ্য, মন্তব্য — Enter")
                    bind:value=search on:keydown=move |ev| if ev.key() == "Enter" { q.set(search.get_untracked()) }/>
                <select class=format!("{INPUT} w-40") prop:value=move || stars.get().to_string()
                    on:change=move |ev| stars.set(event_target_value(&ev).parse().unwrap_or(0))>
                    <option value="0">{t("All stars", "সব স্টার")}</option>
                    {(1..=5).rev().map(|n| view! { <option value=n.to_string()>{n}" ★"</option> }).collect_view()}
                </select>
            </div>
            <ErrorLine msg=error/>
            <Transition fallback=Loading>
                {move || list.get().map(|r| match r {
                    Err(e) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
                    Ok(items) if items.is_empty() => view! { <p class="py-10 text-center text-gray-500">{t("No reviews here", "এখানে কোনো রিভিউ নেই")}</p> }.into_any(),
                    Ok(items) => view! {
                        <div class="grid gap-3 md:grid-cols-2">
                            {items.into_iter().map(|r| {
                                let (a, b, c) = (r.id.clone(), r.id.clone(), r.id.clone());
                                view! {
                                    <div class=format!("{CARD} space-y-2")>
                                        <div class="flex items-center gap-2">
                                            <span class="text-amber-500">{"★".repeat(r.rating.clamp(0, 5) as usize)}<span class="text-gray-300">{"★".repeat(5 - r.rating.clamp(0, 5) as usize)}</span></span>
                                            <span class="text-xs text-gray-500">{date_time(r.created_at)}</span>
                                            <span class="ml-auto bg-gray-100 px-2 text-xs">{r.status.clone()}</span>
                                        </div>
                                        <p class="text-sm"><b>{r.reviewer_name.clone()}</b>{(!r.user_id.is_empty()).then_some(" ✓")}" — "<a class="text-brand" href=format!("/admin/products/{}", r.product_id)>{r.product_name.clone()}</a></p>
                                        <p class="whitespace-pre-line text-sm text-gray-700">{r.comment.clone()}</p>
                                        <div class="flex gap-2">
                                            {r.images.iter().map(|u| view! { <a href=u.clone() target="_blank"><img src=u.clone() class="h-16 w-16 object-cover" alt=""/></a> }).collect_view()}
                                        </div>
                                        <div class="flex gap-2 pt-1">
                                            {(r.status != "approved").then(|| view! { <button class=BTN_SM on:click=move |_| { set.dispatch((a.clone(), "approved".into())); }>{t("Approve", "অনুমোদন")}</button> })}
                                            {(r.status != "rejected").then(|| view! { <button class=BTN_GHOST on:click=move |_| { set.dispatch((b.clone(), "rejected".into())); }>{t("Reject", "বাতিল")}</button> })}
                                            <ConfirmButton label=Signal::derive(t("Delete", "মুছুন")) on_confirm=Callback::new(move |_| { del.dispatch(c.clone()); })/>
                                        </div>
                                    </div>
                                }
                            }).collect_view()}
                        </div>
                    }.into_any(),
                })}
            </Transition>
        </div>
    }
}
