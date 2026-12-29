use super::*;
use crate::api::reviews::*;

const TABS: [(&str, &str, &str); 4] = [("pending", "Pending", "অপেক্ষমাণ"), ("approved", "Approved", "অনুমোদিত"), ("rejected", "Rejected", "বাতিল"), ("", "All", "সব")];

#[component]
pub fn Reviews() -> impl IntoView {
    let tab = RwSignal::new("pending".to_string());
    let list = Resource::new(move || tab.get(), admin_reviews);
    let error = RwSignal::new(String::new());
    let set = Action::new(|(id, s): &(String, String)| set_review_status(id.clone(), s.clone()));
    let del = Action::new(|id: &String| delete_review(id.clone()));
    Effect::new(move |_| match set.value().get().or_else(|| del.value().get()) {
        Some(Ok(_)) => list.refetch(),
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let l = expect_context::<Lang>().0;
    view! {
        <div class="space-y-4">
            <h1 class="text-2xl font-bold">{t("Reviews", "রিভিউ")}</h1>
            <div class="flex gap-1 border-b border-gray-200">
                {TABS.iter().map(|(k, en, bn)| {
                    let (k, en, bn) = (*k, *en, *bn);
                    view! {
                        <button
                            class=move || if tab.get() == k { "border-b-2 border-brand px-3 py-2 text-sm font-semibold text-brand" } else { "border-b-2 border-transparent px-3 py-2 text-sm text-gray-600" }
                            on:click=move |_| tab.set(k.to_string())
                        >{move || if l.get() { bn } else { en }}</button>
                    }
                }).collect_view()}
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
                                            <span class="ml-auto rounded bg-gray-100 px-2 text-xs">{r.status.clone()}</span>
                                        </div>
                                        <p class="text-sm"><b>{r.reviewer_name.clone()}</b>{(!r.user_id.is_empty()).then_some(" ✓")}" — "<a class="text-brand" href=format!("/admin/products/{}", r.product_id)>{r.product_name.clone()}</a></p>
                                        <p class="whitespace-pre-line text-sm text-gray-700">{r.comment.clone()}</p>
                                        <div class="flex gap-2">
                                            {r.images.iter().map(|u| view! { <a href=u.clone() target="_blank"><img src=u.clone() class="h-16 w-16 rounded object-cover" alt=""/></a> }).collect_view()}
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
