use super::*;
use crate::api::support::*;
use crate::model::{Conversation, SupportSettings};

fn status_label(c: &Conversation, bn: bool) -> &'static str {
    match (c.kind.as_str(), c.status.as_str(), bn) {
        ("chat", "waiting", false) => "Waiting",
        ("chat", "waiting", true) => "অপেক্ষমাণ",
        ("chat", "active", false) => "Active chat",
        ("chat", "active", true) => "চলমান চ্যাট",
        ("chat", "ended", false) => "Ended",
        ("chat", "ended", true) => "শেষ হয়েছে",
        ("contact", "new", false) => "New contact",
        ("contact", "new", true) => "নতুন যোগাযোগ",
        ("contact", "replied", false) => "Replied",
        ("contact", "replied", true) => "উত্তর দেওয়া হয়েছে",
        ("contact", "closed", false) => "Closed",
        ("contact", "closed", true) => "বন্ধ",
        _ => "—",
    }
}

fn status_color(c: &Conversation) -> &'static str {
    match (c.kind.as_str(), c.status.as_str()) {
        ("chat", "waiting") | ("contact", "new") => "bg-amber-100 text-amber-800",
        ("chat", "active") => "bg-green-100 text-green-800",
        ("contact", "replied") => "bg-blue-100 text-blue-800",
        _ => "bg-gray-100 text-gray-600",
    }
}

fn display_name(c: &Conversation, bn: bool) -> String {
    if !c.customer_name.is_empty() {
        c.customer_name.clone()
    } else if !c.phone.is_empty() {
        c.phone.clone()
    } else if bn {
        "অতিথি".into()
    } else {
        "Guest".into()
    }
}

const FILTERS: [(&str, &str, &str); 6] = [
    ("all", "All", "সব"),
    ("waiting", "Waiting", "অপেক্ষমাণ"),
    ("active", "Active", "চলমান"),
    ("ended", "Ended", "শেষ"),
    ("contact", "Contact", "যোগাযোগ"),
    ("unread", "Unread", "না পড়া"),
];

