//! Print pages (/admin/orders/print?ids=a,b&kind=invoice|slip|label, label also
//! &layout=a4 for 4-per-page). Inside the admin layout, so staff-only; print CSS hides
//! the shell. Barcode is a hand-rolled Code 39 encoder (rules::code39_units) as inline SVG.

use super::*;
use crate::api::orders::print_orders;
use crate::model::{courier_name, tk, Order};
use leptos_router::hooks::use_query_map;

/// Cash the delivery person collects: nothing when a manual payment is verified.
fn collect(o: &Order) -> i64 {
    if o.courier.dispatched_at > 0 {
        return o.courier.cod_amount;
    }
    match &o.payment {
        Some(p) if p.status == "verified" => 0,
        _ => o.total.max(0),
    }
}

#[component]
fn Barcode(text: String, height_mm: u32) -> impl IntoView {
    let units = crate::rules::code39_units(&text);
    let width = units.len() as u32;
    // Merge consecutive bar units into single rects.
    let mut rects = vec![];
    let mut x = 0u32;
    while (x as usize) < units.len() {
        if units[x as usize] {
            let start = x;
            while (x as usize) < units.len() && units[x as usize] {
                x += 1;
            }
            rects.push((start, x - start));
        } else {
            x += 1;
        }
    }
    view! {
        <div class="text-center">
            <svg viewBox=format!("0 0 {width} 40") preserveAspectRatio="none" role="img" aria-label=text.clone()
                style=format!("width:100%;height:{height_mm}mm;display:block")>
                {rects.into_iter().map(|(x, w)| view! {
                    <rect x=x.to_string() y="0" width=w.to_string() height="40" fill="#000"/>
                }).collect_view()}
            </svg>
            <p class="font-mono text-[10px] tracking-widest">{text}</p>
        </div>
    }
}

