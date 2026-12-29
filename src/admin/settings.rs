use super::*;
use crate::api::auth::{change_password, update_name};
use crate::api::settings::*;
use crate::model::{PaymentSettings, PublicUser, ShopSettings};

/// Own account: name, password, notification prefs, panel display. All staff.
#[component]
pub fn SettingsPage() -> impl IntoView {
    let me = expect_context::<MeResource>();
    view! {
        <div class="space-y-4">
            <h1 class="text-2xl font-bold">{t("Settings", "সেটিংস")}</h1>
            <Transition fallback=Loading>
                {move || me.get().map(|r| match r {
                    Ok(Some(u)) => view! { <AccountCards user=u/> }.into_any(),
                    _ => view! { <p class="text-red-600">{t("Please sign in again.", "আবার সাইন ইন করুন।")}</p> }.into_any(),
                })}
            </Transition>
        </div>
    }
}

#[component]
fn AccountCards(user: PublicUser) -> impl IntoView {
    let error = RwSignal::new(String::new());
    let notice = RwSignal::new(String::new());
    let l = expect_context::<Lang>().0;
    let ok = move |en: &'static str, bn: &'static str| {
        error.set(String::new());
        notice.set(if l.get_untracked() { bn } else { en }.to_string());
    };

    let name = RwSignal::new(user.full_name.clone());
    let save_name = Action::new(|n: &String| update_name(n.clone()));
    Effect::new(move |_| match save_name.value().get() {
        Some(Ok(_)) => ok("Name saved.", "নাম সেভ হয়েছে।"),
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });

    let current = RwSignal::new(String::new());
    let new_pw = RwSignal::new(String::new());
    let confirm_pw = RwSignal::new(String::new());
    let save_pw = Action::new(|(c, n): &(String, String)| change_password(c.clone(), n.clone()));
    Effect::new(move |_| match save_pw.value().get() {
        Some(Ok(())) => {
            current.set(String::new());
            new_pw.set(String::new());
            confirm_pw.set(String::new());
            ok("Password changed. Other sessions have been signed out.", "পাসওয়ার্ড বদলানো হয়েছে। অন্য সেশনগুলো সাইন আউট হয়ে গেছে।");
        }
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let submit_pw = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if new_pw.get() != confirm_pw.get() {
            error.set("New passwords do not match".into());
            return;
        }
        error.set(String::new());
        notice.set(String::new());
        save_pw.dispatch((current.get(), new_pw.get()));
    };

    let notify_order = RwSignal::new(user.notify_new_order);
    let notify_task = RwSignal::new(user.notify_task);
    let notify_message = RwSignal::new(user.notify_message);
    let save_prefs = Action::new(|(a, b, c): &(bool, bool, bool)| save_notify_prefs(*a, *b, *c));
    Effect::new(move |_| match save_prefs.value().get() {
        Some(Ok(_)) => ok("Notification preferences saved.", "নোটিফিকেশন পছন্দ সেভ হয়েছে।"),
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });

    let is_admin = user.role == "admin";
    let role = user.role.clone();
    view! {
        <div class="space-y-4">
            <ErrorLine msg=error/>
            <Show when=move || !notice.read().is_empty()>
                <p class="bg-green-50 px-3 py-2 text-sm text-green-800">{move || notice.get()}</p>
            </Show>
            <div class="grid gap-4 lg:grid-cols-2">
                <div class=format!("{CARD} space-y-3")>
                    <h2 class="font-semibold">{t("Account", "অ্যাকাউন্ট")}</h2>
                    <div>
                        <label class=LABEL>{t("Full name", "পুরো নাম")}</label>
                        <input class=INPUT bind:value=name/>
                    </div>
                    <p class="text-sm text-gray-600">{user.email.clone()}" · "{role}</p>
                    <button class=BTN_SM disabled=move || save_name.pending().get()
                        on:click=move |_| { notice.set(String::new()); save_name.dispatch(name.get()); }>
                        {t("Save name", "নাম সেভ করুন")}
                    </button>
                </div>

                <form on:submit=submit_pw class=format!("{CARD} space-y-3")>
                    <h2 class="font-semibold">{t("Change password", "পাসওয়ার্ড বদলান")}</h2>
                    <div>
                        <label class=LABEL>{t("Current password", "বর্তমান পাসওয়ার্ড")}</label>
                        <input class=INPUT type="password" required autocomplete="current-password" bind:value=current/>
                    </div>
                    <div>
                        <label class=LABEL>{t("New password (at least 8 characters)", "নতুন পাসওয়ার্ড (কমপক্ষে ৮ অক্ষর)")}</label>
                        <input class=INPUT type="password" required minlength="8" autocomplete="new-password" bind:value=new_pw/>
                    </div>
                    <div>
                        <label class=LABEL>{t("Confirm new password", "নতুন পাসওয়ার্ড আবার লিখুন")}</label>
                        <input class=INPUT type="password" required minlength="8" autocomplete="new-password" bind:value=confirm_pw/>
                    </div>
                    <button type="submit" class=BTN_SM disabled=move || save_pw.pending().get()>
                        {t("Change password", "পাসওয়ার্ড বদলান")}
                    </button>
                </form>

                <div class=format!("{CARD} space-y-3")>
                    <h2 class="font-semibold">{t("Email notifications", "ইমেইল নোটিফিকেশন")}</h2>
                    <p class="text-sm text-gray-600">{t("Email me about:", "আমাকে ইমেইল করুন:")}</p>
                    <label class="flex items-center gap-2 text-sm">
                        <input type="checkbox" bind:checked=notify_order/>{t("New orders", "নতুন অর্ডার")}
                    </label>
                    <label class="flex items-center gap-2 text-sm">
                        <input type="checkbox" bind:checked=notify_task/>{t("Tasks assigned to me", "আমাকে দেওয়া টাস্ক")}
                    </label>
                    <label class="flex items-center gap-2 text-sm">
                        <input type="checkbox" bind:checked=notify_message/>{t("Customer messages", "কাস্টমারের মেসেজ")}
                    </label>
                    <button class=BTN_SM disabled=move || save_prefs.pending().get()
                        on:click=move |_| { notice.set(String::new()); save_prefs.dispatch((notify_order.get(), notify_task.get(), notify_message.get())); }>
                        {t("Save preferences", "পছন্দ সেভ করুন")}
                    </button>
                </div>

                <div class=format!("{CARD} space-y-3")>
                    <h2 class="font-semibold">{t("Panel display", "প্যানেলের ভাষা")}</h2>
                    <p class="text-sm text-gray-600">
                        {t("Panel language is kept on this device. Use the switch here or in the top bar.",
                           "প্যানেলের ভাষা এই ডিভাইসে রাখা হয়। এখানে বা উপরের বার থেকে বদলান।")}
                    </p>
                    <LangSwitch/>
                    {is_admin.then(|| view! {
                        <div class="flex flex-wrap gap-2 border-t border-gray-100 pt-3">
                            <A href="/admin/team" attr:class=BTN_GHOST>{t("Team", "টিম")}</A>
                            <A href="/admin/settings/payments" attr:class=BTN_GHOST>{t("Payment settings", "পেমেন্ট সেটিংস")}</A>
                        </div>
                    })}
                </div>
            </div>
        </div>
    }
}

// ---------- payments settings (admin only) ----------

/// (gateway key, display name, [(credential key, EN label, BN label, multiline)])
const GATEWAYS: [(&str, &str, &[(&str, &str, &str, bool)]); 3] = [
    (
        "bkash",
        "bKash",
        &[
            ("app_key", "App key", "অ্যাপ কী", false),
            ("app_secret", "App secret", "অ্যাপ সিক্রেট", false),
            ("username", "Username", "ইউজারনেম", false),
            ("password", "Password", "পাসওয়ার্ড", false),
        ],
    ),
    (
        "nagad",
        "Nagad",
        &[
            ("merchant_id", "Merchant ID", "মার্চেন্ট আইডি", false),
            ("merchant_number", "Merchant number", "মার্চেন্ট নম্বর", false),
            ("private_key", "Merchant private key (PEM)", "মার্চেন্ট প্রাইভেট কী (PEM)", true),
            ("pg_public_key", "Nagad PG public key (PEM)", "নগদ PG পাবলিক কী (PEM)", true),
        ],
    ),
    (
        "sslcommerz",
        "SSLCommerz",
        &[("store_id", "Store ID", "স্টোর আইডি", false), ("store_password", "Store password", "স্টোর পাসওয়ার্ড", false)],
    ),
];

#[component]
pub fn PaymentSettingsPage() -> impl IntoView {
    let payment = Resource::new(|| (), |_| get_payment_settings());
    let shop = Resource::new(|| (), |_| get_shop_settings());
    view! {
        <div class="space-y-4">
            <h1 class="text-2xl font-bold">{t("Payment settings", "পেমেন্ট সেটিংস")}</h1>
            <p class="text-sm text-gray-600">
                {t("Gateway credentials are stored on the server and shown masked only. Leave a credential field as it is to keep the saved value; type a new value to replace it.",
                   "গেটওয়ের তথ্য সার্ভারে থাকে এবং শুধু আড়াল করে দেখানো হয়। সেভ করা মান রাখতে ফিল্ডটি যেমন আছে তেমন রাখুন; বদলাতে নতুন মান লিখুন।")}
            </p>
            <Transition fallback=Loading>
                {move || payment.get().map(|r| match r {
                    Err(e) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
                    Ok(s) => view! { <GatewayForm initial=s/> }.into_any(),
                })}
            </Transition>
            <Transition fallback=Loading>
                {move || shop.get().map(|r| match r {
                    Err(e) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
                    Ok(s) => view! { <ShopForm initial=s/> }.into_any(),
                })}
            </Transition>
        </div>
    }
}

#[component]
fn GatewayForm(initial: PaymentSettings) -> impl IntoView {
    let l = expect_context::<Lang>().0;
    let settings = RwSignal::new(initial);
    let error = RwSignal::new(String::new());
    let notice = RwSignal::new(String::new());
    let save = Action::new(|s: &PaymentSettings| save_payment_settings(s.clone()));
    let test = Action::new(|g: &String| test_gateway(g.clone()));
    Effect::new(move |_| match save.value().get() {
        Some(Ok(s)) => {
            settings.set(s);
            error.set(String::new());
            notice.set(if l.get_untracked() { "পেমেন্ট সেটিংস সেভ হয়েছে।" } else { "Payment settings saved." }.into());
        }
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    Effect::new(move |_| match test.value().get() {
        Some(Ok(r)) => {
            error.set(String::new());
            notice.set(r.message.clone());
            settings.update(|s| {
                if let Some(g) = s.gateway_mut(&r.gateway) {
                    g.last_test_at = r.tested_at;
                    g.last_test_result = r.message.clone();
                }
            });
        }
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    view! {
        <div class="space-y-4">
            <ErrorLine msg=error/>
            <Show when=move || !notice.read().is_empty()>
                <p class="bg-amber-50 px-3 py-2 text-sm text-amber-900">{move || notice.get()}</p>
            </Show>
            {GATEWAYS.iter().map(|(key, title, fields)| {
                let key = *key;
                let fields = *fields;
                view! {
                    <div class=format!("{CARD} space-y-3")>
                        <div class="flex flex-wrap items-center gap-3">
                            <h2 class="text-lg font-semibold">{*title}</h2>
                            <label class="ml-auto flex items-center gap-2 text-sm font-semibold">
                                <input type="checkbox"
                                    prop:checked=move || settings.read().gateway(key).map(|g| g.enabled).unwrap_or(false)
                                    on:change=move |ev| settings.update(|s| { if let Some(g) = s.gateway_mut(key) { g.enabled = event_target_checked(&ev) } })/>
                                {t("Enabled", "চালু")}
                            </label>
                        </div>
                        <div class="grid gap-3 sm:grid-cols-2">
                            <div>
                                <label class=LABEL>{t("Mode", "মোড")}</label>
                                <select class=INPUT on:change=move |ev| settings.update(|s| { if let Some(g) = s.gateway_mut(key) { g.mode = event_target_value(&ev) } })>
                                    <option value="sandbox" selected=move || settings.read().gateway(key).map(|g| g.mode == "sandbox").unwrap_or(true)>{t("Sandbox (test)", "স্যান্ডবক্স (টেস্ট)")}</option>
                                    <option value="live" selected=move || settings.read().gateway(key).map(|g| g.mode == "live").unwrap_or(false)>{t("Live", "লাইভ")}</option>
                                </select>
                            </div>
                            <div>
                                <label class=LABEL>{t("Shown on", "কোথায় দেখাবে")}</label>
                                <select class=INPUT on:change=move |ev| settings.update(|s| { if let Some(g) = s.gateway_mut(key) { g.visibility = event_target_value(&ev) } })>
                                    <option value="checkout" selected=move || settings.read().gateway(key).map(|g| g.visibility == "checkout").unwrap_or(false)>{t("Checkout", "চেকআউট")}</option>
                                    <option value="landing" selected=move || settings.read().gateway(key).map(|g| g.visibility == "landing").unwrap_or(false)>{t("Landing pages", "ল্যান্ডিং পেজ")}</option>
                                    <option value="nowhere" selected=move || settings.read().gateway(key).map(|g| g.visibility == "nowhere").unwrap_or(true)>{t("Nowhere (hidden)", "কোথাও না (লুকানো)")}</option>
                                </select>
                            </div>
                            {fields.iter().map(|(field, en, bn, multiline)| {
                                let (field, en, bn, multiline) = (*field, *en, *bn, *multiline);
                                let value = move || settings.read().gateway(key).and_then(|g| g.credentials.get(field).cloned()).unwrap_or_default();
                                let on_input = move |ev: leptos::ev::Event| settings.update(|s| {
                                    if let Some(g) = s.gateway_mut(key) {
                                        g.credentials.insert(field.to_string(), event_target_value(&ev));
                                    }
                                });
                                view! {
                                    <div class=if multiline { "sm:col-span-2" } else { "" }>
                                        <label class=LABEL>{move || if l.get() { bn } else { en }}</label>
                                        {if multiline {
                                            view! { <textarea class=INPUT rows="3" autocomplete="off" spellcheck="false"
                                                placeholder=t("Paste to set or replace; masked value keeps the saved key", "সেট/বদলাতে পেস্ট করুন; আড়াল করা মান থাকলে সেভ করা কী থাকবে")
                                                prop:value=value on:input=on_input></textarea> }.into_any()
                                        } else {
                                            view! { <input class=INPUT type="text" autocomplete="off" spellcheck="false"
                                                placeholder=t("Type to set or replace", "সেট/বদলাতে লিখুন")
                                                prop:value=value on:input=on_input/> }.into_any()
                                        }}
                                    </div>
                                }
                            }).collect_view()}
                        </div>
                        <div class="flex flex-wrap items-center gap-3 border-t border-gray-100 pt-3">
                            <button class=BTN_GHOST disabled=move || test.pending().get()
                                on:click=move |_| { error.set(String::new()); notice.set(String::new()); test.dispatch(key.to_string()); }>
                                {t("Test connection", "সংযোগ টেস্ট করুন")}
                            </button>
                            <span class="text-xs text-gray-500">
                                {move || {
                                    let s = settings.read();
                                    match s.gateway(key) {
                                        Some(g) if g.last_test_at > 0 => format!("{} · {}", date_time(g.last_test_at), g.last_test_result),
                                        _ => if l.get() { "এখনো টেস্ট হয়নি".to_string() } else { "Not tested yet".to_string() },
                                    }
                                }}
                            </span>
                        </div>
                        <p class="text-xs text-gray-500">
                            {t("Callback URL (on this site; set SITE_URL in production): ", "কলব্যাক URL (এই সাইটে; প্রোডাকশনে SITE_URL সেট করুন): ")}
                            <span class="font-mono">{match key {
                                "bkash" => "/api/payments/bkash/callback",
                                "nagad" => "/api/payments/nagad/callback",
                                _ => "/api/payments/sslcommerz/ipn (+ /success /fail /cancel)",
                            }}</span>
                        </p>
                    </div>
                }
            }).collect_view()}

            <div class=format!("{CARD} space-y-3")>
                <h2 class="font-semibold">{t("How customers pay online", "অনলাইনে কীভাবে পেমেন্ট করবেন")}</h2>
                <div class="grid gap-3 sm:grid-cols-2">
                    <div>
                        <label class=LABEL>{t("Online amount", "অনলাইন পরিমাণ")}</label>
                        <select class=INPUT on:change=move |ev| settings.update(|s| s.pay_mode = event_target_value(&ev))>
                            <option value="full" selected=move || settings.read().pay_mode == "full">{t("Whole order online", "পুরো অর্ডার অনলাইনে")}</option>
                            <option value="delivery_charge" selected=move || settings.read().pay_mode == "delivery_charge">{t("Only delivery charge online, rest cash on delivery", "শুধু ডেলিভারি চার্জ অনলাইনে, বাকি ক্যাশ অন ডেলিভারি")}</option>
                        </select>
                    </div>
                    <div>
                        <label class=LABEL>{t("Unpaid order expiry (minutes, 10–1440)", "অপরিশোধিত অর্ডারের মেয়াদ (মিনিট, ১০–১৪৪০)")}</label>
                        <input class=INPUT type="number" min="10" max="1440"
                            prop:value=move || settings.read().unpaid_expiry_minutes.to_string()
                            on:input=move |ev| settings.update(|s| s.unpaid_expiry_minutes = event_target_value(&ev).trim().parse().unwrap_or(0))/>
                    </div>
                </div>
                <button class=BTN_SM disabled=move || save.pending().get()
                    on:click=move |_| { error.set(String::new()); notice.set(String::new()); save.dispatch(settings.get()); }>
                    {t("Save payment settings", "পেমেন্ট সেটিংস সেভ করুন")}
                </button>
            </div>
        </div>
    }
}

#[component]
fn ShopForm(initial: ShopSettings) -> impl IntoView {
    let l = expect_context::<Lang>().0;
    let shop = RwSignal::new(initial);
    let error = RwSignal::new(String::new());
    let notice = RwSignal::new(String::new());
    let save = Action::new(|s: &ShopSettings| save_shop_settings(s.clone()));
    Effect::new(move |_| match save.value().get() {
        Some(Ok(s)) => {
            shop.set(s);
            error.set(String::new());
            notice.set(if l.get_untracked() { "ম্যানুয়াল পেমেন্ট ও COD সেটিংস সেভ হয়েছে।" } else { "Manual payment and COD settings saved." }.into());
        }
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    view! {
        <div class=format!("{CARD} space-y-3")>
            <h2 class="font-semibold">{t("Manual payment and cash on delivery", "ম্যানুয়াল পেমেন্ট ও ক্যাশ অন ডেলিভারি")}</h2>
            <ErrorLine msg=error/>
            <Show when=move || !notice.read().is_empty()>
                <p class="bg-green-50 px-3 py-2 text-sm text-green-800">{move || notice.get()}</p>
            </Show>
            <div class="grid gap-3 sm:grid-cols-2">
                <div>
                    <label class=LABEL>{t("Manual bKash number", "ম্যানুয়াল বিকাশ নম্বর")}</label>
                    <input class=INPUT inputmode="tel" placeholder="01XXXXXXXXX"
                        prop:value=move || shop.read().manual_bkash_number.clone()
                        on:input=move |ev| shop.update(|s| s.manual_bkash_number = event_target_value(&ev))/>
                </div>
                <div>
                    <label class=LABEL>{t("Manual Nagad number", "ম্যানুয়াল নগদ নম্বর")}</label>
                    <input class=INPUT inputmode="tel" placeholder="01XXXXXXXXX"
                        prop:value=move || shop.read().manual_nagad_number.clone()
                        on:input=move |ev| shop.update(|s| s.manual_nagad_number = event_target_value(&ev))/>
                </div>
                <div class="sm:col-span-2">
                    <label class=LABEL>{t("Manual payment instructions", "ম্যানুয়াল পেমেন্টের নির্দেশনা")}</label>
                    <textarea class=INPUT rows="2"
                        placeholder=t("e.g. Send money, then give the Transaction ID at checkout", "যেমন: সেন্ড মানি করে চেকআউটে ট্রানজ্যাকশন আইডি দিন")
                        prop:value=move || shop.read().manual_instructions.clone()
                        on:input=move |ev| shop.update(|s| s.manual_instructions = event_target_value(&ev))></textarea>
                </div>
                <label class="flex items-center gap-2 text-sm font-semibold">
                    <input type="checkbox"
                        prop:checked=move || shop.read().cod_enabled
                        on:change=move |ev| shop.update(|s| s.cod_enabled = event_target_checked(&ev))/>
                    {t("Cash on delivery enabled", "ক্যাশ অন ডেলিভারি চালু")}
                </label>
                <div>
                    <label class=LABEL>{t("COD instructions", "COD নির্দেশনা")}</label>
                    <input class=INPUT
                        placeholder=t("e.g. Pay the delivery person in cash", "যেমন: ডেলিভারি ম্যানকে নগদ টাকা দিন")
                        prop:value=move || shop.read().cod_instructions.clone()
                        on:input=move |ev| shop.update(|s| s.cod_instructions = event_target_value(&ev))/>
                </div>
            </div>
            <button class=BTN_SM disabled=move || save.pending().get()
                on:click=move |_| { error.set(String::new()); notice.set(String::new()); save.dispatch(shop.get()); }>
                {t("Save manual / COD settings", "ম্যানুয়াল / COD সেটিংস সেভ করুন")}
            </button>
        </div>
    }
}
