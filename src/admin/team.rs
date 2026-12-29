use super::*;
use crate::api::team::*;

/// Panel users (admin only; the server refuses moderators too).
#[component]
pub fn Team() -> impl IntoView {
    let list = Resource::new(|| (), |_| staff_list());
    let error = RwSignal::new(String::new());
    let notice = RwSignal::new(String::new());

    let name = RwSignal::new(String::new());
    let email = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let role = RwSignal::new("moderator".to_string());
    let create = Action::new(|(n, e, p, r): &(String, String, String, String)| staff_create(n.clone(), e.clone(), p.clone(), r.clone()));
    let set_role = Action::new(|(id, r): &(String, String)| staff_set_role(id.clone(), r.clone()));
    let remove = Action::new(|id: &String| staff_remove(id.clone()));
    let restore = Action::new(|id: &String| staff_restore(id.clone()));

    Effect::new(move |_| match create.value().get() {
        Some(Ok(_)) => {
            name.set(String::new());
            email.set(String::new());
            password.set(String::new());
            notice.set(if expect_context::<Lang>().0.get_untracked() { "টিম সদস্য যোগ হয়েছে। অস্থায়ী পাসওয়ার্ডটি তাকে জানিয়ে দিন।" } else { "Team member added. Share the temporary password with them." }.into());
            list.refetch();
        }
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    Effect::new(move |_| {
        for v in [set_role.value().get(), remove.value().get(), restore.value().get()] {
            match v {
                Some(Ok(())) => list.refetch(),
                Some(Err(e)) => error.set(err_text(&e)),
                None => {}
            }
        }
    });

    let l = expect_context::<Lang>().0;
    let role_label = move |r: &str| match (r, l.get()) {
        ("admin", true) => "অ্যাডমিন",
        ("admin", false) => "Admin",
        (_, true) => "মডারেটর",
        (_, false) => "Moderator",
    };
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        error.set(String::new());
        notice.set(String::new());
        create.dispatch((name.get(), email.get(), password.get(), role.get()));
    };
    view! {
        <div class="space-y-4">
            <h1 class="text-2xl font-bold">{t("Team", "টিম")}</h1>
            <p class="text-sm text-gray-600">
                {t("People who can sign in to this panel. Removing access signs them out everywhere at once.",
                   "যারা এই প্যানেলে সাইন ইন করতে পারেন। অ্যাক্সেস সরালে সব জায়গা থেকে সঙ্গে সঙ্গে সাইন আউট হয়ে যাবেন।")}
            </p>
            <ErrorLine msg=error/>
            <Show when=move || !notice.read().is_empty()>
                <p class="bg-green-50 px-3 py-2 text-sm text-green-800">{move || notice.get()}</p>
            </Show>

            <form on:submit=submit class=format!("{CARD} space-y-3")>
                <h2 class="font-semibold">{t("Add panel user", "প্যানেল ব্যবহারকারী যোগ করুন")}</h2>
                <div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
                    <div>
                        <label class=LABEL>{t("Full name", "পুরো নাম")}</label>
                        <input class=INPUT required bind:value=name/>
                    </div>
                    <div>
                        <label class=LABEL>{t("Email", "ইমেইল")}</label>
                        <input class=INPUT type="email" required bind:value=email/>
                    </div>
                    <div>
                        <label class=LABEL>{t("Temporary password", "অস্থায়ী পাসওয়ার্ড")}</label>
                        <input class=INPUT type="password" required minlength="8" autocomplete="off" bind:value=password/>
                    </div>
                    <div>
                        <label class=LABEL>{t("Role", "রোল")}</label>
                        <select class=INPUT on:change=move |ev| role.set(event_target_value(&ev))>
                            {STAFF_ROLES.map(|r| view! { <option value=r selected=move || role.get() == r>{move || role_label(r)}</option> })}
                        </select>
                    </div>
                </div>
                <button type="submit" class=BTN_SM disabled=move || create.pending().get()>
                    {t("Add to team", "টিমে যোগ করুন")}
                </button>
            </form>

            <Transition fallback=Loading>
                {move || list.get().map(|r| match r {
                    Err(e) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
                    Ok(rows) => view! {
                        <div class=format!("{CARD} overflow-x-auto p-0")>
                            <table class="min-w-full text-sm">
                                <thead class="bg-gray-50"><tr>
                                    <th class=TH>{t("Person", "ব্যক্তি")}</th>
                                    <th class=TH>{t("Role", "রোল")}</th>
                                    <th class=TH>{t("Status", "অবস্থা")}</th>
                                    <th class=TH>{t("Open tasks", "খোলা টাস্ক")}</th>
                                    <th class=TH>{t("Joined", "যোগদান")}</th>
                                    <th class=TH>{t("Actions", "অ্যাকশন")}</th>
                                </tr></thead>
                                <tbody class="divide-y divide-gray-100">
                                    {rows.into_iter().map(|u| {
                                        let (id_role, id_remove, id_restore) = (u.id.clone(), u.id.clone(), u.id.clone());
                                        let cur = u.role.clone();
                                        let other = if cur == "admin" { "moderator" } else { "admin" };
                                        view! {
                                            <tr class="hover:bg-gray-50">
                                                <td class=TD>
                                                    <span class="font-medium">{u.name.clone()}</span>
                                                    {u.is_self.then(|| view! { <span class="ml-1 bg-gray-100 px-1 text-xs text-gray-600">{t("you", "আপনি")}</span> })}
                                                    <span class="block text-xs text-gray-500">{u.email.clone()}</span>
                                                </td>
                                                <td class=TD>{move || role_label(&cur)}</td>
                                                <td class=TD>
                                                    {if u.is_active {
                                                        view! { <span class="bg-green-100 px-2 py-0.5 text-xs font-semibold text-green-800">{t("Active", "সক্রিয়")}</span> }.into_any()
                                                    } else {
                                                        view! { <span class="bg-red-100 px-2 py-0.5 text-xs font-semibold text-red-700">{t("Removed", "সরানো হয়েছে")}</span> }.into_any()
                                                    }}
                                                </td>
                                                <td class=TD>
                                                    {if u.open_tasks > 0 {
                                                        view! { <a href="/admin/tasks" class="bg-amber-100 px-2 py-0.5 text-xs font-semibold text-amber-800">{u.open_tasks}</a> }.into_any()
                                                    } else {
                                                        view! { <span class="text-xs text-gray-400">"0"</span> }.into_any()
                                                    }}
                                                </td>
                                                <td class=format!("{TD} text-xs text-gray-500")>{date_time(u.created_at)}</td>
                                                <td class=TD>
                                                    {if u.is_self {
                                                        view! { <span class="text-xs text-gray-400">"—"</span> }.into_any()
                                                    } else {
                                                        view! {
                                                            <div class="flex flex-wrap items-center gap-2">
                                                                <button class=BTN_GHOST on:click=move |_| { error.set(String::new()); set_role.dispatch((id_role.clone(), other.to_string())); }>
                                                                    {move || if other == "admin" { t("Make admin", "অ্যাডমিন করুন")() } else { t("Make moderator", "মডারেটর করুন")() }}
                                                                </button>
                                                                {if u.is_active {
                                                                    view! {
                                                                        <ConfirmButton
                                                                            label=Signal::derive(move || if l.get() { "অ্যাক্সেস সরান" } else { "Remove access" })
                                                                            on_confirm=Callback::new(move |_| { error.set(String::new()); remove.dispatch(id_remove.clone()); })/>
                                                                    }.into_any()
                                                                } else {
                                                                    view! {
                                                                        <button class=BTN_GHOST on:click=move |_| { error.set(String::new()); restore.dispatch(id_restore.clone()); }>
                                                                            {t("Restore", "ফিরিয়ে আনুন")}
                                                                        </button>
                                                                    }.into_any()
                                                                }}
                                                            </div>
                                                        }.into_any()
                                                    }}
                                                </td>
                                            </tr>
                                        }
                                    }).collect_view()}
                                </tbody>
                            </table>
                        </div>
                    }.into_any(),
                })}
            </Transition>
        </div>
    }
}