#[component]
pub fn Conversations() -> impl IntoView {
    let l = expect_context::<Lang>().0;
    let filter = RwSignal::new("all".to_string());
    let search = RwSignal::new(String::new());
    let q = RwSignal::new(String::new());
    let list = Resource::new(move || (filter.get(), q.get()), |(f, q)| admin_conversations(f, q));
    let selected = RwSignal::new(String::new());
    let thread = Resource::new(move || selected.get(), |id| async move {
        if id.is_empty() {
            Err(ServerFnError::new(""))
        } else {
            admin_conversation(id).await
        }
    });
    let error = RwSignal::new(String::new());
    let reply = RwSignal::new(String::new());
    let show_settings = RwSignal::new(false);

    // Keep the inbox fresh while the page is open.
    Effect::new(move |_| {
        set_interval(
            move || {
                list.refetch();
                if !selected.get_untracked().is_empty() {
                    thread.refetch();
                }
            },
            std::time::Duration::from_secs(15),
        );
    });

    let reply_act = Action::new(|(id, text): &(String, String)| admin_reply(id.clone(), text.clone()));
    let action_act = Action::new(|(id, a): &(String, String)| admin_conversation_action(id.clone(), a.clone()));
    for act_value in [reply_act.value(), action_act.value()] {
        Effect::new(move |_| match act_value.get() {
            Some(Ok(_)) => {
                reply.set(String::new());
                thread.refetch();
                list.refetch();
            }
            Some(Err(e)) => error.set(err_text(&e)),
            None => {}
        });
    }
    let send_reply = move |_| {
        let text = reply.get();
        let id = selected.get_untracked();
        if text.trim().is_empty() || id.is_empty() {
            return;
        }
        error.set(String::new());
        reply_act.dispatch((id, text));
    };
    let do_action = move |a: &'static str| {
        let id = selected.get_untracked();
        if !id.is_empty() {
            error.set(String::new());
            action_act.dispatch((id, a.to_string()));
        }
    };

    view! {
        <div class="space-y-4">
            <div class="flex flex-wrap items-center gap-3">
                <h1 class="text-2xl font-bold">{t("Conversations", "কথোপকথন")}</h1>
                <button class=format!("{BTN_GHOST} ml-auto") on:click=move |_| show_settings.update(|s| *s = !*s)>
                    {t("Support settings", "সাপোর্ট সেটিংস")}
                </button>
            </div>
            <ErrorLine msg=error/>
            <Show when=move || show_settings.get()>
                <SupportSettingsCard/>
            </Show>

            <div class="flex flex-wrap items-center gap-2">
                {FILTERS.map(|(key, en, bn)| view! {
                    <button
                        class=move || if filter.get() == key {
                            "bg-brand px-3 py-1.5 text-xs font-semibold text-white"
                        } else {
                            "border border-gray-300 bg-white px-3 py-1.5 text-xs font-semibold text-ink hover:border-brand"
                        }
                        on:click=move |_| filter.set(key.to_string())
                    >
                        {move || if l.get() { bn } else { en }}
                    </button>
                })}
                <input class=format!("{INPUT} max-w-xs") placeholder=t("Search name, phone, email — Enter", "নাম, ফোন, ইমেইল খুঁজুন — Enter")
                    bind:value=search on:keydown=move |ev| if ev.key() == "Enter" { q.set(search.get_untracked()) }/>
            </div>

            <div class="grid gap-3 lg:grid-cols-[22rem_1fr]">
                <section class=format!("{CARD} max-h-[75vh] overflow-y-auto p-0")>
                    <Transition fallback=Loading>
                        {move || list.get().map(|r| match r {
                            Err(e) => view! { <p class="p-4 text-red-600">{err_text(&e)}</p> }.into_any(),
                            Ok(rows) if rows.is_empty() => view! {
                                <p class="p-4 text-sm text-gray-500">{t("No conversations here yet.", "এখানে এখনো কোনো কথোপকথন নেই।")}</p>
                            }.into_any(),
                            Ok(rows) => rows.into_iter().map(|c| {
                                let id = c.id.clone();
                                let id_class = id.clone();
                                let unread = c.unread_staff;
                                let c_name = c.clone();
                                let c_status = c.clone();
                                view! {
                                    <button
                                        class=move || if selected.get() == id_class {
                                            "block w-full border-b border-gray-100 bg-brand/5 px-3 py-2.5 text-left"
                                        } else {
                                            "block w-full border-b border-gray-100 px-3 py-2.5 text-left hover:bg-gray-50"
                                        }
                                        on:click=move |_| selected.set(id.clone())
                                    >
                                        <span class="flex items-center gap-2">
                                            <span class="min-w-0 flex-1 truncate text-sm font-semibold">
                                                {move || display_name(&c_name, l.get())}
                                            </span>
                                            {(unread > 0).then(|| view! {
                                                <span class="bg-red-600 px-1.5 text-[11px] font-bold leading-5 text-white">{unread}</span>
                                            })}
                                            <span class="shrink-0 text-[11px] text-gray-400">{date_time(c.last_message_at)}</span>
                                        </span>
                                        <span class="mt-1 flex items-center gap-2">
                                            <span class=format!("px-2 py-0.5 text-[11px] font-semibold {}", status_color(&c))>
                                                {move || status_label(&c_status, l.get())}
                                            </span>
                                            {(!c.assigned_name.is_empty()).then(|| view! {
                                                <span class="text-[11px] text-gray-500">{c.assigned_name.clone()}</span>
                                            })}
                                        </span>
                                        <span class="mt-1 block truncate text-xs text-gray-600">
                                            {if c.subject.is_empty() { c.last_message.clone() } else { c.subject.clone() }}
                                        </span>
                                    </button>
                                }
                            }).collect_view().into_any(),
                        })}
                    </Transition>
                </section>

                <section class=format!("{CARD} flex min-h-[50vh] flex-col p-0")>
                    {move || {
                        if selected.get().is_empty() {
                            return view! {
                                <div class="grid flex-1 place-items-center p-8 text-center text-sm text-gray-500">
                                    {t("Pick a conversation to read and reply.", "পড়তে ও উত্তর দিতে একটি কথোপকথন বেছে নিন।")}
                                </div>
                            }.into_any();
                        }
                        match thread.get() {
                            None => view! { <Loading/> }.into_any(),
                            Some(Err(e)) => view! { <p class="p-4 text-red-600">{err_text(&e)}</p> }.into_any(),
                            Some(Ok(th)) => {
                                let c = th.conversation.clone();
                                let c_name = c.clone();
                                let c_status = c.clone();
                                let is_chat = c.kind == "chat";
                                let wa = c.phone.clone();
                                view! {
                                    <div class="border-b border-gray-100 px-4 py-3">
                                        <div class="flex flex-wrap items-center gap-2">
                                            <h2 class="font-bold">{move || display_name(&c_name, l.get())}</h2>
                                            <span class=format!("px-2 py-0.5 text-[11px] font-semibold {}", status_color(&c))>
                                                {move || status_label(&c_status, l.get())}
                                            </span>
                                            {(!c.assigned_name.is_empty()).then(|| view! {
                                                <span class="text-xs text-gray-500">
                                                    {t("Handled by", "দায়িত্বে")}": "{c.assigned_name.clone()}
                                                </span>
                                            })}
                                        </div>
                                        <p class="mt-1 text-xs text-gray-500">
                                            {[c.phone.clone(), c.email.clone(), c.subject.clone()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")}
                                        </p>
                                        <div class="mt-2 flex flex-wrap gap-2">
                                            {(is_chat && c.status == "waiting").then(|| view! {
                                                <button class=BTN_SM on:click=move |_| do_action("accept")>{t("Accept chat", "চ্যাট গ্রহণ করুন")}</button>
                                            })}
                                            {(is_chat && c.status == "active").then(|| view! {
                                                <>
                                                    <button class=BTN_GHOST on:click=move |_| do_action("takeover")>{t("Take over", "দায়িত্ব নিন")}</button>
                                                    <button class=BTN_GHOST on:click=move |_| do_action("end")>{t("End chat", "চ্যাট শেষ করুন")}</button>
                                                </>
                                            })}
                                            {(is_chat && c.status == "ended").then(|| view! {
                                                <button class=BTN_GHOST on:click=move |_| do_action("reopen")>{t("Reopen", "আবার খুলুন")}</button>
                                            })}
                                            {(!is_chat && c.status != "closed").then(|| view! {
                                                <button class=BTN_GHOST on:click=move |_| do_action("close")>{t("Close", "বন্ধ করুন")}</button>
                                            })}
                                            {(!is_chat && c.status == "closed").then(|| view! {
                                                <button class=BTN_GHOST on:click=move |_| do_action("reopen")>{t("Reopen", "আবার খুলুন")}</button>
                                            })}
                                            {(!wa.is_empty()).then(|| view! {
                                                <a class=BTN_GHOST target="_blank" rel="noopener"
                                                    href=format!("https://wa.me/{}", wa.trim_start_matches('+'))>
                                                    "WhatsApp"
                                                </a>
                                            })}
                                        </div>
                                    </div>
                                    <div class="max-h-[55vh] flex-1 space-y-2 overflow-y-auto px-4 py-3">
                                        {th.messages.into_iter().map(|m| match m.from.as_str() {
                                            "system" => view! {
                                                <p class="text-center text-[11px] text-gray-400">{m.text.clone()}" · "{date_time(m.at)}</p>
                                            }.into_any(),
                                            "staff" => view! {
                                                <div class="flex justify-end">
                                                    <div class="max-w-[80%] bg-brand px-3 py-2 text-white">
                                                        <p class="whitespace-pre-wrap text-sm">{m.text.clone()}</p>
                                                        <p class="mt-1 text-[11px] text-white/70">
                                                            {m.author_name.clone()}" · "{date_time(m.at)}
                                                            {m.unsent.then(|| view! {
                                                                <span class="ml-2 bg-white/20 px-1 font-semibold">
                                                                    {t("stored, email not sent yet", "সংরক্ষিত, ইমেইল এখনো পাঠানো হয়নি")}
                                                                </span>
                                                            })}
                                                        </p>
                                                    </div>
                                                </div>
                                            }.into_any(),
                                            _ => view! {
                                                <div class="flex justify-start">
                                                    <div class="max-w-[80%] bg-gray-100 px-3 py-2">
                                                        <p class="whitespace-pre-wrap text-sm">{m.text.clone()}</p>
                                                        <p class="mt-1 text-[11px] text-gray-400">{m.author_name.clone()}" · "{date_time(m.at)}</p>
                                                    </div>
                                                </div>
                                            }.into_any(),
                                        }).collect_view()}
                                    </div>
                                    <div class="border-t border-gray-100 px-4 py-3">
                                        {(!is_chat).then(|| view! {
                                            <p class="mb-2 bg-amber-50 px-3 py-2 text-xs text-amber-800">
                                                {t("Email sending is not set up yet: replies are stored here and marked unsent. Use WhatsApp or phone to reach the customer.",
                                                   "ইমেইল পাঠানো এখনো চালু হয়নি: উত্তর এখানে সংরক্ষিত থাকবে ও না-পাঠানো হিসেবে চিহ্নিত হবে। কাস্টমারের সঙ্গে WhatsApp বা ফোনে যোগাযোগ করুন।")}
                                            </p>
                                        })}
                                        <div class="flex gap-2">
                                            <textarea class=INPUT rows="2"
                                                placeholder=t("Reply — Enter to send, Shift+Enter for a new line", "উত্তর লিখুন — পাঠাতে Enter, নতুন লাইনে Shift+Enter")
                                                bind:value=reply
                                                on:keydown=move |ev| {
                                                    if ev.key() == "Enter" && !ev.shift_key() {
                                                        ev.prevent_default();
                                                        send_reply(());
                                                    }
                                                }></textarea>
                                            <button class=BTN_SM disabled=move || reply_act.pending().get()
                                                on:click=move |_| send_reply(())>
                                                {t("Send", "পাঠান")}
                                            </button>
                                        </div>
                                    </div>
                                }.into_any()
                            }
                        }
                    }}
                </section>
            </div>
        </div>
    }
}

#[component]
fn SupportSettingsCard() -> impl IntoView {
    let settings = Resource::new(|| (), |_| support_settings_get());
    let chat_enabled = RwSignal::new(true);
    let whatsapp = RwSignal::new(String::new());
    let error = RwSignal::new(String::new());
    let notice = RwSignal::new(String::new());
    Effect::new(move |_| {
        if let Some(Ok(s)) = settings.get() {
            chat_enabled.set(s.chat_enabled);
            whatsapp.set(s.whatsapp_number);
        }
    });
    let save = Action::new(|s: &SupportSettings| support_settings_save(s.clone()));
    Effect::new(move |_| match save.value().get() {
        Some(Ok(_)) => notice.set(if expect_context::<Lang>().0.get_untracked() { "সাপোর্ট সেটিংস সংরক্ষিত হয়েছে।" } else { "Support settings saved." }.into()),
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    view! {
        <form
            class=format!("{CARD} space-y-3")
            on:submit=move |ev| {
                ev.prevent_default();
                error.set(String::new());
                notice.set(String::new());
                save.dispatch(SupportSettings {
                    chat_enabled: chat_enabled.get(),
                    whatsapp_number: whatsapp.get(),
                    ..Default::default()
                });
            }
        >
            <h2 class="font-semibold">{t("Support settings", "সাপোর্ট সেটিংস")}</h2>
            <ErrorLine msg=error/>
            <Show when=move || !notice.read().is_empty()>
                <p class="bg-green-50 px-3 py-2 text-sm text-green-800">{move || notice.get()}</p>
            </Show>
            <label class="flex items-center gap-2 text-sm">
                <input type="checkbox" bind:checked=chat_enabled/>
                {t("Live chat widget on the storefront", "স্টোরফ্রন্টে লাইভ চ্যাট উইজেট")}
            </label>
            <div class="max-w-sm">
                <label class=LABEL>{t("WhatsApp number (with country code)", "WhatsApp নম্বর (কান্ট্রি কোডসহ)")}</label>
                <input class=INPUT bind:value=whatsapp placeholder="8801XXXXXXXXX"/>
                <p class="mt-1 text-xs text-gray-500">
                    {t("Shown in the support widget and used as the fallback when chat is off.",
                       "সাপোর্ট উইজেটে দেখানো হয়; চ্যাট বন্ধ থাকলে বিকল্প হিসেবে কাজ করে।")}
                </p>
            </div>
            <button type="submit" class=BTN_SM disabled=move || save.pending().get()>
                {t("Save settings", "সেটিংস সংরক্ষণ করুন")}
            </button>
        </form>
    }
}
