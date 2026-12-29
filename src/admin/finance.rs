//! Finance (/admin/finance, admin only): overview, transactions, accounts and
//! auto-booking settings. Moderators never see the nav item, this page refuses
//! them too, and every server function checks `require_admin` again.

use super::*;
use crate::api::finance::*;
use crate::model::{tk, FinanceAccount, FinanceSettings, FINANCE_ACCOUNT_TYPES};

const TABS: [(&str, &str, &str); 4] = [
    ("overview", "Overview", "সারসংক্ষেপ"),
    ("transactions", "Transactions", "লেনদেন"),
    ("accounts", "Accounts", "অ্যাকাউন্ট"),
    ("settings", "Settings", "সেটিংস"),
];

const PERIODS: [(&str, &str, &str); 4] = [
    ("7", "7 days", "৭ দিন"),
    ("30", "30 days", "৩০ দিন"),
    ("90", "90 days", "৯০ দিন"),
    ("all", "All time", "সব সময়"),
];

/// (payment method key, EN, BN) rows in the settings mapping.
const METHODS: [(&str, &str, &str); 4] = [
    ("cash-on-delivery", "Cash on delivery", "ক্যাশ অন ডেলিভারি"),
    ("bkash", "bKash", "বিকাশ"),
    ("nagad", "Nagad", "নগদ"),
    ("default", "Any other method (fallback)", "অন্য যেকোনো পদ্ধতি (ফলব্যাক)"),
];

fn account_type_label(kind: &str, bn: bool) -> &'static str {
    match (kind, bn) {
        ("cash", false) => "Cash",
        ("cash", true) => "নগদ",
        ("bkash", _) => "bKash",
        ("nagad", _) => "Nagad",
        ("bank", false) => "Bank",
        ("bank", true) => "ব্যাংক",
        ("other", false) => "Other",
        ("other", true) => "অন্যান্য",
        _ => "—",
    }
}

fn entry_type_label(kind: &str, bn: bool) -> &'static str {
    match (kind, bn) {
        ("income", false) => "Income",
        ("income", true) => "আয়",
        ("expense", false) => "Expense",
        ("expense", true) => "খরচ",
        ("transfer", false) => "Transfer",
        ("transfer", true) => "ট্রান্সফার",
        _ => "—",
    }
}

fn source_label(source: &str, bn: bool) -> &'static str {
    match (source, bn) {
        ("order", false) => "Order",
        ("order", true) => "অর্ডার",
        ("stock", false) => "Stock",
        ("stock", true) => "স্টক",
        ("manual", false) => "Manual",
        ("manual", true) => "ম্যানুয়াল",
        _ => "—",
    }
}

fn name_of(accounts: &[FinanceAccount], id: &str) -> String {
    if id.is_empty() {
        "—".into()
    } else {
        accounts.iter().find(|a| a.id == id).map(|a| a.name.clone()).unwrap_or_else(|| id.to_string())
    }
}

fn csv_href(q: &EntryQuery) -> String {
    let e = crate::ui::encode;
    format!(
        "/api/finance/entries.csv?q={}&entry_type={}&account_id={}&category={}&from={}&to={}",
        e(&q.q),
        e(&q.entry_type),
        e(&q.account_id),
        e(&q.category),
        e(&q.from),
        e(&q.to)
    )
}

/// Account picker options, archived accounts marked. `empty_label` is the
/// "none" choice; pass None to force a real account.
#[component]
fn AccountOptions(accounts: Vec<FinanceAccount>, selected: String, #[prop(optional)] empty_en: Option<&'static str>, #[prop(optional)] empty_bn: Option<&'static str>) -> impl IntoView {
    let l = expect_context::<Lang>().0;
    view! {
        {empty_en.map(|en| {
            let bn = empty_bn.unwrap_or(en);
            view! { <option value="" selected=selected.is_empty()>{move || if l.get() { bn } else { en }}</option> }
        })}
        {accounts.into_iter().map(|a| {
            let label = if a.archived {
                format!("{} ({})", a.name, if l.get_untracked() { "আর্কাইভ" } else { "archived" })
            } else {
                a.name.clone()
            };
            view! { <option value=a.id.clone() selected=a.id == selected>{label}</option> }
        }).collect_view()}
    }
}

#[component]
pub fn FinancePage() -> impl IntoView {
    let me = expect_context::<MeResource>();
    let tab = RwSignal::new("overview".to_string());
    // Bumped after every change so all tabs refetch fresh numbers.
    let version = RwSignal::new(0i64);
    let l = expect_context::<Lang>().0;
    view! {
        <div class="space-y-4">
            <h1 class="text-2xl font-bold">{t("Finance", "ফাইন্যান্স")}</h1>
            <Transition fallback=Loading>
                {move || me.get().map(|r| match r {
                    Ok(Some(u)) if u.role == "admin" => view! {
                        <div class="space-y-4">
                            <div class="flex flex-wrap gap-2" role="tablist">
                                {TABS.iter().map(|(k, en, bn)| {
                                    let (k, en, bn) = (*k, *en, *bn);
                                    view! {
                                        <button role="tab"
                                            class=move || if tab.get() == k {
                                                "bg-forest px-3 py-1.5 text-xs font-semibold text-white"
                                            } else {
                                                "border border-gray-300 bg-white px-3 py-1.5 text-xs font-semibold text-ink hover:border-brand hover:text-brand"
                                            }
                                            on:click=move |_| tab.set(k.to_string())>
                                            {move || if l.get() { bn } else { en }}
                                        </button>
                                    }
                                }).collect_view()}
                            </div>
                            {move || match tab.get().as_str() {
                                "transactions" => view! { <Transactions version/> }.into_any(),
                                "accounts" => view! { <Accounts version/> }.into_any(),
                                "settings" => view! { <FinanceSettingsTab version/> }.into_any(),
                                _ => view! { <Overview version/> }.into_any(),
                            }}
                        </div>
                    }.into_any(),
                    _ => view! {
                        <p class="bg-red-50 px-3 py-2 text-sm text-red-700">
                            {t("Finance is for admins only.", "ফাইন্যান্স শুধু অ্যাডমিনদের জন্য।")}
                        </p>
                    }.into_any(),
                })}
            </Transition>
        </div>
    }
}

