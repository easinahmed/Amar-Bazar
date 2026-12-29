//! Storefront support: floating chat widget (guest token in localStorage, polling
//! while open) and the /contact page. Both land in the admin Conversations inbox.

use crate::api::support::*;
use crate::ui::{ic, Icon, BTN};
use leptos::prelude::*;
use leptos_meta::Title;

const INPUT: &str = "w-full border border-gray-300 bg-white px-3 py-2 text-sm outline-none focus:border-brand focus:ring-2 focus:ring-brand/20";
const LABEL: &str = "block text-xs font-semibold text-gray-600 mb-1";

fn stored(key: &str) -> String {
    #[cfg(feature = "hydrate")]
    if let Some(s) = window().local_storage().ok().flatten() {
        return s.get_item(key).ok().flatten().unwrap_or_default();
    }
    let _ = key;
    String::new()
}

fn store(key: &str, value: &str) {
    #[cfg(feature = "hydrate")]
    if let Some(s) = window().local_storage().ok().flatten() {
        let _ = s.set_item(key, value);
    }
    let _ = (key, value);
}

fn err_text(e: &ServerFnError) -> String {
    let s = e.to_string();
    s.split_once(": ").map(|(_, m)| m.to_string()).unwrap_or(s)
}

#[component]
pub fn SupportWidget() -> impl IntoView {
    let settings = Resource::new(|| (), |_| support_settings_get());
    let open = RwSignal::new(false);
    let state = RwSignal::new(None::<ChatState>);
    let token = RwSignal::new(String::new());
    let name = RwSignal::new(String::new());
    let phone = RwSignal::new(String::new());
    let text = RwSignal::new(String::new());
    let error = RwSignal::new(String::new());
    let busy = RwSignal::new(false);

    // Restore the guest identity once, in the browser.
    Effect::new(move |_| {
        token.set(stored("support_token"));
        name.set(stored("support_name"));
        phone.set(stored("support_phone"));
    });

    let apply = move |s: ChatState| {
        if let Some(c) = &s.conversation {
            if !c.guest_token.is_empty() {
                token.set(c.guest_token.clone());
                store("support_token", &c.guest_token);
            }
        }
        state.set(Some(s));
    };
    let poll = move || {
        let tok = token.get_untracked();
        if tok.is_empty() {
            return;
        }
        leptos::task::spawn_local(async move {
            if let Ok(s) = chat_poll(tok).await {
                apply(s);
            }
        });
    };
    // Poll every 4s while the panel is open.
    Effect::new(move |_| {
        set_interval(
            move || {
                if open.get_untracked() {
                    poll();
                }
            },
            std::time::Duration::from_secs(4),
        );
    });

    let start = move |_| {
        error.set(String::new());
        busy.set(true);
        store("support_name", &name.get_untracked());
        store("support_phone", &phone.get_untracked());
        let (n, p, tok) = (name.get_untracked(), phone.get_untracked(), token.get_untracked());
        leptos::task::spawn_local(async move {
            match chat_start(n, p, "bn".into(), tok).await {
                Ok(s) => apply(s),
                Err(e) => error.set(err_text(&e)),
            }
            busy.set(false);
        });
    };
    let send = move |_| {
        let msg = text.get_untracked();
        if msg.trim().is_empty() {
            return;
        }
        error.set(String::new());
        text.set(String::new());
        let tok = token.get_untracked();
        leptos::task::spawn_local(async move {
            match chat_send(tok, msg.clone()).await {
                Ok(s) => apply(s),
                Err(e) => {
                    error.set(err_text(&e));
                    text.set(msg);
                }
            }
        });
    };
    let toggle = move |_| {
        open.update(|o| *o = !*o);
        if open.get_untracked() {
            poll();
        }
    };

    let chat_on = move || settings.get().and_then(Result::ok).map(|s| s.chat_enabled).unwrap_or(false);
    let whatsapp = move || settings.get().and_then(Result::ok).map(|s| s.whatsapp_number).unwrap_or_default();
    let visible = move || chat_on() || !whatsapp().is_empty();
    let conversation = move || state.get().and_then(|s| s.conversation);
    let ended = move || conversation().map(|c| c.status == "ended").unwrap_or(false);
    let waiting = move || conversation().map(|c| c.status == "waiting").unwrap_or(false);

    view! {
        <Show when=visible>
            <div class="fixed bottom-6 right-5 z-40 flex flex-col items-end gap-2">
                <Show when=move || open.get()>
                    <section class="flex h-[32rem] max-h-[80vh] w-80 max-w-[92vw] flex-col border border-gray-200 bg-white shadow-2xl">
                        <header class="flex items-center justify-between bg-forest px-4 py-3 text-white">
                            <div>
                                <p class="font-bold leading-tight">"সাপোর্ট / Support"</p>
                                <p class="text-xs text-white/70">"আমরা সাধারণত দ্রুত উত্তর দিই"</p>
                            </div>
                            <button aria-label="Close support" on:click=toggle><Icon d=ic::X cls="w-5 h-5"/></button>
                        </header>
                        <Show when=move || !error.read().is_empty()>
                            <p role="alert" class="bg-red-50 px-3 py-2 text-sm text-red-700">{move || error.get()}</p>
                        </Show>
                        {move || {
                            if !chat_on() {
                                let wa = whatsapp();
                                return view! {
                                    <div class="space-y-3 p-4 text-sm">
                                        <p>"লাইভ চ্যাট এখন বন্ধ আছে। WhatsApp-এ মেসেজ করুন অথবা যোগাযোগ ফর্ম ব্যবহার করুন।"</p>
                                        {(!wa.is_empty()).then(|| view! {
                                            <a class=format!("{BTN} w-full") target="_blank" rel="noopener"
                                                href=format!("https://wa.me/{}", wa.trim_start_matches('+'))>
                                                "WhatsApp-এ মেসেজ করুন"
                                            </a>
                                        })}
                                        <a class="block text-center font-semibold text-brand hover:underline" href="/contact">
                                            "যোগাযোগ ফর্ম / Contact form"
                                        </a>
                                    </div>
                                }.into_any();
                            }
                            match conversation() {
                                None => view! {
                                    <form class="space-y-3 p-4" on:submit=move |ev| { ev.prevent_default(); start(()); }>
                                        <p class="text-sm text-gray-600">
                                            "আপনার প্রশ্ন লিখুন, আমাদের টিম উত্তর দেবে। নাম ও ফোন ঐচ্ছিক।"
                                            <span class="block text-xs">"Ask us anything. Name and phone are optional."</span>
                                        </p>
                                        <div>
                                            <label class=LABEL>"নাম / Name"</label>
                                            <input class=INPUT bind:value=name/>
                                        </div>
                                        <div>
                                            <label class=LABEL>"মোবাইল / Mobile"</label>
                                            <input class=INPUT bind:value=phone placeholder="01XXXXXXXXX"/>
                                        </div>
                                        <button type="submit" class=format!("{BTN} w-full") disabled=move || busy.get()>
                                            {move || if busy.get() { "…" } else { "চ্যাট শুরু করুন / Start chat" }}
                                        </button>
                                        {(!whatsapp().is_empty()).then(|| view! {
                                            <a class="block text-center text-sm font-semibold text-brand hover:underline"
                                                target="_blank" rel="noopener"
                                                href=format!("https://wa.me/{}", whatsapp().trim_start_matches('+'))>
                                                "WhatsApp-এও মেসেজ করতে পারেন"
                                            </a>
                                        })}
                                    </form>
                                }.into_any(),
                                Some(_) => view! {
                                    <div class="flex min-h-0 flex-1 flex-col">
                                        <div class="flex-1 space-y-2 overflow-y-auto px-3 py-3">
                                            {move || state.get().map(|s| s.messages).unwrap_or_default().into_iter().map(|m| match m.from.as_str() {
                                                "system" => view! {
                                                    <p class="text-center text-[11px] text-gray-400">{m.text.clone()}</p>
                                                }.into_any(),
                                                "staff" => view! {
                                                    <div class="flex justify-start">
                                                        <div class="max-w-[85%] bg-gray-100 px-3 py-2">
                                                            <p class="whitespace-pre-wrap text-sm">{m.text.clone()}</p>
                                                            <p class="mt-1 text-[11px] text-gray-400">{m.author_name.clone()}</p>
                                                        </div>
                                                    </div>
                                                }.into_any(),
                                                _ => view! {
                                                    <div class="flex justify-end">
                                                        <div class="max-w-[85%] bg-brand px-3 py-2 text-white">
                                                            <p class="whitespace-pre-wrap text-sm">{m.text.clone()}</p>
                                                        </div>
                                                    </div>
                                                }.into_any(),
                                            }).collect_view()}
                                            <Show when=waiting>
                                                <p class="text-center text-xs text-gray-500">
                                                    "টিমের উত্তরের অপেক্ষায়… / Waiting for our team…"
                                                </p>
                                            </Show>
                                            <Show when=ended>
                                                <div class="space-y-2 text-center">
                                                    <p class="text-xs text-gray-500">"এই চ্যাটটি শেষ হয়েছে। / This chat has ended."</p>
                                                    <button class=BTN on:click=move |_| {
                                                        token.set(String::new());
                                                        store("support_token", "");
                                                        state.set(None);
                                                    }>
                                                        "নতুন চ্যাট / New chat"
                                                    </button>
                                                </div>
                                            </Show>
                                        </div>
                                        <Show when=move || !ended()>
                                            <div class="flex gap-2 border-t border-gray-100 p-3">
                                                <input class=INPUT placeholder="মেসেজ লিখুন… / Type a message…"
                                                    bind:value=text
                                                    on:keydown=move |ev| if ev.key() == "Enter" { send(()) }/>
                                                <button class=BTN on:click=move |_| send(())>"পাঠান"</button>
                                            </div>
                                        </Show>
                                    </div>
                                }.into_any(),
                            }
                        }}
                    </section>
                </Show>
                <button
                    aria-label="Support chat"
                    class="grid h-12 w-12 place-items-center bg-brand text-white shadow-lg hover:bg-brand-dark"
                    on:click=toggle
                >
                    <Icon d=ic::CHAT cls="w-6 h-6"/>
                </button>
            </div>
        </Show>
    }
}

