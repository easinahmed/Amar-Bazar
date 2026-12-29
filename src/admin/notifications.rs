//! /admin/notifications (Marketing, admin only): push + SMS campaign composer with
//! live preview, sent history, and settings (order automation, BulkSMSBD, SMTP,
//! VAPID). Sending is enforced admin-only again on the server.

use super::*;
use crate::api::notifications::*;
use crate::model::NotificationSettings;

const CHANNELS: [(&str, &str, &str); 3] = [
    ("push", "Push only", "শুধু পুশ"),
    ("sms", "SMS only", "শুধু SMS"),
    ("both", "Push + SMS", "পুশ + SMS"),
];
const AUDIENCES: [(&str, &str, &str); 5] = [
    ("everyone", "Everyone", "সবাই"),
    ("ordered", "Has ordered", "অর্ডার করেছেন"),
    ("registered", "Registered accounts", "রেজিস্টার্ড অ্যাকাউন্ট"),
    ("guests", "Guests", "গেস্ট"),
    ("one", "One customer (phone)", "একজন কাস্টমার (মোবাইল)"),
];

#[component]
pub fn NotificationsPage() -> impl IntoView {
    let tab = RwSignal::new("composer".to_string());
    let data = Resource::new(|| (), |_| notifications_admin());
    // While a campaign is sending, poll its counts into the history table.
    Effect::new(move |_| {
        set_interval(
            move || {
                let sending = data
                    .get_untracked()
                    .and_then(Result::ok)
                    .map(|d| d.campaigns.iter().any(|c| c.status == "sending"))
                    .unwrap_or(false);
                if sending {
                    data.refetch();
                }
            },
            std::time::Duration::from_secs(5),
        );
    });
    let l = expect_context::<Lang>().0;
    let tab_btn = move |key: &'static str, en: &'static str, bn: &'static str| {
        view! {
            <button
                class=move || if tab.get() == key { "bg-forest px-3 py-1.5 text-xs font-semibold text-white" } else { "bg-white px-3 py-1.5 text-xs font-semibold text-gray-600 ring-1 ring-gray-200" }
                on:click=move |_| tab.set(key.to_string())
            >{move || if l.get() { bn } else { en }}</button>
        }
    };
    view! {
        <div class="space-y-4">
            <div class="flex flex-wrap items-center gap-3">
                <h1 class="text-2xl font-bold">{t("Notifications", "নোটিফিকেশন")}</h1>
                <span class="text-xs text-gray-500">{t("Admin only", "শুধু অ্যাডমিন")}</span>
                <div class="ml-auto flex gap-2">
                    {tab_btn("composer", "Composer", "কম্পোজার")}
                    {tab_btn("history", "Sent history", "পাঠানোর ইতিহাস")}
                    {tab_btn("settings", "Settings", "সেটিংস")}
                </div>
            </div>
            <Transition fallback=Loading>
                {move || data.get().map(|r| match r {
                    Err(e) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
                    Ok(d) => {
                        let settings = StoredValue::new(d.settings.clone());
                        let counts = StoredValue::new(d.counts.clone());
                        let google = d.google_configured;
                        let campaigns = StoredValue::new(d.campaigns.clone());
                        view! {
                            <Show when=move || tab.get() == "composer">
                                <Composer settings=settings.get_value() on_sent=Callback::new(move |_| { data.refetch(); tab.set("history".to_string()); })/>
                            </Show>
                            <Show when=move || tab.get() == "history">
                                <History campaigns=campaigns.get_value()/>
                            </Show>
                            <Show when=move || tab.get() == "settings">
                                <SettingsTab settings=settings.get_value() counts=counts.get_value() google=google
                                    on_saved=Callback::new(move |_| data.refetch())/>
                            </Show>
                        }.into_any()
                    }
                })}
            </Transition>
        </div>
    }
}