#[component]
fn Overview(version: RwSignal<i64>) -> impl IntoView {
    let period = RwSignal::new("30".to_string());
    let data = Resource::new(move || (period.get(), version.get()), |(p, _)| finance_summary(p));
    let l = expect_context::<Lang>().0;
    view! {
        <div class="space-y-4">
            <div class="flex flex-wrap items-center gap-3">
                <div class="inline-flex bg-white p-1 ring-1 ring-gray-200">
                    {PERIODS.iter().map(|(k, en, bn)| {
                        let (k, en, bn) = (*k, *en, *bn);
                        view! {
                            <button
                                class=move || if period.get() == k { "bg-forest px-3 py-1 text-xs font-semibold text-white" } else { "px-3 py-1 text-xs font-semibold text-gray-600" }
                                on:click=move |_| period.set(k.to_string())>
                                {move || if l.get() { bn } else { en }}
                            </button>
                        }
                    }).collect_view()}
                </div>
                <p class="text-xs text-gray-500">
                    {t("Balances are always current; income and expense cover the chosen period.",
                       "ব্যালেন্স সবসময় বর্তমান; আয় ও খরচ নির্বাচিত সময়ের।")}
                </p>
            </div>
            <Transition fallback=Loading>
                {move || data.get().map(|r| match r {
                    Err(e) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
                    Ok(s) => view! { <OverviewBody s/> }.into_any(),
                })}
            </Transition>
        </div>
    }
}

#[component]
fn OverviewBody(s: FinanceOverview) -> impl IntoView {
    let l = expect_context::<Lang>().0;
    let (income, expense, profit, cogs, purchases) = (tk(s.income), tk(s.expense), tk(s.profit), tk(s.cogs), tk(s.purchases));
    let total_balance = tk(s.total_balance);
    let entries_line = if l.get_untracked() {
        format!("{}টি লেনদেন · ট্রান্সফার {}", s.entries, tk(s.transfers))
    } else {
        format!("{} entries · transfers {}", s.entries, tk(s.transfers))
    };
    let max = s.series.iter().map(|p| p.income.max(p.expense)).max().unwrap_or(0).max(1);
    let n = s.series.len().max(1);
    let bw = 100.0 / n as f64;
    let bars = s
        .series
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let ih = p.income as f64 / max as f64 * 95.0;
            let eh = p.expense as f64 / max as f64 * 95.0;
            view! {
                <rect x=format!("{:.2}", i as f64 * bw + bw * 0.08) y=format!("{:.2}", 100.0 - ih)
                    width=format!("{:.2}", bw * 0.38) height=format!("{:.2}", ih) class="fill-green-600">
                    <title>{format!("{} income {}", p.label, tk(p.income))}</title>
                </rect>
                <rect x=format!("{:.2}", i as f64 * bw + bw * 0.54) y=format!("{:.2}", 100.0 - eh)
                    width=format!("{:.2}", bw * 0.38) height=format!("{:.2}", eh) class="fill-red-500">
                    <title>{format!("{} expense {}", p.label, tk(p.expense))}</title>
                </rect>
            }
        })
        .collect_view();
    let first = s.series.first().map(|p| p.label.clone()).unwrap_or_default();
    let last = s.series.last().map(|p| p.label.clone()).unwrap_or_default();
    let bucket_note = match s.period.as_str() {
        "90" => t("Each bar pair is one week.", "প্রতিটি বার জোড়া এক সপ্তাহের।"),
        "all" => t("Bars are grouped for long history.", "লম্বা ইতিহাসের জন্য বার গ্রুপ করা হয়েছে।"),
        _ => t("Each bar pair is one day.", "প্রতিটি বার জোড়া এক দিনের।"),
    };
    view! {
        <div class="space-y-4">
            <div class="grid grid-cols-2 gap-3 lg:grid-cols-5">
                <Tile label=Signal::derive(t("Income", "আয়")) value=Signal::derive(move || income.clone())/>
                <Tile label=Signal::derive(t("Expense", "খরচ")) value=Signal::derive(move || expense.clone())/>
                <Tile label=Signal::derive(t("Profit", "লাভ")) value=Signal::derive(move || profit.clone())
                    sub=Signal::derive(move || entries_line.clone())/>
                <Tile label=Signal::derive(t("COGS", "পণ্যের খরচ (COGS)")) value=Signal::derive(move || cogs.clone())/>
                <Tile label=Signal::derive(t("Stock purchases", "স্টক কেনা")) value=Signal::derive(move || purchases.clone())/>
            </div>

            <div class=CARD>
                <div class="mb-3 flex flex-wrap items-center gap-3">
                    <h3 class="font-semibold">{t("Income vs expense", "আয় বনাম খরচ")}</h3>
                    <span class="text-xs text-gray-500">
                        <span class="mr-1 inline-block h-2 w-2 bg-green-600"></span>{t("Income", "আয়")}
                        <span class="ml-3 mr-1 inline-block h-2 w-2 bg-red-500"></span>{t("Expense", "খরচ")}
                    </span>
                    <span class="ml-auto text-xs text-gray-400">{bucket_note}</span>
                </div>
                <svg viewBox="0 0 100 100" preserveAspectRatio="none" class="h-48 w-full" role="img" aria-label="Income versus expense">{bars}</svg>
                <div class="mt-1 flex justify-between text-xs text-gray-500"><span>{first}</span><span>{last}</span></div>
            </div>

            <div class="space-y-3">
                <h3 class="font-semibold">
                    {t("Account balances", "অ্যাকাউন্ট ব্যালেন্স")}" · "{t("Total", "মোট")}" "{total_balance}
                </h3>
                {if s.accounts.is_empty() {
                    view! {
                        <p class="bg-amber-50 px-3 py-2 text-sm text-amber-900">
                            {t("No finance accounts yet. Add one in the Accounts tab, then map payment methods in Settings.",
                               "এখনো কোনো ফাইন্যান্স অ্যাকাউন্ট নেই। অ্যাকাউন্ট ট্যাবে একটি যোগ করুন, তারপর সেটিংসে পেমেন্ট পদ্ধতি ম্যাপ করুন।")}
                        </p>
                    }.into_any()
                } else {
                    view! {
                        <div class="grid grid-cols-2 gap-3 lg:grid-cols-4">
                            {s.accounts.into_iter().map(|a| {
                                let bn = l.get_untracked();
                                view! {
                                    <div class=format!("{CARD} {}", if a.archived { "opacity-60" } else { "" })>
                                        <p class="truncate text-sm font-semibold">{a.name.clone()}</p>
                                        <p class="text-xs text-gray-500">
                                            {account_type_label(&a.kind, bn)}
                                            {a.archived.then(|| view! { <span class="ml-1 bg-gray-100 px-1">{t("archived", "আর্কাইভ")}</span> })}
                                        </p>
                                        <p class=format!("mt-1 text-2xl font-bold {}", if a.balance < 0 { "text-red-600" } else { "" })>{tk(a.balance)}</p>
                                    </div>
                                }
                            }).collect_view()}
                        </div>
                    }.into_any()
                }}
            </div>
        </div>
    }
}

