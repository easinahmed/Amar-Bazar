//! Storefront push opt-in: registers /sw.js, asks permission, subscribes with the
//! server's VAPID public key and stores the subscription. Shown once (dismissal
//! and success are remembered in localStorage); never blocks shopping.

use leptos::prelude::*;

#[cfg(feature = "hydrate")]
const DISMISSED_KEY: &str = "push_prompt_dismissed";
#[cfg(feature = "hydrate")]
const DONE_KEY: &str = "push_subscribed";

#[component]
pub fn PushPrompt() -> impl IntoView {
    let show = RwSignal::new(false);
    let offers = RwSignal::new(true);
    let order_updates = RwSignal::new(true);
    let phone = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let error = RwSignal::new(String::new());

    Effect::new(move |_| {
        #[cfg(feature = "hydrate")]
        {
            let supported = js_sys::Reflect::has(&window(), &"PushManager".into()).unwrap_or(false)
                && js_sys::Reflect::has(&window(), &"Notification".into()).unwrap_or(false);
            let storage = window().local_storage().ok().flatten();
            let remembered = storage
                .as_ref()
                .map(|s| {
                    s.get_item(DISMISSED_KEY).ok().flatten().is_some() || s.get_item(DONE_KEY).ok().flatten().is_some()
                })
                .unwrap_or(true);
            let permission = web_sys::Notification::permission();
            if supported && !remembered && permission == web_sys::NotificationPermission::Default {
                show.set(true);
            }
        }
    });

    let dismiss = move |_| {
        show.set(false);
        #[cfg(feature = "hydrate")]
        if let Some(s) = window().local_storage().ok().flatten() {
            let _ = s.set_item(DISMISSED_KEY, "1");
        }
    };

    let enable = move |_| {
        busy.set(true);
        error.set(String::new());
        let (offers, order_updates, phone) = (offers.get(), order_updates.get(), phone.get());
        leptos::task::spawn_local(async move {
            match subscribe(offers, order_updates, phone).await {
                Ok(()) => {
                    #[cfg(feature = "hydrate")]
                    if let Some(s) = window().local_storage().ok().flatten() {
                        let _ = s.set_item(DONE_KEY, "1");
                    }
                    show.set(false);
                }
                Err(e) => error.set(e),
            }
            busy.set(false);
        });
    };

    view! {
        <Show when=move || show.get()>
            <div class="fixed bottom-4 left-4 right-4 z-50 mx-auto max-w-md border border-gray-200 bg-white p-4 shadow-xl sm:left-auto">
                <p class="font-bold">"অফার ও অর্ডার আপডেট পান"</p>
                <p class="mt-1 text-sm text-gray-600">
                    "নোটিফিকেশন চালু করলে নতুন অফার আর আপনার অর্ডারের অবস্থা সরাসরি ফোনে পাবেন।"
                </p>
                <div class="mt-3 space-y-2 text-sm">
                    <label class="flex items-center gap-2">
                        <input type="checkbox" class="h-4 w-4 accent-brand" prop:checked=move || offers.get()
                            on:change=move |ev| offers.set(event_target_checked(&ev))/>
                        "অফার ও ছাড়ের খবর"
                    </label>
                    <label class="flex items-center gap-2">
                        <input type="checkbox" class="h-4 w-4 accent-brand" prop:checked=move || order_updates.get()
                            on:change=move |ev| order_updates.set(event_target_checked(&ev))/>
                        "আমার অর্ডারের আপডেট"
                    </label>
                    <input
                        type="tel"
                        class="w-full border border-gray-300 px-3 py-2 text-sm outline-none focus:border-brand"
                        placeholder="মোবাইল নম্বর (অর্ডার আপডেটের জন্য)"
                        bind:value=phone
                    />
                </div>
                <Show when=move || !error.read().is_empty()>
                    <p class="mt-2 text-sm text-red-600" role="alert">{move || error.get()}</p>
                </Show>
                <div class="mt-3 flex gap-2">
                    <button
                        class="flex-1 bg-brand px-4 py-2 text-sm font-semibold text-white hover:bg-brand-dark disabled:opacity-50"
                        disabled=move || busy.get()
                        on:click=enable
                    >
                        {move || if busy.get() { "চালু হচ্ছে…" } else { "নোটিফিকেশন চালু করুন" }}
                    </button>
                    <button class="border border-gray-300 px-4 py-2 text-sm font-semibold text-ink hover:border-brand" on:click=dismiss>
                        "পরে"
                    </button>
                </div>
            </div>
        </Show>
    }
}