#[component]
fn Composer(settings: NotificationSettings, on_sent: Callback<()>) -> impl IntoView {
    let l = expect_context::<Lang>().0;
    let channel = RwSignal::new("push".to_string());
    let audience = RwSignal::new("everyone".to_string());
    let phone = RwSignal::new(String::new());
    let title = RwSignal::new(String::new());
    let message = RwSignal::new(String::new());
    let link = RwSignal::new(String::new());
    let picture = RwSignal::new(Vec::<String>::new());
    let error = RwSignal::new(String::new());
    let armed = RwSignal::new(false);

    // Recipient/cost preview refreshes on channel/audience change or the button,
    // not on every keystroke.
    let tick = RwSignal::new(0i64);
    let preview = Resource::new(
        move || (channel.get(), audience.get(), tick.get()),
        move |(ch, aud, _)| {
            let (ph, msg) = (phone.get_untracked(), message.get_untracked());
            campaign_preview(ch, aud, ph, msg)
        },
    );
    let send = Action::new(|(ch, aud, ph, ti, msg, li, pic): &(String, String, String, String, String, String, String)| {
        campaign_send(ch.clone(), aud.clone(), ph.clone(), ti.clone(), msg.clone(), li.clone(), pic.clone())
    });
    Effect::new(move |_| match send.value().get() {
        Some(Ok(_)) => on_sent.run(()),
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let sms_configured = settings.sms_configured();
    let parts = move || {
        let text = if channel.get() == "both" && !title.get().is_empty() {
            format!("{}: {}", title.get(), message.get())
        } else {
            message.get()
        };
        crate::rules::sms_parts(&text)
    };
    let preview_counts = move || preview.get().and_then(Result::ok).unwrap_or_default();
    view! {
        <div class="grid gap-4 lg:grid-cols-[3fr_2fr]">
            <div class=format!("{CARD} space-y-4")>
                <div>
                    <label class=LABEL>{t("Channel", "চ্যানেল")}</label>
                    <div class="flex flex-wrap gap-2">
                        {CHANNELS.iter().map(|(k, en, bn)| {
                            let (k, en, bn) = (*k, *en, *bn);
                            view! {
                                <button
                                    class=move || if channel.get() == k { "bg-brand px-3 py-1.5 text-xs font-semibold text-white" } else { "bg-white px-3 py-1.5 text-xs font-semibold text-gray-600 ring-1 ring-gray-300" }
                                    on:click=move |_| { channel.set(k.to_string()); armed.set(false); }
                                >{move || if l.get() { bn } else { en }}</button>
                            }
                        }).collect_view()}
                    </div>
                    <Show when=move || channel.get() != "push" && !sms_configured>
                        <p class="mt-2 bg-amber-50 px-3 py-2 text-xs text-amber-800">
                            {t("SMS is not configured yet — save the BulkSMSBD key in Settings first, or the SMS part will fail.",
                               "SMS এখনো সেটআপ হয়নি — আগে সেটিংসে BulkSMSBD কী সেভ করুন, নইলে SMS অংশ ব্যর্থ হবে।")}
                        </p>
                    </Show>
                </div>
                <div class="grid gap-3 sm:grid-cols-2">
                    <div>
                        <label class=LABEL>{t("Audience", "কারা পাবেন")}</label>
                        <select class=INPUT prop:value=move || audience.get()
                            on:change=move |ev| { audience.set(event_target_value(&ev)); armed.set(false); }>
                            {AUDIENCES.iter().map(|(k, en, bn)| {
                                let (k, en, bn) = (*k, *en, *bn);
                                view! { <option value=k>{move || if l.get() { bn } else { en }}</option> }
                            }).collect_view()}
                        </select>
                    </div>
                    <Show when=move || audience.get() == "one">
                        <div>
                            <label class=LABEL>{t("Customer mobile", "কাস্টমারের মোবাইল")}</label>
                            <input class=INPUT type="tel" placeholder="01XXXXXXXXX" bind:value=phone/>
                        </div>
                    </Show>
                </div>
                <Show when=move || channel.get() != "sms">
                    <div>
                        <label class=LABEL>{t("Push title", "পুশ শিরোনাম")}</label>
                        <input class=INPUT maxlength="120" bind:value=title/>
                    </div>
                </Show>
                <div>
                    <label class=LABEL>{t("Message", "বার্তা")}</label>
                    <textarea class=INPUT rows="4" maxlength="1000" bind:value=message></textarea>
                    <p class="mt-1 text-xs text-gray-500">
                        {move || {
                            let (n, unicode) = parts();
                            let chars = message.get().chars().count();
                            if l.get() {
                                format!("{chars} অক্ষর · SMS {n} পার্ট ({})", if unicode { "বাংলা/ইউনিকোড, পার্টে ৭০" } else { "ইংরেজি, পার্টে ১৬০" })
                            } else {
                                format!("{chars} characters · {n} SMS part(s) ({})", if unicode { "Unicode/Bangla, 70 per part" } else { "English, 160 per part" })
                            }
                        }}
                    </p>
                </div>
                <Show when=move || channel.get() != "sms">
                    <div class="grid gap-3 sm:grid-cols-2">
                        <div>
                            <label class=LABEL>{t("Link on tap (optional)", "ট্যাপে লিংক (ঐচ্ছিক)")}</label>
                            <input class=INPUT placeholder="/category/all" bind:value=link/>
                        </div>
                        <div>
                            <label class=LABEL>{t("Picture (optional)", "ছবি (ঐচ্ছিক)")}</label>
                            <ImagesField images=Signal::derive(move || picture.get())
                                set=Callback::new(move |v| picture.set(v)) folder="notifications" max=1/>
                        </div>
                    </div>
                </Show>
                <ErrorLine msg=error/>
                <div class="flex flex-wrap items-center gap-3">
                    <button class=BTN_GHOST on:click=move |_| tick.update(|n| *n += 1)>
                        {t("Preview recipients", "প্রাপক দেখুন")}
                    </button>
                    <Transition fallback=|| ()>
                    <p class="text-sm text-gray-600">
                        {move || {
                            let p = preview_counts();
                            if l.get() {
                                format!("পুশ ডিভাইস {} · SMS নম্বর {} · আনুমানিক SMS খরচ {}", p.push_recipients, p.sms_recipients, format!("৳{:.2}", p.sms_cost_paisa as f64 / 100.0))
                            } else {
                                format!("{} push device(s) · {} SMS number(s) · est. SMS cost {}", p.push_recipients, p.sms_recipients, format!("৳{:.2}", p.sms_cost_paisa as f64 / 100.0))
                            }
                        }}
                    </p>
                    </Transition>
                    <button
                        class="ml-auto bg-brand px-4 py-2 text-sm font-semibold text-white hover:bg-brand-dark disabled:opacity-50"
                        disabled=move || send.pending().get() || message.get().trim().is_empty()
                        on:click=move |_| {
                            if !armed.get() {
                                armed.set(true);
                                tick.update(|n| *n += 1);
                                return;
                            }
                            armed.set(false);
                            error.set(String::new());
                            send.dispatch((
                                channel.get(), audience.get(), phone.get(), title.get(), message.get(), link.get(),
                                picture.get().first().cloned().unwrap_or_default(),
                            ));
                        }
                    >
                        {move || if send.pending().get() {
                            if l.get() { "পাঠানো হচ্ছে…" } else { "Sending…" }
                        } else if armed.get() {
                            if l.get() { "নিশ্চিত? আবার ক্লিক করে পাঠান" } else { "Sure? Click again to send" }
                        } else if l.get() { "পাঠান" } else { "Send campaign" }}
                    </button>
                </div>
            </div>
            <div class="space-y-4">
                <div class=format!("{CARD} space-y-2")>
                    <h3 class="text-sm font-semibold">{t("Push preview", "পুশ প্রিভিউ")}</h3>
                    <div class="border border-gray-200 bg-gray-50 p-3">
                        <p class="text-sm font-bold">{move || if title.get().is_empty() { "Amar Bazar".to_string() } else { title.get() }}</p>
                        <p class="mt-0.5 whitespace-pre-wrap text-sm text-gray-700">{move || message.get()}</p>
                        {move || picture.get().first().map(|u| view! { <img src=u.clone() class="mt-2 max-h-40 w-full object-cover" alt=""/> })}
                        <p class="mt-1 text-xs text-gray-400">{move || if link.get().is_empty() { "/".to_string() } else { link.get() }}</p>
                    </div>
                </div>
                <div class=format!("{CARD} space-y-2")>
                    <h3 class="text-sm font-semibold">{t("SMS preview", "SMS প্রিভিউ")}</h3>
                    <div class="border border-gray-200 bg-gray-50 p-3">
                        <p class="whitespace-pre-wrap text-sm text-gray-700">
                            {move || if title.get().is_empty() || channel.get() == "sms" {
                                message.get()
                            } else {
                                format!("{}: {}", title.get(), message.get())
                            }}
                        </p>
                    </div>
                    <p class="text-xs text-gray-500">
                        {t("Opted-out numbers are always skipped. Push goes only to devices that allowed offers.",
                           "অপ্ট-আউট নম্বরে কখনোই SMS যাবে না। পুশ যাবে শুধু অফার অনুমতি দেওয়া ডিভাইসে।")}
                    </p>
                </div>
            </div>
        </div>
    }
}

#[component]
fn History(campaigns: Vec<crate::model::NotificationCampaign>) -> impl IntoView {
    let l = expect_context::<Lang>().0;
    let channel_label = move |c: &str| match (c, l.get()) {
        ("push", false) => "Push",
        ("push", true) => "পুশ",
        ("sms", _) => "SMS",
        (_, false) => "Push + SMS",
        (_, true) => "পুশ + SMS",
    };
    view! {
        <div class=format!("{CARD} overflow-x-auto p-0")>
            <table class="w-full min-w-[760px] text-sm">
                <thead>
                    <tr class="border-b border-gray-100">
                        <th class=TH>{t("When", "কখন")}</th>
                        <th class=TH>{t("Channel / audience", "চ্যানেল / প্রাপক")}</th>
                        <th class=TH>{t("Message", "বার্তা")}</th>
                        <th class=TH>{t("Push sent/failed", "পুশ সফল/ব্যর্থ")}</th>
                        <th class=TH>{t("SMS sent/failed", "SMS সফল/ব্যর্থ")}</th>
                        <th class=TH>{t("Status", "অবস্থা")}</th>
                        <th class=TH>{t("By", "পাঠিয়েছেন")}</th>
                    </tr>
                </thead>
                <tbody>
                    {campaigns.into_iter().map(|c| {
                        let status_cls = match c.status.as_str() {
                            "done" => "bg-green-100 text-green-800",
                            "failed" => "bg-red-100 text-red-700",
                            _ => "bg-amber-100 text-amber-800",
                        };
                        let status = match (c.status.as_str(), l.get()) {
                            ("done", true) => "সম্পন্ন".to_string(),
                            ("failed", true) => "ব্যর্থ".to_string(),
                            ("sending", true) => "পাঠানো হচ্ছে".to_string(),
                            (other, _) => other.to_string(),
                        };
                        view! {
                            <tr class="border-b border-gray-50 align-top">
                                <td class=TD>{date_time(c.created_at)}</td>
                                <td class=TD>{channel_label(&c.channel)}<br/><span class="text-xs text-gray-500">{c.audience.clone()}{(!c.audience_phone.is_empty()).then(|| format!(" {}", c.audience_phone))}</span></td>
                                <td class=TD>
                                    <span class="font-semibold">{c.title.clone()}</span>
                                    <span class="block max-w-xs truncate text-gray-600">{c.message.clone()}</span>
                                    {(!c.error.is_empty()).then(|| view! { <span class="block max-w-xs text-xs text-red-600">{c.error.clone()}</span> })}
                                </td>
                                <td class=TD>{c.push_sent}" / "{c.push_failed}<span class="text-xs text-gray-400">" ("{c.push_recipients}")"</span></td>
                                <td class=TD>{c.sms_sent}" / "{c.sms_failed}<span class="text-xs text-gray-400">" ("{c.sms_recipients}")"</span></td>
                                <td class=TD><span class=format!("inline-block px-2 py-0.5 text-xs font-semibold {status_cls}")>{status}</span></td>
                                <td class=TD>{c.sender.name.clone()}</td>
                            </tr>
                        }
                    }).collect_view()}
                </tbody>
            </table>
        </div>
    }
}

#[component]
fn Toggle(label: impl Fn() -> &'static str + Send + Sync + 'static, value: RwSignal<bool>) -> impl IntoView {
    view! {
        <label class="flex items-center justify-between gap-3 border border-gray-200 bg-white px-3 py-2 text-sm">
            <span>{label}</span>
            <input type="checkbox" class="h-4 w-4 accent-brand" prop:checked=move || value.get()
                on:change=move |ev| value.set(event_target_checked(&ev))/>
        </label>
    }
}

#[component]
fn SettingsTab(
    settings: NotificationSettings,
    counts: SubscriberCounts,
    google: bool,
    on_saved: Callback<()>,
) -> impl IntoView {
    let push_pending = RwSignal::new(settings.push_pending);
    let push_confirmed = RwSignal::new(settings.push_confirmed);
    let push_processing = RwSignal::new(settings.push_processing);
    let push_shipped = RwSignal::new(settings.push_shipped);
    let push_delivered = RwSignal::new(settings.push_delivered);
    let push_cancelled = RwSignal::new(settings.push_cancelled);
    let sms_on_shipped = RwSignal::new(settings.sms_on_shipped);
    let sms_enabled = RwSignal::new(settings.sms_enabled);
    let api_key = RwSignal::new(settings.bulksmsbd_api_key.clone());
    let sender_id = RwSignal::new(settings.bulksmsbd_sender_id.clone());
    let cost = RwSignal::new(settings.sms_cost_per_part_paisa.to_string());
    let vapid_public = settings.vapid_public_key.clone();
    let vapid_subject = RwSignal::new(settings.vapid_subject.clone());
    let email_enabled = RwSignal::new(settings.email_enabled);
    let smtp_host = RwSignal::new(settings.smtp_host.clone());
    let smtp_port = RwSignal::new(settings.smtp_port.to_string());
    let smtp_user = RwSignal::new(settings.smtp_user.clone());
    let smtp_password = RwSignal::new(settings.smtp_password.clone());
    let smtp_from = RwSignal::new(settings.smtp_from.clone());
    let smtp_from_name = RwSignal::new(settings.smtp_from_name.clone());

    let error = RwSignal::new(String::new());
    let notice = RwSignal::new(String::new());
    let save = Action::new(|s: &NotificationSettings| notification_settings_save(s.clone()));
    Effect::new(move |_| match save.value().get() {
        Some(Ok(_)) => {
            notice.set(if expect_context::<Lang>().0.get_untracked() { "সেভ হয়েছে।".into() } else { "Saved.".into() });
            on_saved.run(());
        }
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let balance = Action::new(|_: &()| sms_balance());
    let test_phone = RwSignal::new(String::new());
    let test_sms = Action::new(|p: &String| sms_test(p.clone()));
    let test_to = RwSignal::new(String::new());
    let test_email = Action::new(|p: &String| email_test(p.clone()));
    for act in [test_sms.value(), test_email.value()] {
        Effect::new(move |_| match act.get() {
            Some(Ok(m)) => notice.set(m),
            Some(Err(e)) => error.set(err_text(&e)),
            None => {}
        });
    }
    let build = move || NotificationSettings {
        push_pending: push_pending.get(),
        push_confirmed: push_confirmed.get(),
        push_processing: push_processing.get(),
        push_shipped: push_shipped.get(),
        push_delivered: push_delivered.get(),
        push_cancelled: push_cancelled.get(),
        sms_on_shipped: sms_on_shipped.get(),
        sms_enabled: sms_enabled.get(),
        bulksmsbd_api_key: api_key.get(),
        bulksmsbd_sender_id: sender_id.get(),
        sms_cost_per_part_paisa: cost.get().trim().parse().unwrap_or(30),
        vapid_subject: vapid_subject.get(),
        email_enabled: email_enabled.get(),
        smtp_host: smtp_host.get(),
        smtp_port: smtp_port.get().trim().parse().unwrap_or(587),
        smtp_user: smtp_user.get(),
        smtp_password: smtp_password.get(),
        smtp_from: smtp_from.get(),
        smtp_from_name: smtp_from_name.get(),
        ..Default::default()
    };
    view! {
        <div class="space-y-4">
            <div class="grid grid-cols-2 gap-3 md:grid-cols-6">
                <Tile label=Signal::derive(t("Push subscribers", "পুশ সাবস্ক্রাইবার")) value=Signal::derive(move || counts.total.to_string())/>
                <Tile label=Signal::derive(t("Offers allowed", "অফার অনুমতি")) value=Signal::derive(move || counts.offers.to_string())/>
                <Tile label=Signal::derive(t("Order updates", "অর্ডার আপডেট")) value=Signal::derive(move || counts.order_updates.to_string())/>
                <Tile label=Signal::derive(t("Registered devices", "রেজিস্টার্ড ডিভাইস")) value=Signal::derive(move || counts.registered.to_string())/>
                <Tile label=Signal::derive(t("Guest devices", "গেস্ট ডিভাইস")) value=Signal::derive(move || counts.guests.to_string())/>
                <Tile label=Signal::derive(t("SMS opt-outs", "SMS অপ্ট-আউট")) value=Signal::derive(move || counts.sms_opt_outs.to_string())/>
            </div>
            <ErrorLine msg=error/>
            <Show when=move || !notice.read().is_empty()>
                <p class="bg-green-50 px-3 py-2 text-sm text-green-800">{move || notice.get()}</p>
            </Show>
            <div class="grid gap-4 lg:grid-cols-2">
                <div class=format!("{CARD} space-y-3")>
                    <h3 class="font-semibold">{t("Order-status push automation", "অর্ডার স্ট্যাটাস পুশ অটোমেশন")}</h3>
                    <p class="text-xs text-gray-500">
                        {t("Sent to the customer's subscribed devices when the status changes, in their language.",
                           "স্ট্যাটাস বদলালে কাস্টমারের সাবস্ক্রাইব করা ডিভাইসে তার ভাষায় যাবে।")}
                    </p>
                    <div class="grid gap-2 sm:grid-cols-2">
                        <Toggle label=t("Pending", "অপেক্ষমাণ") value=push_pending/>
                        <Toggle label=t("Confirmed", "নিশ্চিত") value=push_confirmed/>
                        <Toggle label=t("Processing", "প্রসেসিং") value=push_processing/>
                        <Toggle label=t("Shipped", "পাঠানো হয়েছে") value=push_shipped/>
                        <Toggle label=t("Delivered", "ডেলিভারি সম্পন্ন") value=push_delivered/>
                        <Toggle label=t("Cancelled", "বাতিল") value=push_cancelled/>
                    </div>
                    <Toggle label=t("SMS on shipped (with tracking)", "পাঠালে SMS (ট্র্যাকিংসহ)") value=sms_on_shipped/>
                    <div>
                        <label class=LABEL>{t("VAPID public key (private key stays on the server)", "VAPID পাবলিক কী (প্রাইভেট কী সার্ভারেই থাকে)")}</label>
                        <input class=INPUT readonly prop:value=vapid_public/>
                    </div>
                    <div>
                        <label class=LABEL>{t("VAPID contact (mailto: or https:)", "VAPID যোগাযোগ (mailto: বা https:)")}</label>
                        <input class=INPUT placeholder="mailto:you@example.com" bind:value=vapid_subject/>
                    </div>
                    <p class="text-xs text-gray-500">
                        {if google {
                            t("Google sign-in is configured (GOOGLE_CLIENT_ID/SECRET set).", "Google সাইন-ইন সেটআপ করা আছে (GOOGLE_CLIENT_ID/SECRET দেওয়া)।")()
                        } else {
                            t("Google sign-in is off: set GOOGLE_CLIENT_ID and GOOGLE_CLIENT_SECRET in the server env to show the button.",
                              "Google সাইন-ইন বন্ধ: বাটন দেখাতে সার্ভার env-তে GOOGLE_CLIENT_ID ও GOOGLE_CLIENT_SECRET দিন।")()
                        }}
                    </p>
                </div>
                <div class="space-y-4">
                    <div class=format!("{CARD} space-y-3")>
                        <h3 class="font-semibold">{t("SMS — BulkSMSBD", "SMS — BulkSMSBD")}</h3>
                        <Toggle label=t("SMS enabled", "SMS চালু") value=sms_enabled/>
                        <div>
                            <label class=LABEL>{t("API key (masked; empty keeps saved)", "API কী (মাস্ক করা; খালি রাখলে আগেরটাই থাকবে)")}</label>
                            <input class=INPUT type="password" autocomplete="off" bind:value=api_key/>
                        </div>
                        <div class="grid gap-3 sm:grid-cols-2">
                            <div>
                                <label class=LABEL>{t("Sender ID", "সেন্ডার আইডি")}</label>
                                <input class=INPUT bind:value=sender_id/>
                            </div>
                            <div>
                                <label class=LABEL>{t("Cost per SMS part (paisa, preview only)", "প্রতি SMS পার্টের খরচ (পয়সা, শুধু প্রিভিউ)")}</label>
                                <input class=INPUT type="number" min="0" bind:value=cost/>
                            </div>
                        </div>
                        <div class="flex flex-wrap items-center gap-2">
                            <button class=BTN_GHOST disabled=move || balance.pending().get()
                                on:click=move |_| { balance.dispatch(()); }>
                                {t("Check balance", "ব্যালান্স দেখুন")}
                            </button>
                            {move || balance.value().get().map(|r| match r {
                                Ok(b) => view! { <span class="text-sm font-semibold">{format!("৳{b}")}</span> }.into_any(),
                                Err(e) => view! { <span class="text-sm text-red-600">{err_text(&e)}</span> }.into_any(),
                            })}
                        </div>
                        <div class="flex flex-wrap items-center gap-2">
                            <input class=format!("{INPUT} max-w-48") type="tel" placeholder="01XXXXXXXXX" bind:value=test_phone/>
                            <button class=BTN_GHOST disabled=move || test_sms.pending().get()
                                on:click=move |_| { error.set(String::new()); test_sms.dispatch(test_phone.get()); }>
                                {t("Send test SMS", "টেস্ট SMS পাঠান")}
                            </button>
                        </div>
                    </div>
                    <div class=format!("{CARD} space-y-3")>
                        <h3 class="font-semibold">{t("Email — SMTP", "ইমেইল — SMTP")}</h3>
                        <p class="text-xs text-gray-500">
                            {t("Used for password reset, email verification and contact replies. Without it, mail is logged as unsent.",
                               "পাসওয়ার্ড রিসেট, ইমেইল ভেরিফিকেশন ও কন্টাক্ট রিপ্লাইয়ে ব্যবহৃত হয়। না থাকলে মেইল unsent হিসেবে লগ হবে।")}
                        </p>
                        <Toggle label=t("Email enabled", "ইমেইল চালু") value=email_enabled/>
                        <div class="grid gap-3 sm:grid-cols-[3fr_1fr]">
                            <div>
                                <label class=LABEL>{t("SMTP host", "SMTP হোস্ট")}</label>
                                <input class=INPUT placeholder="smtp.gmail.com" bind:value=smtp_host/>
                            </div>
                            <div>
                                <label class=LABEL>{t("Port", "পোর্ট")}</label>
                                <input class=INPUT type="number" bind:value=smtp_port/>
                            </div>
                        </div>
                        <div class="grid gap-3 sm:grid-cols-2">
                            <div>
                                <label class=LABEL>{t("SMTP user", "SMTP ইউজার")}</label>
                                <input class=INPUT autocomplete="off" bind:value=smtp_user/>
                            </div>
                            <div>
                                <label class=LABEL>{t("SMTP password (masked; empty keeps saved)", "SMTP পাসওয়ার্ড (মাস্ক করা; খালি রাখলে আগেরটাই)")}</label>
                                <input class=INPUT type="password" autocomplete="off" bind:value=smtp_password/>
                            </div>
                            <div>
                                <label class=LABEL>{t("From email", "প্রেরকের ইমেইল")}</label>
                                <input class=INPUT type="email" bind:value=smtp_from/>
                            </div>
                            <div>
                                <label class=LABEL>{t("From name", "প্রেরকের নাম")}</label>
                                <input class=INPUT bind:value=smtp_from_name/>
                            </div>
                        </div>
                        <div class="flex flex-wrap items-center gap-2">
                            <input class=format!("{INPUT} max-w-64") type="email" placeholder="you@example.com" bind:value=test_to/>
                            <button class=BTN_GHOST disabled=move || test_email.pending().get()
                                on:click=move |_| { error.set(String::new()); test_email.dispatch(test_to.get()); }>
                                {t("Send test email", "টেস্ট ইমেইল পাঠান")}
                            </button>
                        </div>
                    </div>
                </div>
            </div>
            <button
                class="bg-brand px-5 py-2.5 text-sm font-semibold text-white hover:bg-brand-dark disabled:opacity-50"
                disabled=move || save.pending().get()
                on:click=move |_| { error.set(String::new()); notice.set(String::new()); save.dispatch(build()); }
            >
                {t("Save notification settings", "নোটিফিকেশন সেটিংস সেভ করুন")}
            </button>
        </div>
    }
}
