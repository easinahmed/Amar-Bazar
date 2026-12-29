//! Shopper accounts: sign in / sign up, my orders (with cancel), and order tracking.

use crate::admin::{err_text, status_label, StatusBadge};
use crate::api::auth::{forgot_password, google_enabled, login, logout, me, register, resend_verification, reset_password, verify_email};
use crate::api::orders::{cancel_my_order, my_orders, track_order};
use crate::api::payments::{get_public_shop_settings, start_payment};
use crate::model::{tk, Order};
use crate::ui::{BTN, BTN_OUT};
use leptos::prelude::*;
use leptos_meta::Title;
use leptos_router::hooks::use_navigate;

const INPUT: &str = "w-full border border-gray-300 px-3 py-2.5 outline-none focus:border-brand";

#[component]
pub fn LoginPage() -> impl IntoView {
    let signup = RwSignal::new(false);
    let name = RwSignal::new(String::new());
    let email = RwSignal::new(String::new());
    let phone = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let error = RwSignal::new(String::new());
    let act = Action::new(|(up, n, e, ph, pw): &(bool, String, String, String, String)| {
        let (up, n, e, ph, pw) = (*up, n.clone(), e.clone(), ph.clone(), pw.clone());
        async move { if up { register(n, e, pw, ph).await } else { login(e, pw).await } }
    });
    let navigate = use_navigate();
    Effect::new(move |_| match act.value().get() {
        Some(Ok(u)) => navigate(if u.is_staff() { "/admin" } else { "/account" }, Default::default()),
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        error.set(String::new());
        act.dispatch((signup.get(), name.get(), email.get(), phone.get(), password.get()));
    };
    let tab = move |on: bool| if on { "flex-1 border-b-2 border-brand pb-2 font-semibold text-brand" } else { "flex-1 border-b-2 border-transparent pb-2 text-gray-500" };
    view! {
        <Title text="Sign in — Amar Bazar"/>
        <div class="mx-auto max-w-md px-4 py-12">
            <form on:submit=submit class="space-y-4 bg-white p-6 shadow-sm">
                <div class="flex text-center">
                    <button type="button" class=move || tab(!signup.get()) on:click=move |_| signup.set(false)>"সাইন ইন"</button>
                    <button type="button" class=move || tab(signup.get()) on:click=move |_| signup.set(true)>"নতুন অ্যাকাউন্ট"</button>
                </div>
                <Show when=move || signup.get()>
                    <label class="block text-sm"><span class="mb-1 block">"নাম *"</span><input class=INPUT bind:value=name autocomplete="name"/></label>
                    <label class="block text-sm"><span class="mb-1 block">"মোবাইল"</span><input class=INPUT bind:value=phone type="tel" autocomplete="tel"/></label>
                </Show>
                <label class="block text-sm"><span class="mb-1 block">"ইমেইল *"</span><input class=INPUT type="email" required bind:value=email autocomplete="email"/></label>
                <label class="block text-sm"><span class="mb-1 block">"পাসওয়ার্ড * (৮+ অক্ষর)"</span>
                    <input class=INPUT type="password" required bind:value=password autocomplete=move || if signup.get() { "new-password" } else { "current-password" }/>
                </label>
                <Show when=move || !error.read().is_empty()><p class="text-sm text-red-600" role="alert">{move || error.get()}</p></Show>
                <button type="submit" disabled=move || act.pending().get() class=format!("{BTN} w-full py-3 disabled:opacity-60")>
                    {move || if signup.get() { "অ্যাকাউন্ট খুলুন" } else { "সাইন ইন" }}
                </button>
                <Show when=move || !signup.get()>
                    <p class="text-center text-sm">
                        <a href="/forgot-password" class="text-brand underline">"পাসওয়ার্ড ভুলে গেছেন?"</a>
                    </p>
                </Show>
                <GoogleButton/>
            </form>
        </div>
    }
}

/// Retry an unpaid online payment from account/track: gateway buttons per shop
/// settings, phone-checked server-side.
#[component]
fn RetryPayment(order_id: String, phone: String) -> impl IntoView {
    let shop = Resource::new(|| (), |_| get_public_shop_settings());
    let error = RwSignal::new(String::new());
    let start = Action::new(|(oid, gw, ph): &(String, String, String)| start_payment(oid.clone(), gw.clone(), ph.clone()));
    Effect::new(move |_| match start.value().get() {
        Some(Ok(r)) => {
            let _ = window().location().set_href(&r.redirect_url);
        }
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let oid = StoredValue::new(order_id);
    let phone = StoredValue::new(phone);
    view! {
        <div class="mt-3">
            <p class="text-sm font-semibold">"অনলাইন পেমেন্ট বাকি আছে — আবার চেষ্টা করুন:"</p>
            <div class="mt-2 flex flex-wrap gap-2">
                <Transition fallback=|| ()>
                {move || shop.get().and_then(Result::ok).map(|s| s.gateways).unwrap_or_default().into_iter().map(|g| {
                    let gw = g.gateway.clone();
                    view! {
                        <button class=BTN_OUT disabled=move || start.pending().get()
                            on:click=move |_| { start.dispatch((oid.get_value(), gw.clone(), phone.get_value())); }>
                            {g.name.clone()}
                        </button>
                    }
                }).collect_view()}
                </Transition>
            </div>
            <Show when=move || !error.read().is_empty()><p class="mt-2 text-sm text-red-600">{move || error.get()}</p></Show>
        </div>
    }
}

#[component]
fn OrderCard(o: Order, #[prop(optional)] on_cancel: Option<Callback<String>>, #[prop(optional)] phone: String) -> impl IntoView {
    let can_cancel = on_cancel.is_some() && crate::rules::customer_can_cancel(&o.status);
    let id = o.order_id.clone();
    let pay_phone = if phone.is_empty() { o.phone.clone() } else { phone };
    let unpaid_online = o.status != "Cancelled"
        && o.payment.as_ref().map(|p| p.online_unpaid()).unwrap_or(false);
    let pay_label = o.payment.as_ref().filter(|p| !p.gateway.is_empty()).map(|p| {
        let name = crate::model::gateway_name(&p.gateway);
        match p.state.as_str() {
            "paid" => format!("{name}: পরিশোধিত {}", tk(p.paid_amount)),
            "pending" => format!("{name}: পেমেন্ট বাকি"),
            "failed" => format!("{name}: পেমেন্ট হয়নি"),
            "expired" => format!("{name}: পেমেন্টের সময় শেষ"),
            _ => format!("{name}: {}", p.state),
        }
    });
    view! {
        <div class=" bg-white p-4 shadow-sm">
            <div class="flex flex-wrap items-center gap-3">
                <b class="font-mono">{o.order_id.clone()}</b>
                <StatusBadge status=o.status.clone()/>
                <span class="text-xs text-gray-500">{crate::rules::dhaka_datetime(o.created_at)}</span>
                <b class="ml-auto text-brand">{tk(o.total)}</b>
            </div>
            <ul class="mt-2 text-sm text-gray-700">
                {o.items.iter().map(|i| view! { <li>{i.name.clone()}{(!i.variant_label.is_empty()).then(|| format!(" ({})", i.variant_label))}" × "{i.quantity}</li> }).collect_view()}
            </ul>
            <ol class="mt-3 flex flex-wrap gap-2 text-xs text-gray-500">
                {o.status_history.iter().map(|e| view! { <li>{status_label(&e.status, true)}" · "{crate::rules::dhaka_datetime(e.at)}</li> }).collect_view()}
            </ol>
            {pay_label.map(|label| view! { <p class="mt-2 text-sm text-gray-600">{label}</p> })}
            {unpaid_online.then(|| view! { <RetryPayment order_id=o.order_id.clone() phone=pay_phone.clone()/> })}
            {can_cancel.then(|| view! {
                <button class="mt-3 text-sm font-semibold text-red-600 hover:underline" on:click=move |_| if let Some(c) = on_cancel { c.run(id.clone()) }>"অর্ডার বাতিল করুন"</button>
            })}
        </div>
    }
}

#[component]
pub fn AccountPage() -> impl IntoView {
    let user = Resource::new(|| (), |_| me());
    let orders = Resource::new(|| (), |_| my_orders());
    let error = RwSignal::new(String::new());
    let cancel = Action::new(|id: &String| cancel_my_order(id.clone(), "Cancelled by customer".into()));
    Effect::new(move |_| match cancel.value().get() {
        Some(Ok(_)) => orders.refetch(),
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let out = Action::new(|_: &()| logout());
    Effect::new(move |_| {
        if out.value().get().is_some() {
            let _ = window().location().set_href("/");
        }
    });
    view! {
        <Title text="My account — Amar Bazar"/>
        <div class="mx-auto max-w-3xl space-y-4 px-4 py-8">
            <Suspense fallback=|| "…">
                {move || user.get().map(|r| match r {
                    Ok(Some(u)) => view! {
                        <div class="flex flex-wrap items-center gap-3">
                            <h1 class="text-2xl font-bold">{u.full_name.clone()}</h1>
                            <span class="text-sm text-gray-500">{u.email.clone()}</span>
                            {if u.email_verified {
                                view! { <span class="bg-green-100 px-2 py-0.5 text-xs font-semibold text-green-800">"ইমেইল ভেরিফাইড"</span> }.into_any()
                            } else {
                                view! { <VerifyEmailButton/> }.into_any()
                            }}
                            <button class=format!("{BTN_OUT} ml-auto") on:click=move |_| { out.dispatch(()); }>"সাইন আউট"</button>
                        </div>
                        <Show when=move || !error.read().is_empty()><p class="text-sm text-red-600">{move || error.get()}</p></Show>
                        <h2 class="font-semibold">"আমার অর্ডার"</h2>
                        {move || orders.get().map(|r| match r {
                            Ok(list) if list.is_empty() => view! { <p class="text-gray-500">"এখনো কোনো অর্ডার নেই।"</p> }.into_any(),
                            Ok(list) => list.into_iter().map(|o| view! {
                                <OrderCard o on_cancel=Callback::new(move |id| { error.set(String::new()); cancel.dispatch(id); })/>
                            }).collect_view().into_any(),
                            Err(e) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
                        })}
                    }.into_any(),
                    _ => view! {
                        <p class="py-10 text-center">"অর্ডার দেখতে "<a href="/login" class="text-brand underline">"সাইন ইন করুন"</a>"।"</p>
                    }.into_any(),
                })}
            </Suspense>
        </div>
    }
}

#[component]
pub fn TrackOrderPage() -> impl IntoView {
    let id = RwSignal::new(String::new());
    let phone = RwSignal::new(String::new());
    let act = Action::new(|(i, p): &(String, String)| track_order(i.clone(), p.clone()));
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        act.dispatch((id.get(), phone.get()));
    };
    view! {
        <Title text="Track order — Amar Bazar"/>
        <div class="mx-auto max-w-xl space-y-4 px-4 py-10">
            <h1 class="text-2xl font-bold">"অর্ডার ট্র্যাক করুন"</h1>
            <form on:submit=submit class="grid gap-3 bg-white p-5 shadow-sm sm:grid-cols-[1fr_1fr_auto]">
                <input class=INPUT required placeholder="Order ID (ORD-...)" bind:value=id/>
                <input class=INPUT required type="tel" placeholder="মোবাইল নম্বর" bind:value=phone/>
                <button type="submit" class=BTN>"খুঁজুন"</button>
            </form>
            {move || act.value().get().map(|r| match r {
                Ok(o) => view! { <OrderCard o phone=phone.get_untracked()/> }.into_any(),
                Err(e) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
            })}
        </div>
    }
}

/// Google sign-in button, shown only when the server has GOOGLE_CLIENT_ID/SECRET.
#[component]
fn GoogleButton() -> impl IntoView {
    let enabled = Resource::new(|| (), |_| google_enabled());
    view! {
        <Transition fallback=|| ()>
        {move || enabled.get().and_then(Result::ok).filter(|on| *on).map(|_| view! {
            <a href="/api/auth/google" class="block w-full border border-gray-300 bg-white px-4 py-2.5 text-center text-sm font-semibold text-ink hover:border-brand">
                "Google দিয়ে সাইন ইন করুন"
            </a>
        })}
        </Transition>
    }
}

#[component]
fn VerifyEmailButton() -> impl IntoView {
    let notice = RwSignal::new(String::new());
    let act = Action::new(|_: &()| resend_verification());
    Effect::new(move |_| match act.value().get() {
        Some(Ok(r)) => notice.set(r.message),
        Some(Err(e)) => notice.set(err_text(&e)),
        None => {}
    });
    view! {
        <span class="flex items-center gap-2">
            <span class="bg-amber-100 px-2 py-0.5 text-xs font-semibold text-amber-800">"ইমেইল ভেরিফাই হয়নি"</span>
            <button class="text-xs font-semibold text-brand underline disabled:opacity-50" disabled=move || act.pending().get()
                on:click=move |_| { act.dispatch(()); }>
                "ভেরিফিকেশন লিংক পাঠান"
            </button>
            <Show when=move || !notice.read().is_empty()>
                <span class="text-xs text-gray-600">{move || notice.get()}</span>
            </Show>
        </span>
    }
}

#[component]
pub fn ForgotPasswordPage() -> impl IntoView {
    let email = RwSignal::new(String::new());
    let notice = RwSignal::new(String::new());
    let act = Action::new(|e: &String| forgot_password(e.clone()));
    Effect::new(move |_| match act.value().get() {
        Some(Ok(r)) => notice.set(if r.email_sent {
            r.message
        } else {
            "এই শপে এখনো ইমেইল পাঠানোর ব্যবস্থা চালু হয়নি, তাই রিসেট লিংক ইমেইল করা যায়নি। সাহায্যের জন্য শপে যোগাযোগ করুন।".into()
        }),
        Some(Err(e)) => notice.set(err_text(&e)),
        None => {}
    });
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        notice.set(String::new());
        act.dispatch(email.get());
    };
    view! {
        <Title text="Forgot password — Amar Bazar"/>
        <div class="mx-auto max-w-md px-4 py-12">
            <form on:submit=submit class="space-y-4 bg-white p-6 shadow-sm">
                <h1 class="text-xl font-bold">"পাসওয়ার্ড ভুলে গেছেন?"</h1>
                <p class="text-sm text-gray-600">"আপনার অ্যাকাউন্টের ইমেইল দিন — পাসওয়ার্ড বদলানোর লিংক পাঠানো হবে।"</p>
                <label class="block text-sm"><span class="mb-1 block">"ইমেইল *"</span>
                    <input class=INPUT type="email" required bind:value=email autocomplete="email"/>
                </label>
                <Show when=move || !notice.read().is_empty()>
                    <p class="bg-gray-50 px-3 py-2 text-sm text-gray-700">{move || notice.get()}</p>
                </Show>
                <button type="submit" disabled=move || act.pending().get() class=format!("{BTN} w-full py-3 disabled:opacity-60")>
                    "রিসেট লিংক পাঠান"
                </button>
                <p class="text-center text-sm"><a href="/login" class="text-brand underline">"সাইন ইন পেজে ফিরুন"</a></p>
            </form>
        </div>
    }
}

fn token_from_query() -> String {
    leptos_router::hooks::use_query_map().get_untracked().get("token").unwrap_or_default()
}

#[component]
pub fn ResetPasswordPage() -> impl IntoView {
    let token = StoredValue::new(token_from_query());
    let password = RwSignal::new(String::new());
    let confirm = RwSignal::new(String::new());
    let notice = RwSignal::new(String::new());
    let done = RwSignal::new(false);
    let act = Action::new(|(t, p): &(String, String)| reset_password(t.clone(), p.clone()));
    Effect::new(move |_| match act.value().get() {
        Some(Ok(())) => done.set(true),
        Some(Err(e)) => notice.set(err_text(&e)),
        None => {}
    });
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if password.get() != confirm.get() {
            notice.set("দুটি পাসওয়ার্ড মেলেনি।".into());
            return;
        }
        notice.set(String::new());
        act.dispatch((token.get_value(), password.get()));
    };
    view! {
        <Title text="Reset password — Amar Bazar"/>
        <div class="mx-auto max-w-md px-4 py-12">
            <Show when=move || done.get() fallback=move || view! {
                <form on:submit=submit class="space-y-4 bg-white p-6 shadow-sm">
                    <h1 class="text-xl font-bold">"নতুন পাসওয়ার্ড দিন"</h1>
                    <label class="block text-sm"><span class="mb-1 block">"নতুন পাসওয়ার্ড * (৮+ অক্ষর)"</span>
                        <input class=INPUT type="password" required bind:value=password autocomplete="new-password"/>
                    </label>
                    <label class="block text-sm"><span class="mb-1 block">"আবার লিখুন *"</span>
                        <input class=INPUT type="password" required bind:value=confirm autocomplete="new-password"/>
                    </label>
                    <Show when=move || !notice.read().is_empty()>
                        <p class="text-sm text-red-600" role="alert">{move || notice.get()}</p>
                    </Show>
                    <button type="submit" disabled=move || act.pending().get() class=format!("{BTN} w-full py-3 disabled:opacity-60")>
                        "পাসওয়ার্ড বদলান"
                    </button>
                </form>
            }>
                <div class="space-y-3 bg-white p-6 text-center shadow-sm">
                    <p class="font-semibold">"পাসওয়ার্ড বদলানো হয়েছে।"</p>
                    <a href="/login" class=format!("{BTN} w-full py-3")>"সাইন ইন করুন"</a>
                </div>
            </Show>
        </div>
    }
}

#[component]
pub fn VerifyEmailPage() -> impl IntoView {
    let token = token_from_query();
    let result = Resource::new(move || token.clone(), verify_email);
    view! {
        <Title text="Verify email — Amar Bazar"/>
        <div class="mx-auto max-w-md px-4 py-12">
            <div class="space-y-3 bg-white p-6 text-center shadow-sm">
                <Suspense fallback=|| "…">
                    {move || result.get().map(|r| match r {
                        Ok(()) => view! {
                            <p class="font-semibold">"ইমেইল ভেরিফাই সম্পন্ন হয়েছে। ধন্যবাদ!"</p>
                            <a href="/account" class=format!("{BTN} w-full py-3")>"আমার অ্যাকাউন্ট"</a>
                        }.into_any(),
                        Err(e) => view! {
                            <p class="text-red-600">{err_text(&e)}</p>
                            <a href="/account" class=format!("{BTN} w-full py-3")>"আমার অ্যাকাউন্ট থেকে আবার লিংক নিন"</a>
                        }.into_any(),
                    })}
                </Suspense>
            </div>
        </div>
    }
}