fn address_line(o: &Order) -> String {
    [o.shipping.address.as_str(), o.shipping.thana.as_str(), o.shipping.district.as_str()]
        .iter()
        .filter(|p| !p.trim().is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(", ")
}

#[component]
fn Invoice(o: Order) -> impl IntoView {
    let due = collect(&o);
    view! {
        <div class="print-doc mx-auto mb-6 bg-white p-[12mm] text-ink shadow ring-1 ring-black/10" style="width:210mm;max-width:100%">
            <div class="flex items-start justify-between border-b-2 border-forest pb-4">
                <div>
                    <p class="text-2xl font-bold text-forest">"Amar Bazar"</p>
                    <p class="text-xs text-gray-500">{t("Invoice", "ইনভয়েস")}</p>
                </div>
                <div class="text-right text-sm">
                    <p class="font-mono font-bold">{o.order_id.clone()}</p>
                    <p class="text-gray-500">{date_time(o.created_at)}</p>
                    <StatusBadge status=o.status.clone()/>
                </div>
            </div>
            <div class="grid grid-cols-2 gap-4 py-4 text-sm">
                <div>
                    <p class="mb-1 text-xs font-bold uppercase tracking-wide text-gray-500">{t("Deliver to", "ডেলিভারি ঠিকানা")}</p>
                    <p class="font-semibold">{o.shipping.full_name.clone()}</p>
                    <p>{o.shipping.phone.clone()}</p>
                    <p class="text-gray-600">{address_line(&o)}</p>
                    {(!o.shipping.email.is_empty()).then(|| view! { <p class="text-gray-600">{o.shipping.email.clone()}</p> })}
                </div>
                <div class="text-right">
                    <p class="mb-1 text-xs font-bold uppercase tracking-wide text-gray-500">{t("Payment", "পেমেন্ট")}</p>
                    <p>{o.payment_method.clone()}</p>
                    {o.payment.clone().filter(|p| !p.transaction_id.is_empty()).map(|p| view! {
                        <p class="text-gray-600">"TrxID: "{p.transaction_id.clone()}" ("{p.status.clone()}")"</p>
                    })}
                    {(!o.courier.provider.is_empty()).then(|| view! {
                        <p class="text-gray-600">{courier_name(&o.courier.provider)}" · "{o.courier.consignment_id.clone()}</p>
                    })}
                </div>
            </div>
            <table class="w-full text-sm">
                <thead>
                    <tr class="border-y border-gray-300 bg-gray-50">
                        <th class=TH>{t("Item", "আইটেম")}</th>
                        <th class=TH>{t("Qty", "পরিমাণ")}</th>
                        <th class=format!("{TH} text-right")>{t("Price", "দাম")}</th>
                        <th class=format!("{TH} text-right")>{t("Amount", "মোট")}</th>
                    </tr>
                </thead>
                <tbody class="divide-y divide-gray-100">
                    {o.items.iter().map(|i| view! {
                        <tr>
                            <td class=TD>
                                <p class="font-medium">{i.name.clone()}{i.is_combo().then_some(" (Combo)")}</p>
                                {(!i.variant_label.is_empty()).then(|| view! { <p class="text-xs text-gray-500">{i.variant_label.clone()}</p> })}
                                {i.combo_items.iter().map(|ci| view! {
                                    <p class="text-xs text-gray-500">"· "{ci.name.clone()}{(!ci.variant_label.is_empty()).then(|| format!(" — {}", ci.variant_label))}" × "{ci.qty * i.quantity}</p>
                                }).collect_view()}
                            </td>
                            <td class=TD>{i.quantity}</td>
                            <td class=format!("{TD} text-right")>{tk(i.price)}</td>
                            <td class=format!("{TD} text-right font-semibold")>{tk(i.price * i.quantity)}</td>
                        </tr>
                    }).collect_view()}
                </tbody>
            </table>
            <dl class="ml-auto mt-4 w-64 space-y-1 text-sm">
                <div class="flex justify-between"><dt>{t("Subtotal", "সাবটোটাল")}</dt><dd>{tk(o.subtotal)}</dd></div>
                <div class="flex justify-between"><dt>{t("Delivery", "ডেলিভারি")}</dt><dd>{tk(o.delivery_fee)}</dd></div>
                {(o.discount > 0).then(|| view! {
                    <div class="flex justify-between"><dt>{t("Discount", "ছাড়")}</dt><dd>"-"{tk(o.discount)}</dd></div>
                })}
                <div class="flex justify-between border-t border-gray-300 pt-1 text-base font-bold"><dt>{t("Total", "মোট")}</dt><dd>{tk(o.total)}</dd></div>
                <div class="flex justify-between bg-cream px-2 py-1 font-bold">
                    <dt>{if due > 0 { t("Collect on delivery", "ডেলিভারিতে সংগ্রহ")() } else { t("Paid", "পরিশোধিত")() }}</dt>
                    <dd>{tk(due)}</dd>
                </div>
            </dl>
            {(!o.notes.is_empty()).then(|| view! {
                <p class="mt-4 bg-cream p-2 text-sm"><b>{t("Note: ", "নোট: ")}</b>{o.notes.clone()}</p>
            })}
            <div class="mx-auto mt-8 w-56"><Barcode text=o.order_id.clone() height_mm=12/></div>
            <p class="mt-4 text-center text-xs text-gray-500">{t("Thank you for shopping with Amar Bazar.", "আমার বাজার থেকে কেনাকাটার জন্য ধন্যবাদ।")}</p>
        </div>
    }
}

#[component]
fn Slip(o: Order) -> impl IntoView {
    let due = collect(&o);
    view! {
        <div class="print-doc mx-auto mb-6 bg-white p-[4mm] font-mono text-[12px] leading-snug text-black shadow ring-1 ring-black/10" style="width:80mm;max-width:100%">
            <p class="text-center text-base font-bold">"Amar Bazar"</p>
            <p class="text-center">{t("Packing slip", "প্যাকিং স্লিপ")}</p>
            <p class="my-2 border-y border-dashed border-black py-1 text-center font-bold">{o.order_id.clone()}<br/>{date_time(o.created_at)}</p>
            <p><b>{o.shipping.full_name.clone()}</b></p>
            <p>{o.shipping.phone.clone()}</p>
            <p>{address_line(&o)}</p>
            <div class="my-2 border-y border-dashed border-black py-1">
                {o.items.iter().map(|i| view! {
                    <div class="flex justify-between gap-2">
                        <span>{i.name.clone()}{(!i.variant_label.is_empty()).then(|| format!(" ({})", i.variant_label))}{i.is_combo().then_some(" (Combo)")}</span>
                        <span class="shrink-0">"x"{i.quantity}</span>
                    </div>
                    {i.combo_items.iter().map(|ci| view! {
                        <div class="flex justify-between gap-2 pl-3 text-[11px]">
                            <span>"· "{ci.name.clone()}{(!ci.variant_label.is_empty()).then(|| format!(" — {}", ci.variant_label))}</span>
                            <span class="shrink-0">"x"{ci.qty * i.quantity}</span>
                        </div>
                    }).collect_view()}
                }).collect_view()}
            </div>
            <div class="flex justify-between"><span>{t("Subtotal", "সাবটোটাল")}</span><span>{tk(o.subtotal)}</span></div>
            <div class="flex justify-between"><span>{t("Delivery", "ডেলিভারি")}</span><span>{tk(o.delivery_fee)}</span></div>
            {(o.discount > 0).then(|| view! {
                <div class="flex justify-between"><span>{t("Discount", "ছাড়")}</span><span>"-"{tk(o.discount)}</span></div>
            })}
            <div class="flex justify-between border-t border-black pt-1 text-sm font-bold"><span>{t("Total", "মোট")}</span><span>{tk(o.total)}</span></div>
            <p class="my-2 border border-black p-1 text-center text-sm font-bold">
                {if due > 0 { format!("{} {}", t("COLLECT", "সংগ্রহ করুন")(), tk(due)) } else { t("PAID", "পরিশোধিত")().to_string() }}
            </p>
            {(!o.courier.provider.is_empty()).then(|| view! {
                <p class="text-center">{courier_name(&o.courier.provider)}" · "{o.courier.consignment_id.clone()}</p>
            })}
            <div class="mt-2"><Barcode text=o.order_id.clone() height_mm=10/></div>
        </div>
    }
}

#[component]
fn Label(o: Order) -> impl IntoView {
    let due = collect(&o);
    view! {
        <div class="flex h-full flex-col border-2 border-black bg-white p-[3mm] text-black" style="width:100mm;height:75mm;max-width:100%">
            <div class="flex items-start justify-between gap-2">
                <div>
                    <p class="text-sm font-bold">"Amar Bazar"</p>
                    <p class="font-mono text-[10px]">{o.order_id.clone()}</p>
                </div>
                <div class="border border-black px-2 py-1 text-center">
                    <p class="text-[9px] font-bold uppercase">{if due > 0 { "COD" } else { "PAID" }}</p>
                    <p class="text-base font-bold leading-none">{tk(due)}</p>
                </div>
            </div>
            <div class="mt-2 flex-1">
                <p class="text-[9px] font-bold uppercase tracking-wide text-gray-600">{t("Deliver to", "ডেলিভারি ঠিকানা")}</p>
                <p class="text-lg font-bold leading-tight">{o.shipping.full_name.clone()}</p>
                <p class="text-base font-semibold">{o.shipping.phone.clone()}</p>
                <p class="text-sm leading-snug">{address_line(&o)}</p>
                <p class="mt-1 text-xs text-gray-700">
                    {o.item_count()}" "{t("item(s)", "টি আইটেম")}
                    {(!o.courier.provider.is_empty()).then(|| format!(" · {} {}", courier_name(&o.courier.provider), o.courier.consignment_id))}
                </p>
            </div>
            <Barcode text=o.order_id.clone() height_mm=11/>
        </div>
    }
}

#[component]
pub fn PrintOrdersPage() -> impl IntoView {
    let query = use_query_map().get_untracked();
    let ids: Vec<String> = query.get("ids").unwrap_or_default().split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    let kind = match query.get("kind").unwrap_or_default().as_str() {
        "slip" => "slip",
        "label" => "label",
        _ => "invoice",
    };
    let a4_sheet = kind == "label" && query.get("layout").as_deref() == Some("a4");
    let ids_param = ids.join(",");
    let orders = Resource::new(move || ids.clone(), print_orders);
    let page_css = match (kind, a4_sheet) {
        ("slip", _) => "@page { size: 80mm auto; margin: 0; }",
        ("label", false) => "@page { size: 100mm 75mm; margin: 0; }",
        ("label", true) => "@page { size: A4; margin: 0; }",
        _ => "@page { size: A4; margin: 10mm; }",
    };
    let css = format!(
        "{page_css}
         @media print {{
           aside, header, nav, .no-print {{ display: none !important; }}
           main {{ padding: 0 !important; max-width: none !important; margin: 0 !important; }}
           body {{ background: #fff !important; }}
           .print-doc {{ box-shadow: none !important; margin: 0 auto !important; break-after: page; }}
           .print-doc:last-child {{ break-after: auto; }}
         }}"
    );
    let link = |k: &'static str, layout: &'static str, en: &'static str, bn: &'static str| {
        let href = if layout.is_empty() {
            format!("/admin/orders/print?ids={ids_param}&kind={k}")
        } else {
            format!("/admin/orders/print?ids={ids_param}&kind={k}&layout={layout}")
        };
        let active = kind == k && (layout == "a4") == a4_sheet;
        view! {
            <a href=href class=if active { BTN_SM } else { BTN_GHOST }>{t(en, bn)}</a>
        }
    };
    view! {
        <style>{css}</style>
        <div class="space-y-4">
            <div class="no-print flex flex-wrap items-center gap-2">
                <a href="/admin/orders" class="text-sm text-gray-500 hover:text-brand">{t("‹ All orders", "‹ সব অর্ডার")}</a>
                <span class="mx-2 h-5 w-px bg-gray-300"></span>
                {link("invoice", "", "Invoice A4", "ইনভয়েস A4")}
                {link("slip", "", "Packing slip 80mm", "প্যাকিং স্লিপ 80mm")}
                {link("label", "", "Label 100x75", "লেবেল 100x75")}
                {link("label", "a4", "Labels A4 (4 per page)", "লেবেল A4 (পেজে ৪টি)")}
                <button class=format!("{BTN_SM} ml-auto") on:click=move |_| {
                    #[cfg(feature = "hydrate")]
                    {
                        let _ = window().print();
                    }
                }>{t("Print", "প্রিন্ট করুন")}</button>
            </div>
            <Transition fallback=Loading>
                {move || orders.get().map(|r| match r {
                    Err(e) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
                    Ok(list) if list.is_empty() => view! {
                        <p class="no-print py-10 text-center text-gray-500">
                            {t("No orders to print. Open this page from an order or the orders list.", "প্রিন্ট করার মতো অর্ডার নেই। অর্ডার বা অর্ডার তালিকা থেকে এই পেজ খুলুন।")}
                        </p>
                    }.into_any(),
                    Ok(list) => match (kind, a4_sheet) {
                        ("slip", _) => view! {
                            <div>{list.into_iter().map(|o| view! { <Slip o/> }).collect_view()}</div>
                        }.into_any(),
                        ("label", true) => view! {
                            <div>
                                {list.chunks(4).map(|chunk| view! {
                                    <div class="print-doc mx-auto mb-6 grid grid-cols-2 gap-[4mm] bg-white p-[3mm] shadow ring-1 ring-black/10" style="width:210mm;max-width:100%">
                                        {chunk.iter().cloned().map(|o| view! { <Label o/> }).collect_view()}
                                    </div>
                                }).collect_view()}
                            </div>
                        }.into_any(),
                        ("label", false) => view! {
                            <div>
                                {list.into_iter().map(|o| view! {
                                    <div class="print-doc mx-auto mb-6 w-fit shadow ring-1 ring-black/10"><Label o/></div>
                                }).collect_view()}
                            </div>
                        }.into_any(),
                        _ => view! {
                            <div>{list.into_iter().map(|o| view! { <Invoice o/> }).collect_view()}</div>
                        }.into_any(),
                    },
                })}
            </Transition>
        </div>
    }
}