#[component]
fn Transactions(version: RwSignal<i64>) -> impl IntoView {
    let query = RwSignal::new(EntryQuery { page: 1, limit: 30, ..Default::default() });
    let search = RwSignal::new(String::new());
    let page = Resource::new(move || (query.get(), version.get()), |(q, _)| finance_entries(q));
    let accounts = Resource::new(move || version.get(), |_| finance_accounts());
    let categories = Resource::new(move || version.get(), |_| finance_categories());
    let form = RwSignal::new(None::<EntryInput>);
    let error = RwSignal::new(String::new());
    let l = expect_context::<Lang>().0;
    let set_q = move |f: &dyn Fn(&mut EntryQuery)| query.update(|q| {
        f(q);
        q.page = 1;
    });
    let void = Action::new(|id: &String| finance_void_entry(id.clone()));
    Effect::new(move |_| match void.value().get() {
        Some(Ok(_)) => {
            error.set(String::new());
            version.update(|v| *v += 1);
        }
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    view! {
        <div class="space-y-4">
            <div class="flex flex-wrap items-center gap-3">
                <button class=BTN_SM on:click=move |_| form.set(Some(EntryInput { entry_type: "expense".into(), ..Default::default() }))>
                    {t("+ Add transaction", "+ লেনদেন যোগ করুন")}
                </button>
                <a class=BTN_GHOST href=move || csv_href(&query.get())>{t("Export CSV", "CSV ডাউনলোড")}</a>
            </div>
            <ErrorLine msg=error/>
            <div class="grid gap-2 md:grid-cols-[1fr_auto_auto_auto_auto_auto]">
                <input class=INPUT
                    placeholder=t("Search note, category, order ID — Enter", "নোট, ক্যাটাগরি, অর্ডার আইডি খুঁজুন — Enter")
                    bind:value=search
                    on:keydown=move |ev| if ev.key() == "Enter" { set_q(&|q| q.q = search.get_untracked()) }
                    on:blur=move |_| if search.get_untracked() != query.read_untracked().q { set_q(&|q| q.q = search.get_untracked()) }/>
                <select class=format!("{INPUT} w-40") aria-label="Type"
                    prop:value=move || query.read().entry_type.clone()
                    on:change=move |ev| { let v = event_target_value(&ev); set_q(&|q| q.entry_type = v.clone()) }>
                    <option value="">{t("All types", "সব ধরন")}</option>
                    <option value="income">{t("Income", "আয়")}</option>
                    <option value="expense">{t("Expense", "খরচ")}</option>
                    <option value="transfer">{t("Transfer", "ট্রান্সফার")}</option>
                </select>
                <Transition fallback=|| ()>
                    <select class=format!("{INPUT} w-44") aria-label="Account"
                        prop:value=move || query.read().account_id.clone()
                        on:change=move |ev| { let v = event_target_value(&ev); set_q(&|q| q.account_id = v.clone()) }>
                        <AccountOptions
                            accounts=accounts.get().and_then(Result::ok).unwrap_or_default()
                            selected=query.read_untracked().account_id.clone()
                            empty_en="All accounts" empty_bn="সব অ্যাকাউন্ট"/>
                    </select>
                </Transition>
                <Transition fallback=|| ()>
                    <select class=format!("{INPUT} w-44") aria-label="Category"
                        prop:value=move || query.read().category.clone()
                        on:change=move |ev| { let v = event_target_value(&ev); set_q(&|q| q.category = v.clone()) }>
                        <option value="">{t("All categories", "সব ক্যাটাগরি")}</option>
                        {categories.get().and_then(Result::ok).unwrap_or_default().into_iter().map(|c| {
                            let selected = query.read_untracked().category == c;
                            view! { <option value=c.clone() selected=selected>{c.clone()}</option> }
                        }).collect_view()}
                    </select>
                </Transition>
                <input type="date" class=INPUT aria-label="From" on:change=move |ev| { let v = event_target_value(&ev); set_q(&|q| q.from = v.clone()) }/>
                <input type="date" class=INPUT aria-label="To" on:change=move |ev| { let v = event_target_value(&ev); set_q(&|q| q.to = v.clone()) }/>
            </div>

            {move || form.get().map(|initial| view! {
                <EntryForm initial version
                    on_close=Callback::new(move |_| form.set(None))
                    on_saved=Callback::new(move |_| { form.set(None); version.update(|v| *v += 1); })/>
            })}

            <Transition fallback=Loading>
                {move || page.get().map(|r| match r {
                    Err(e) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
                    Ok(p) => {
                        let pages = (p.total as i64 + p.limit - 1) / p.limit.max(1);
                        let cur = p.page;
                        let bn = l.get_untracked();
                        let totals = if bn {
                            format!("মোট {}টি · আয় {} · খরচ {}", p.total, tk(p.income), tk(p.expense))
                        } else {
                            format!("{} entries · income {} · expense {}", p.total, tk(p.income), tk(p.expense))
                        };
                        let account_list = accounts.get_untracked().and_then(Result::ok).unwrap_or_default();
                        view! {
                            <div class="space-y-2">
                                <p class="text-sm text-gray-600">{totals}</p>
                                <div class=format!("{CARD} overflow-x-auto p-0")>
                                    <table class="min-w-full text-sm">
                                        <thead class="bg-gray-50"><tr>
                                            <th class=TH>{t("Date", "তারিখ")}</th>
                                            <th class=TH>{t("Type", "ধরন")}</th>
                                            <th class=TH>{t("Category", "ক্যাটাগরি")}</th>
                                            <th class=TH>{t("Account", "অ্যাকাউন্ট")}</th>
                                            <th class=TH>{t("Amount", "পরিমাণ")}</th>
                                            <th class=TH>{t("Note", "নোট")}</th>
                                            <th class=TH></th>
                                        </tr></thead>
                                        <tbody class="divide-y divide-gray-100">
                                            {p.items.is_empty().then(|| view! {
                                                <tr><td colspan="7" class="py-10 text-center text-gray-500">
                                                    {t("No transactions match", "কোনো লেনদেন মিলছে না")}
                                                </td></tr>
                                            })}
                                            {p.items.into_iter().map(|e| {
                                                let edit = EntryInput {
                                                    id: e.id.clone(),
                                                    entry_type: e.entry_type.clone(),
                                                    amount: e.amount,
                                                    account_id: e.account_id.clone(),
                                                    to_account_id: e.to_account_id.clone(),
                                                    category: e.category.clone(),
                                                    date_ms: e.date_ms,
                                                    note: e.note.clone(),
                                                };
                                                let void_id = e.id.clone();
                                                let badge = match e.entry_type.as_str() {
                                                    "income" => "bg-green-100 text-green-800",
                                                    "expense" => "bg-red-100 text-red-700",
                                                    _ => "bg-blue-100 text-blue-800",
                                                };
                                                let sign = match e.entry_type.as_str() {
                                                    "income" => "+",
                                                    "expense" => "-",
                                                    _ => "",
                                                };
                                                let account_cell = if e.entry_type == "transfer" {
                                                    format!("{} → {}", name_of(&account_list, &e.account_id), name_of(&account_list, &e.to_account_id))
                                                } else {
                                                    name_of(&account_list, &e.account_id)
                                                };
                                                view! {
                                                    <tr class=if e.voided { "opacity-50" } else { "hover:bg-gray-50" }>
                                                        <td class=format!("{TD} whitespace-nowrap text-xs text-gray-500")>{crate::rules::dhaka_date(e.date_ms)}</td>
                                                        <td class=TD>
                                                            <span class=format!("inline-block px-2 py-0.5 text-xs font-semibold {badge}")>
                                                                {entry_type_label(&e.entry_type, bn)}
                                                            </span>
                                                            {e.voided.then(|| view! { <span class="ml-1 bg-gray-200 px-1 text-xs">{t("voided", "বাতিল")}</span> })}
                                                        </td>
                                                        <td class=TD>{e.category.clone()}</td>
                                                        <td class=TD>{account_cell}</td>
                                                        <td class=format!("{TD} whitespace-nowrap font-semibold")>{sign}{tk(e.amount)}</td>
                                                        <td class=format!("{TD} text-gray-600")>
                                                            {e.note.clone()}
                                                            <span class="block text-xs text-gray-400">
                                                                {source_label(&e.source, bn)}
                                                                {(!e.order_id.is_empty()).then(|| view! {
                                                                    " · "<a class="text-brand hover:underline" href=format!("/admin/orders/{}", e.order_id)>{e.order_id.clone()}</a>
                                                                })}
                                                                {(!e.actor.name.is_empty()).then(|| format!(" · {}", e.actor.name))}
                                                            </span>
                                                        </td>
                                                        <td class=format!("{TD} whitespace-nowrap")>
                                                            {(!e.voided && e.source == "manual").then(|| view! {
                                                                <button class="px-2 py-1 text-xs font-semibold text-brand hover:bg-brand/5"
                                                                    on:click=move |_| form.set(Some(edit.clone()))>
                                                                    {t("Edit", "সম্পাদনা")}
                                                                </button>
                                                            })}
                                                            {(!e.voided).then(|| view! {
                                                                <ConfirmButton label=Signal::derive(t("Void", "বাতিল করুন"))
                                                                    on_confirm=Callback::new(move |_| { void.dispatch(void_id.clone()); })/>
                                                            })}
                                                        </td>
                                                    </tr>
                                                }
                                            }).collect_view()}
                                        </tbody>
                                    </table>
                                </div>
                                <div class="flex items-center gap-2 text-sm">
                                    <button class=BTN_GHOST disabled=cur <= 1 on:click=move |_| query.update(|q| q.page = cur - 1)>"‹"</button>
                                    <span>{cur}" / "{pages.max(1)}</span>
                                    <button class=BTN_GHOST disabled={cur as i64 >= pages} on:click=move |_| query.update(|q| q.page = cur + 1)>"›"</button>
                                </div>
                            </div>
                        }.into_any()
                    }
                })}
            </Transition>
        </div>
    }
}

/// Add/edit one manual transaction. Auto-booked entries are void-only, so this
/// form never opens for them.
#[component]
fn EntryForm(initial: EntryInput, version: RwSignal<i64>, on_close: Callback<()>, on_saved: Callback<()>) -> impl IntoView {
    let is_edit = !initial.id.is_empty();
    let input = RwSignal::new(initial);
    let amount = RwSignal::new(if input.read_untracked().amount > 0 { input.read_untracked().amount.to_string() } else { String::new() });
    let date = RwSignal::new(if input.read_untracked().date_ms > 0 {
        crate::rules::dhaka_date(input.read_untracked().date_ms)
    } else {
        String::new()
    });
    let error = RwSignal::new(String::new());
    let accounts = Resource::new(move || version.get(), |_| finance_accounts());
    let categories = Resource::new(move || version.get(), |_| finance_categories());
    let save = Action::new(|i: &EntryInput| finance_save_entry(i.clone()));
    Effect::new(move |_| match save.value().get() {
        Some(Ok(_)) => on_saved.run(()),
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let submit = move |_| {
        error.set(String::new());
        let mut i = input.get_untracked();
        i.amount = amount.get_untracked().trim().parse().unwrap_or(0);
        i.date_ms = crate::rules::dhaka_day_start(&date.get_untracked()).map(|d| d + 12 * 3600 * 1000).unwrap_or(0);
        if i.entry_type != "transfer" {
            i.to_account_id = String::new();
        }
        save.dispatch(i);
    };
    view! {
        <div class=format!("{CARD} space-y-3 border-2 border-brand")>
            <div class="flex flex-wrap items-center gap-3">
                <h2 class="font-semibold">
                    {if is_edit { t("Edit transaction", "লেনদেন সম্পাদনা") } else { t("Add transaction", "লেনদেন যোগ করুন") }}
                </h2>
                <button class=format!("{BTN_GHOST} ml-auto") on:click=move |_| on_close.run(())>{t("Close", "বন্ধ করুন")}</button>
            </div>
            <ErrorLine msg=error/>
            <div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
                <div>
                    <label class=LABEL>{t("Type", "ধরন")}</label>
                    <select class=INPUT prop:value=move || input.read().entry_type.clone()
                        on:change=move |ev| input.update(|i| i.entry_type = event_target_value(&ev))>
                        <option value="income">{t("Income", "আয়")}</option>
                        <option value="expense">{t("Expense", "খরচ")}</option>
                        <option value="transfer">{t("Transfer", "ট্রান্সফার")}</option>
                    </select>
                </div>
                <div>
                    <label class=LABEL>{t("Amount (taka)", "পরিমাণ (টাকা)")}</label>
                    <input class=INPUT inputmode="numeric" placeholder="0" bind:value=amount/>
                </div>
                <div>
                    <label class=LABEL>{t("Date (empty = today)", "তারিখ (খালি = আজ)")}</label>
                    <input type="date" class=INPUT bind:value=date/>
                </div>
                <div>
                    <label class=LABEL>{move || if input.read().entry_type == "transfer" {
                        t("From account", "যে অ্যাকাউন্ট থেকে")()
                    } else {
                        t("Account", "অ্যাকাউন্ট")()
                    }}</label>
                    <Transition fallback=Loading>
                        <select class=INPUT prop:value=move || input.read().account_id.clone()
                            on:change=move |ev| input.update(|i| i.account_id = event_target_value(&ev))>
                            <AccountOptions
                                accounts=accounts.get().and_then(Result::ok).unwrap_or_default()
                                selected=input.read_untracked().account_id.clone()
                                empty_en="Choose account" empty_bn="অ্যাকাউন্ট বেছে নিন"/>
                        </select>
                    </Transition>
                </div>
                <Show when=move || input.read().entry_type == "transfer">
                    <div>
                        <label class=LABEL>{t("To account", "যে অ্যাকাউন্টে")}</label>
                        <Transition fallback=Loading>
                            <select class=INPUT prop:value=move || input.read().to_account_id.clone()
                                on:change=move |ev| input.update(|i| i.to_account_id = event_target_value(&ev))>
                                <AccountOptions
                                    accounts=accounts.get().and_then(Result::ok).unwrap_or_default()
                                    selected=input.read_untracked().to_account_id.clone()
                                    empty_en="Choose account" empty_bn="অ্যাকাউন্ট বেছে নিন"/>
                            </select>
                        </Transition>
                    </div>
                </Show>
                <div>
                    <label class=LABEL>{t("Category", "ক্যাটাগরি")}</label>
                    <input class=INPUT list="finance-categories"
                        placeholder=t("Pick or type your own", "বেছে নিন বা নিজে লিখুন")
                        prop:value=move || input.read().category.clone()
                        on:input=move |ev| input.update(|i| i.category = event_target_value(&ev))/>
                    <Transition fallback=|| ()>
                        <datalist id="finance-categories">
                            {categories.get().and_then(Result::ok).unwrap_or_default().into_iter().map(|c| {
                                view! { <option value=c></option> }
                            }).collect_view()}
                        </datalist>
                    </Transition>
                </div>
                <div class="sm:col-span-2 lg:col-span-3">
                    <label class=LABEL>{t("Note", "নোট")}</label>
                    <input class=INPUT prop:value=move || input.read().note.clone()
                        on:input=move |ev| input.update(|i| i.note = event_target_value(&ev))/>
                </div>
            </div>
            <button class=BTN_SM disabled=move || save.pending().get() on:click=submit>
                {t("Save transaction", "লেনদেন সেভ করুন")}
            </button>
        </div>
    }
}

#[component]
fn Accounts(version: RwSignal<i64>) -> impl IntoView {
    let accounts = Resource::new(move || version.get(), |_| finance_accounts());
    let form = RwSignal::new(None::<FinanceAccount>);
    let error = RwSignal::new(String::new());
    let l = expect_context::<Lang>().0;
    let archive = Action::new(|(id, archived): &(String, bool)| finance_archive_account(id.clone(), *archived));
    Effect::new(move |_| match archive.value().get() {
        Some(Ok(_)) => {
            error.set(String::new());
            version.update(|v| *v += 1);
        }
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    view! {
        <div class="space-y-4">
            <div class="flex flex-wrap items-center gap-3">
                <button class=BTN_SM on:click=move |_| form.set(Some(FinanceAccount { kind: "cash".into(), ..Default::default() }))>
                    {t("+ Add account", "+ অ্যাকাউন্ট যোগ করুন")}
                </button>
                <p class="text-xs text-gray-500">
                    {t("Balance = opening balance + income - expense, with transfers moving money between accounts.",
                       "ব্যালেন্স = প্রারম্ভিক ব্যালেন্স + আয় - খরচ; ট্রান্সফারে টাকা অ্যাকাউন্টের মধ্যে যায়।")}
                </p>
            </div>
            <ErrorLine msg=error/>
            {move || form.get().map(|initial| view! {
                <AccountForm initial
                    on_close=Callback::new(move |_| form.set(None))
                    on_saved=Callback::new(move |_| { form.set(None); version.update(|v| *v += 1); })/>
            })}
            <Transition fallback=Loading>
                {move || accounts.get().map(|r| match r {
                    Err(e) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
                    Ok(list) => {
                        let bn = l.get_untracked();
                        view! {
                            <div class=format!("{CARD} overflow-x-auto p-0")>
                                <table class="min-w-full text-sm">
                                    <thead class="bg-gray-50"><tr>
                                        <th class=TH>{t("Account", "অ্যাকাউন্ট")}</th>
                                        <th class=TH>{t("Type", "ধরন")}</th>
                                        <th class=TH>{t("Opening", "প্রারম্ভিক")}</th>
                                        <th class=TH>{t("Balance", "ব্যালেন্স")}</th>
                                        <th class=TH></th>
                                    </tr></thead>
                                    <tbody class="divide-y divide-gray-100">
                                        {list.is_empty().then(|| view! {
                                            <tr><td colspan="5" class="py-10 text-center text-gray-500">
                                                {t("No accounts yet — add your cash box, bKash or bank account",
                                                   "এখনো অ্যাকাউন্ট নেই — ক্যাশ বক্স, বিকাশ বা ব্যাংক অ্যাকাউন্ট যোগ করুন")}
                                            </td></tr>
                                        })}
                                        {list.into_iter().map(|a| {
                                            let edit = a.clone();
                                            let (id, archived) = (a.id.clone(), a.archived);
                                            view! {
                                                <tr class=if a.archived { "opacity-60" } else { "hover:bg-gray-50" }>
                                                    <td class=format!("{TD} font-medium")>
                                                        {a.name.clone()}
                                                        {a.archived.then(|| view! { <span class="ml-1 bg-gray-100 px-1 text-xs">{t("archived", "আর্কাইভ")}</span> })}
                                                    </td>
                                                    <td class=TD>{account_type_label(&a.kind, bn)}</td>
                                                    <td class=TD>{tk(a.opening_balance)}</td>
                                                    <td class=format!("{TD} font-bold {}", if a.balance < 0 { "text-red-600" } else { "" })>{tk(a.balance)}</td>
                                                    <td class=format!("{TD} whitespace-nowrap")>
                                                        <button class="px-2 py-1 text-xs font-semibold text-brand hover:bg-brand/5"
                                                            on:click=move |_| form.set(Some(edit.clone()))>
                                                            {t("Edit", "সম্পাদনা")}
                                                        </button>
                                                        <button class="px-2 py-1 text-xs font-semibold text-gray-600 hover:bg-gray-50"
                                                            disabled=move || archive.pending().get()
                                                            on:click=move |_| { archive.dispatch((id.clone(), !archived)); }>
                                                            {if archived { t("Restore", "ফিরিয়ে আনুন") } else { t("Archive", "আর্কাইভ") }}
                                                        </button>
                                                    </td>
                                                </tr>
                                            }
                                        }).collect_view()}
                                    </tbody>
                                </table>
                            </div>
                        }.into_any()
                    }
                })}
            </Transition>
        </div>
    }
}

#[component]
fn AccountForm(initial: FinanceAccount, on_close: Callback<()>, on_saved: Callback<()>) -> impl IntoView {
    let is_edit = !initial.id.is_empty();
    let account = RwSignal::new(initial);
    let opening = RwSignal::new(account.read_untracked().opening_balance.to_string());
    let error = RwSignal::new(String::new());
    let l = expect_context::<Lang>().0;
    let save = Action::new(|a: &FinanceAccount| finance_save_account(a.clone()));
    Effect::new(move |_| match save.value().get() {
        Some(Ok(_)) => on_saved.run(()),
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    view! {
        <div class=format!("{CARD} space-y-3 border-2 border-brand")>
            <div class="flex flex-wrap items-center gap-3">
                <h2 class="font-semibold">
                    {if is_edit { t("Edit account", "অ্যাকাউন্ট সম্পাদনা") } else { t("Add account", "অ্যাকাউন্ট যোগ করুন") }}
                </h2>
                <button class=format!("{BTN_GHOST} ml-auto") on:click=move |_| on_close.run(())>{t("Close", "বন্ধ করুন")}</button>
            </div>
            <ErrorLine msg=error/>
            <div class="grid gap-3 sm:grid-cols-3">
                <div>
                    <label class=LABEL>{t("Name", "নাম")}</label>
                    <input class=INPUT placeholder=t("e.g. Cash box, Shop bKash", "যেমন ক্যাশ বক্স, দোকানের বিকাশ")
                        prop:value=move || account.read().name.clone()
                        on:input=move |ev| account.update(|a| a.name = event_target_value(&ev))/>
                </div>
                <div>
                    <label class=LABEL>{t("Type", "ধরন")}</label>
                    <select class=INPUT prop:value=move || account.read().kind.clone()
                        on:change=move |ev| account.update(|a| a.kind = event_target_value(&ev))>
                        {FINANCE_ACCOUNT_TYPES.iter().map(|k| {
                            let k = *k;
                            view! {
                                <option value=k selected=move || account.read().kind == k>
                                    {move || account_type_label(k, l.get())}
                                </option>
                            }
                        }).collect_view()}
                    </select>
                </div>
                <div>
                    <label class=LABEL>{t("Opening balance (taka)", "প্রারম্ভিক ব্যালেন্স (টাকা)")}</label>
                    <input class=INPUT inputmode="numeric" bind:value=opening/>
                </div>
            </div>
            <button class=BTN_SM disabled=move || save.pending().get() on:click=move |_| {
                error.set(String::new());
                let mut a = account.get_untracked();
                a.opening_balance = opening.get_untracked().trim().parse().unwrap_or(0);
                a.balance = 0;
                save.dispatch(a);
            }>
                {t("Save account", "অ্যাকাউন্ট সেভ করুন")}
            </button>
        </div>
    }
}

#[component]
fn FinanceSettingsTab(version: RwSignal<i64>) -> impl IntoView {
    // Loaded once per tab visit: refetching on version bumps would remount the
    // form and wipe its saved/import notice. Tab switches remount anyway.
    let settings = Resource::new(|| (), |_| finance_get_settings());
    let accounts = Resource::new(|| (), |_| finance_accounts());
    view! {
        <Transition fallback=Loading>
            {move || match (settings.get(), accounts.get()) {
                (Some(Ok(s)), Some(Ok(list))) => view! {
                    <FinanceSettingsForm initial=s accounts=list version/>
                }.into_any(),
                (Some(Err(e)), _) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
                (_, Some(Err(e))) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
                _ => view! { <Loading/> }.into_any(),
            }}
        </Transition>
    }
}

#[component]
fn FinanceSettingsForm(initial: FinanceSettings, accounts: Vec<FinanceAccount>, version: RwSignal<i64>) -> impl IntoView {
    let settings = RwSignal::new(initial);
    let error = RwSignal::new(String::new());
    let notice = RwSignal::new(String::new());
    let l = expect_context::<Lang>().0;
    let save = Action::new(|s: &FinanceSettings| finance_save_settings(s.clone()));
    Effect::new(move |_| match save.value().get() {
        Some(Ok(s)) => {
            settings.set(s);
            error.set(String::new());
            notice.set(if l.get_untracked() { "ফাইন্যান্স সেটিংস সেভ হয়েছে।" } else { "Finance settings saved." }.into());
            version.update(|v| *v += 1);
        }
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let import = Action::new(|_: &()| finance_import_delivered());
    Effect::new(move |_| match import.value().get() {
        Some(Ok(r)) => {
            error.set(String::new());
            notice.set(if l.get_untracked() {
                format!(
                    "ইমপোর্ট শেষ: {}টি ডেলিভারি অর্ডার দেখা হয়েছে, {}টি বিক্রি ও {}টি COGS বুক হয়েছে, {}টি আগেই বুক ছিল, {}টি অ্যাকাউন্ট ম্যাপ না থাকায় বাদ গেছে।",
                    r.orders, r.sales_booked, r.cogs_booked, r.already_booked, r.no_account
                )
            } else {
                format!(
                    "Import done: {} delivered orders checked, {} sales and {} COGS booked, {} already booked, {} skipped (no account mapped).",
                    r.orders, r.sales_booked, r.cogs_booked, r.already_booked, r.no_account
                )
            });
            version.update(|v| *v += 1);
        }
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });
    let account_list = accounts.clone();
    view! {
        <div class="space-y-4">
            <ErrorLine msg=error/>
            <Show when=move || !notice.read().is_empty()>
                <p class="bg-green-50 px-3 py-2 text-sm text-green-800">{move || notice.get()}</p>
            </Show>
            {accounts.is_empty().then(|| view! {
                <p class="bg-amber-50 px-3 py-2 text-sm text-amber-900">
                    {t("Add a finance account first (Accounts tab) so sales and purchases have somewhere to book.",
                       "আগে একটি ফাইন্যান্স অ্যাকাউন্ট যোগ করুন (অ্যাকাউন্ট ট্যাব), যাতে বিক্রি ও কেনাকাটা বুক করার জায়গা থাকে।")}
                </p>
            })}

            <div class=format!("{CARD} space-y-3")>
                <h2 class="font-semibold">{t("Auto-book sales on delivery", "ডেলিভারিতে বিক্রি অটো-বুক")}</h2>
                <label class="flex items-center gap-2 text-sm font-semibold">
                    <input type="checkbox"
                        prop:checked=move || settings.read().auto_book_sales
                        on:change=move |ev| settings.update(|s| s.auto_book_sales = event_target_checked(&ev))/>
                    {t("Book order total as income when an order is delivered",
                        "অর্ডার ডেলিভারি হলে অর্ডারের মোট টাকা আয় হিসেবে বুক করুন")}
                </label>
                <div class="grid gap-3 sm:grid-cols-2">
                    {METHODS.iter().map(|(method, en, bn)| {
                        let (method, en, bn) = (*method, *en, *bn);
                        let list = account_list.clone();
                        view! {
                            <div>
                                <label class=LABEL>{move || if l.get() { bn } else { en }}</label>
                                <select class=INPUT
                                    prop:value=move || settings.read().sales_accounts.get(method).cloned().unwrap_or_default()
                                    on:change=move |ev| settings.update(|s| {
                                        let v = event_target_value(&ev);
                                        if v.is_empty() {
                                            s.sales_accounts.remove(method);
                                        } else {
                                            s.sales_accounts.insert(method.to_string(), v);
                                        }
                                    })>
                                    <AccountOptions accounts=list
                                        selected=settings.read_untracked().sales_accounts.get(method).cloned().unwrap_or_default()
                                        empty_en="Not mapped" empty_bn="ম্যাপ করা নেই"/>
                                </select>
                            </div>
                        }
                    }).collect_view()}
                </div>
                <label class="flex items-center gap-2 text-sm font-semibold">
                    <input type="checkbox"
                        prop:checked=move || settings.read().book_cogs
                        on:change=move |ev| settings.update(|s| s.book_cogs = event_target_checked(&ev))/>
                    {t("Also book COGS (item cost x quantity) on delivery",
                        "ডেলিভারিতে COGS-ও বুক করুন (পণ্যের খরচ x পরিমাণ)")}
                </label>
                <p class="text-xs text-gray-500">
                    {t("COGS is a non-cash expense: it lowers profit, not any account balance. If you book both COGS and stock purchases, the same cost is counted twice in profit — pick one method.",
                       "COGS নগদ খরচ নয়: এটি লাভ কমায়, কোনো অ্যাকাউন্টের ব্যালেন্স নয়। COGS ও স্টক কেনা দুটোই বুক করলে একই খরচ লাভে দুবার গণনা হবে — একটি পদ্ধতি বেছে নিন।")}
                </p>
            </div>

            <div class=format!("{CARD} space-y-3")>
                <h2 class="font-semibold">{t("Auto-book stock purchases", "স্টক কেনা অটো-বুক")}</h2>
                <label class="flex items-center gap-2 text-sm font-semibold">
                    <input type="checkbox"
                        prop:checked=move || settings.read().book_stock_purchases
                        on:change=move |ev| settings.update(|s| s.book_stock_purchases = event_target_checked(&ev))/>
                    {t("Book a purchase expense when stock is increased by hand",
                        "হাতে স্টক বাড়ালে কেনার খরচ বুক করুন")}
                </label>
                <div class="max-w-sm">
                    <label class=LABEL>{t("Paid from account", "যে অ্যাকাউন্ট থেকে পরিশোধ")}</label>
                    <select class=INPUT
                        prop:value=move || settings.read().stock_purchase_account_id.clone()
                        on:change=move |ev| settings.update(|s| s.stock_purchase_account_id = event_target_value(&ev))>
                        <AccountOptions accounts=accounts.clone()
                            selected=settings.read_untracked().stock_purchase_account_id.clone()
                            empty_en="Not chosen" empty_bn="বেছে নেওয়া হয়নি"/>
                    </select>
                </div>
                <p class="text-xs text-gray-500">
                    {t("Amount = units added x cost price. Products without a cost price book nothing.",
                       "পরিমাণ = যোগ করা ইউনিট x ক্রয়মূল্য। ক্রয়মূল্য ছাড়া পণ্যে কিছু বুক হয় না।")}
                </p>
            </div>

            <div class="flex flex-wrap items-center gap-3">
                <button class=BTN_SM disabled=move || save.pending().get() on:click=move |_| {
                    error.set(String::new());
                    notice.set(String::new());
                    save.dispatch(settings.get_untracked());
                }>
                    {t("Save settings", "সেটিংস সেভ করুন")}
                </button>
            </div>

            <div class=format!("{CARD} space-y-3")>
                <h2 class="font-semibold">{t("Import past delivered orders", "পুরনো ডেলিভারি অর্ডার ইমপোর্ট")}</h2>
                <p class="text-sm text-gray-600">
                    {t("Books every Delivered order that is not booked yet, dated on its delivery day, using the account mapping above. Safe to run again — booked orders are skipped, never doubled. Save the mapping first.",
                       "যেসব ডেলিভারি অর্ডার এখনো বুক হয়নি, উপরের ম্যাপিং দিয়ে ডেলিভারির তারিখে সেগুলো বুক করে। আবার চালানো নিরাপদ — বুক করা অর্ডার বাদ যায়, দ্বিগুণ হয় না। আগে ম্যাপিং সেভ করুন।")}
                </p>
                <ConfirmButton
                    label=Signal::derive(t("Import delivered orders", "ডেলিভারি অর্ডার ইমপোর্ট করুন"))
                    cls="inline-flex items-center gap-1 border border-gray-300 bg-white px-3 py-1.5 text-xs font-semibold text-ink hover:border-brand hover:text-brand disabled:opacity-50"
                    on_confirm=Callback::new(move |_| {
                        error.set(String::new());
                        notice.set(String::new());
                        import.dispatch(());
                    })/>
                {move || import.pending().get().then(|| view! {
                    <span class="ml-2 text-sm text-gray-500">{t("Importing…", "ইমপোর্ট হচ্ছে…")}</span>
                })}
            </div>
        </div>
    }
}