#[cfg(not(feature = "hydrate"))]
async fn subscribe(_offers: bool, _order_updates: bool, _phone: String) -> Result<(), String> {
    Err("Notifications run in the browser".into())
}

#[cfg(feature = "hydrate")]
async fn subscribe(offers: bool, order_updates: bool, phone: String) -> Result<(), String> {
    use wasm_bindgen::JsCast;
    use wasm_bindgen_futures::JsFuture;

    let permission = JsFuture::from(web_sys::Notification::request_permission().map_err(|_| "Notification permission failed")?)
        .await
        .map_err(|_| "Notification permission failed")?;
    if permission.as_string().as_deref() != Some("granted") {
        return Err("নোটিফিকেশনের অনুমতি দেওয়া হয়নি। ব্রাউজারের সেটিংস থেকে চালু করতে পারবেন।".into());
    }
    JsFuture::from(window().navigator().service_worker().register("/sw.js"))
        .await
        .map_err(|_| "Service worker registration failed")?;
    // Wait until the worker is active, or subscribe() can race a null worker.
    let ready = JsFuture::from(window().navigator().service_worker().ready().map_err(|_| "Service worker not ready")?)
        .await
        .map_err(|_| "Service worker not ready")?;
    let registration: web_sys::ServiceWorkerRegistration = ready.unchecked_into();

    let public_key = crate::api::notifications::push_public_key().await.map_err(|e| e.to_string())?;
    let key_bytes = base64url_decode(&public_key)?;
    let options = web_sys::PushSubscriptionOptionsInit::new();
    options.set_user_visible_only(true);
    options.set_application_server_key(&js_sys::Uint8Array::from(key_bytes.as_slice()));
    let push_manager = registration.push_manager().map_err(|_| "Push is not available in this browser")?;
    let subscription = JsFuture::from(push_manager.subscribe_with_options(&options).map_err(|_| "Push subscribe failed")?)
        .await
        .map_err(|_| "Push subscribe failed")?;
    let subscription: web_sys::PushSubscription = subscription.unchecked_into();
    // PushSubscription JSON: { endpoint, keys: { p256dh, auth } }
    let json = js_sys::JSON::stringify(&subscription).map_err(|_| "Push subscription unreadable")?;
    let parsed: serde_json::Value = serde_json::from_str(&String::from(json)).map_err(|e| e.to_string())?;
    let endpoint = parsed["endpoint"].as_str().unwrap_or_default().to_string();
    let p256dh = parsed["keys"]["p256dh"].as_str().unwrap_or_default().to_string();
    let auth = parsed["keys"]["auth"].as_str().unwrap_or_default().to_string();
    if endpoint.is_empty() || p256dh.is_empty() || auth.is_empty() {
        return Err("Push subscription unreadable".into());
    }
    crate::api::notifications::push_subscribe(endpoint, p256dh, auth, phone, offers, order_updates, "bn".into())
        .await
        .map_err(|e| e.to_string())
}

/// Minimal base64url decoder for the VAPID public key (no padding from server).
#[cfg(feature = "hydrate")]
fn base64url_decode(s: &str) -> Result<Vec<u8>, String> {
    fn val(c: u8) -> Result<u32, String> {
        match c {
            b'A'..=b'Z' => Ok((c - b'A') as u32),
            b'a'..=b'z' => Ok((c - b'a' + 26) as u32),
            b'0'..=b'9' => Ok((c - b'0' + 52) as u32),
            b'-' => Ok(62),
            b'_' => Ok(63),
            _ => Err("Bad VAPID key".into()),
        }
    }
    let bytes: Vec<u8> = s.bytes().filter(|b| *b != b'=').collect();
    let mut out = Vec::with_capacity(bytes.len() * 3 / 4);
    for chunk in bytes.chunks(4) {
        let mut acc = 0u32;
        for (i, c) in chunk.iter().enumerate() {
            acc |= val(*c)? << (18 - 6 * i);
        }
        out.push((acc >> 16) as u8);
        if chunk.len() > 2 {
            out.push((acc >> 8) as u8);
        }
        if chunk.len() > 3 {
            out.push(acc as u8);
        }
    }
    Ok(out)
}