#[component]
pub fn ContactPage() -> impl IntoView {
    let name = RwSignal::new(String::new());
    let phone = RwSignal::new(String::new());
    let email = RwSignal::new(String::new());
    let subject = RwSignal::new(String::new());
    let message = RwSignal::new(String::new());
    let error = RwSignal::new(String::new());
    let sent = RwSignal::new(false);
    let submit = Action::new(|(n, p, e, s, m): &(String, String, String, String, String)| {
        contact_submit(n.clone(), p.clone(), e.clone(), s.clone(), m.clone())
    });
    Effect::new(move |_| match submit.value().get() {
        Some(Ok(())) => sent.set(true),
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    view! {
        <Title text="যোগাযোগ / Contact — Amar Bazar"/>
        <div class="mx-auto max-w-xl px-4 py-10">
            <h1 class="text-2xl font-bold">"যোগাযোগ করুন"</h1>
            <p class="mt-1 text-sm text-gray-600">
                "প্রশ্ন বা সমস্যা জানান, আমরা ইমেইলে উত্তর দেব। জরুরি হলে সাপোর্ট চ্যাট ব্যবহার করুন।"
                <span class="block">"Send us a message and we will reply by email."</span>
            </p>
            <Show when=move || sent.get() fallback=move || view! {
                <form
                    class="mt-6 space-y-3 border border-gray-200 bg-white p-4 shadow-sm"
                    on:submit=move |ev| {
                        ev.prevent_default();
                        error.set(String::new());
                        submit.dispatch((name.get(), phone.get(), email.get(), subject.get(), message.get()));
                    }
                >
                    <div>
                        <label class=LABEL>"নাম / Name *"</label>
                        <input class=INPUT required bind:value=name/>
                    </div>
                    <div class="grid gap-3 sm:grid-cols-2">
                        <div>
                            <label class=LABEL>"ইমেইল / Email *"</label>
                            <input class=INPUT type="email" required bind:value=email/>
                        </div>
                        <div>
                            <label class=LABEL>"মোবাইল / Mobile"</label>
                            <input class=INPUT bind:value=phone placeholder="01XXXXXXXXX"/>
                        </div>
                    </div>
                    <div>
                        <label class=LABEL>"বিষয় / Subject"</label>
                        <input class=INPUT bind:value=subject/>
                    </div>
                    <div>
                        <label class=LABEL>"মেসেজ / Message *"</label>
                        <textarea class=INPUT rows="5" required bind:value=message></textarea>
                    </div>
                    <Show when=move || !error.read().is_empty()>
                        <p role="alert" class="bg-red-50 px-3 py-2 text-sm text-red-700">{move || error.get()}</p>
                    </Show>
                    <button type="submit" class=format!("{BTN} w-full py-2.5") disabled=move || submit.pending().get()>
                        {move || if submit.pending().get() { "…" } else { "পাঠান / Send" }}
                    </button>
                </form>
            }>
                <div class="mt-6 border border-green-200 bg-green-50 p-4 text-sm text-green-800">
                    <p class="font-semibold">"মেসেজ পাঠানো হয়েছে। ধন্যবাদ!"</p>
                    <p>"আমাদের টিম শীঘ্রই উত্তর দেবে।"</p>
                    <a href="/" class=format!("{BTN} mt-3")>"হোমে ফিরুন / Back to home"</a>
                </div>
            </Show>
        </div>
    }
}
