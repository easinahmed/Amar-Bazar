//! Finance: money accounts, income/expense/transfer entries, and auto-booking.
//! Balances are always computed (opening + entries), never stored, so voiding or
//! editing an entry can never leave a stale balance behind.
//!
//! Auto-booking hooks (all best-effort: a finance failure never blocks an order
//! or a stock change, it only logs):
//! - order delivered -> sale income into the account mapped for its payment
//!   method, plus an optional COGS expense. Idempotent by order_id + kind, so
//!   re-delivering, bulk actions and the import can never double-book.
//! - manual stock increase -> purchase expense from the paying account.
//! COGS entries carry no account: the goods were paid for when stock was bought,
//! so COGS lowers profit without pretending cash left an account again.

use super::db::{col, find_vec, new_id, now_ms, regex_escape, FINANCE_ACCOUNTS, FINANCE_ENTRIES, FINANCE_SETTINGS, ORDERS};
use crate::api::finance::{EntryInput, EntryPage, EntryQuery, FinancePoint, FinanceOverview, ImportReport};
use crate::model::*;
use crate::rules::{self, clean, DAY_MS};
use bson::{doc, Bson, Document};
use leptos::prelude::ServerFnError;
use std::collections::{BTreeSet, HashMap};

fn db_err(e: impl std::fmt::Display) -> ServerFnError {
    eprintln!("database error: {e}");
    ServerFnError::new("Something went wrong. Please try again.")
}

fn err(msg: impl std::fmt::Display) -> ServerFnError {
    ServerFnError::new(msg.to_string())
}

/// Sanity cap for one amount / opening balance (whole taka).
const MAX_AMOUNT: i64 = 1_000_000_000;

// ---------- pure logic (unit-tested) ----------

/// Signed effect of one entry on one account's balance. Voided entries and
/// entries for other accounts move nothing; a transfer debits `account_id`
/// and credits `to_account_id`.
pub fn entry_effect(e: &FinanceEntry, account_id: &str) -> i64 {
    if e.voided || account_id.is_empty() {
        return 0;
    }
    match e.entry_type.as_str() {
        "income" if e.account_id == account_id => e.amount,
        "expense" if e.account_id == account_id => -e.amount,
        "transfer" => {
            let mut net = 0;
            if e.account_id == account_id {
                net -= e.amount;
            }
            if e.to_account_id == account_id {
                net += e.amount;
            }
            net
        }
        _ => 0,
    }
}

pub fn balance_of(account: &FinanceAccount, entries: &[FinanceEntry]) -> i64 {
    account.opening_balance + entries.iter().map(|e| entry_effect(e, &account.id)).sum::<i64>()
}

/// True when this order already has a live (non-voided) entry of `kind` —
/// the idempotency check behind auto-booking and the import.
pub fn already_booked(entries: &[FinanceEntry], order_id: &str, kind: &str) -> bool {
    entries.iter().any(|e| !e.voided && e.order_id == order_id && e.kind == kind)
}

/// What one delivered order should book: (sale amount, COGS amount).
pub fn order_amounts(order: &Order) -> (i64, i64) {
    let cogs: i64 = order.items.iter().map(|i| i.cost_price.max(0) * i.quantity.max(0)).sum();
    (order.total.max(0), cogs)
}

/// When an order was delivered (last Delivered history event), for back-dating
/// imported entries; falls back to its last update, then creation.
pub fn delivered_at(order: &Order) -> i64 {
    order
        .status_history
        .iter()
        .rev()
        .find(|h| h.status == "Delivered")
        .map(|h| h.at)
        .filter(|at| *at > 0)
        .unwrap_or(if order.updated_at > 0 { order.updated_at } else { order.created_at })
}

/// Period start (inclusive) for "7" | "30" | "90" | "all": Dhaka days, today
/// included. Unknown values behave as 30.
pub fn period_from(period: &str, now: i64) -> i64 {
    let days = match period {
        "7" => 7,
        "90" => 90,
        "all" => return 0,
        _ => 30,
    };
    rules::dhaka_day_floor(now) - (days - 1) * DAY_MS
}

/// Chart bucket width for a period: daily up to 30 days, weekly at 90, and for
/// "all" whatever keeps the chart at about a month of bars.
pub fn bucket_ms(period: &str, from_ms: i64, now: i64) -> i64 {
    match period {
        "90" => 7 * DAY_MS,
        "all" => {
            let span_days = ((now - from_ms).max(0) / DAY_MS + 1).max(1);
            let bucket_days = (span_days + 29) / 30;
            bucket_days.max(1) * DAY_MS
        }
        _ => DAY_MS,
    }
}

/// Totals + chart series over the non-voided entries inside the period.
/// Balances are filled in by the caller (they are all-time, not period).
pub fn summarize(period: &str, entries: &[FinanceEntry], now: i64) -> FinanceOverview {
    let from_ms = period_from(period, now);
    let live: Vec<&FinanceEntry> = entries.iter().filter(|e| !e.voided && e.date_ms >= from_ms).collect();
    let mut s = FinanceOverview { period: period.to_string(), from_ms, ..Default::default() };
    for e in &live {
        s.entries += 1;
        match e.entry_type.as_str() {
            "income" => s.income += e.amount,
            "expense" => {
                s.expense += e.amount;
                match e.kind.as_str() {
                    "cogs" => s.cogs += e.amount,
                    "purchase" => s.purchases += e.amount,
                    _ => {}
                }
            }
            "transfer" => s.transfers += e.amount,
            _ => {}
        }
    }
    s.profit = s.income - s.expense;

    // Series covers from the period start (or the first entry, for "all") to today.
    let start = if period == "all" {
        live.iter().map(|e| e.date_ms).min().map(rules::dhaka_day_floor).unwrap_or_else(|| rules::dhaka_day_floor(now))
    } else {
        from_ms
    };
    let width = bucket_ms(period, start, now);
    let today = rules::dhaka_day_floor(now);
    let mut buckets: Vec<FinancePoint> = vec![];
    let mut at = start;
    while at <= today && buckets.len() < 400 {
        buckets.push(FinancePoint { label: rules::dhaka_date(at), date_ms: at, income: 0, expense: 0 });
        at += width;
    }
    if buckets.is_empty() {
        buckets.push(FinancePoint { label: rules::dhaka_date(today), date_ms: today, income: 0, expense: 0 });
    }
    for e in &live {
        if e.entry_type == "transfer" {
            continue;
        }
        let idx = (((e.date_ms - start).max(0) / width) as usize).min(buckets.len() - 1);
        if let Some(b) = buckets.get_mut(idx) {
            if e.entry_type == "income" {
                b.income += e.amount;
            } else {
                b.expense += e.amount;
            }
        }
    }
    s.series = buckets;
    s
}

/// Validates a manual entry from the form; returns it cleaned. Account
/// existence is checked against the database by the caller.
pub fn clean_entry(input: &EntryInput) -> Result<EntryInput, String> {
    if !FINANCE_ENTRY_TYPES.contains(&input.entry_type.as_str()) {
        return Err("Entry type must be income, expense or transfer".into());
    }
    if input.amount <= 0 || input.amount > MAX_AMOUNT {
        return Err("Amount must be a positive whole-taka number".into());
    }
    if input.account_id.trim().is_empty() {
        return Err("Choose an account".into());
    }
    let to = if input.entry_type == "transfer" {
        if input.to_account_id.trim().is_empty() {
            return Err("Choose the account the money moves to".into());
        }
        if input.to_account_id == input.account_id {
            return Err("A transfer needs two different accounts".into());
        }
        input.to_account_id.clone()
    } else {
        String::new()
    };
    let category = clean(&input.category, 60);
    let category = if category.is_empty() {
        match input.entry_type.as_str() {
            "income" => "Other income".to_string(),
            "transfer" => "Transfer".to_string(),
            _ => "Other expense".to_string(),
        }
    } else {
        category
    };
    Ok(EntryInput {
        id: input.id.clone(),
        entry_type: input.entry_type.clone(),
        amount: input.amount,
        account_id: input.account_id.clone(),
        to_account_id: to,
        category,
        date_ms: input.date_ms.max(0),
        note: clean(&input.note, 500),
    })
}

/// Validates an account from the form; returns it cleaned.
pub fn clean_account(input: &FinanceAccount) -> Result<FinanceAccount, String> {
    let name = clean(&input.name, 80);
    if name.is_empty() {
        return Err("Account name is required".into());
    }
    if !FINANCE_ACCOUNT_TYPES.contains(&input.kind.as_str()) {
        return Err("Account type must be cash, bKash, Nagad, bank or other".into());
    }
    if input.opening_balance.abs() > MAX_AMOUNT {
        return Err("Opening balance is too large".into());
    }
    Ok(FinanceAccount {
        id: input.id.clone(),
        name,
        kind: input.kind.clone(),
        opening_balance: input.opening_balance,
        archived: input.archived,
        ..Default::default()
    })
}

// ---------- accounts ----------

async fn all_accounts() -> Result<Vec<FinanceAccount>, ServerFnError> {
    find_vec(&col::<FinanceAccount>(FINANCE_ACCOUNTS), doc! {}, Some(doc! { "archived": 1, "created_at": 1 }), None)
        .await
        .map_err(db_err)
}

async fn all_entries() -> Result<Vec<FinanceEntry>, ServerFnError> {
    find_vec(&col::<FinanceEntry>(FINANCE_ENTRIES), doc! {}, None, None).await.map_err(db_err)
}

/// Accounts with current balances filled in.
pub async fn list_accounts() -> Result<Vec<FinanceAccount>, ServerFnError> {
    let mut accounts = all_accounts().await?;
    let entries = all_entries().await?;
    for a in &mut accounts {
        a.balance = balance_of(a, &entries);
    }
    Ok(accounts)
}

pub async fn save_account(input: FinanceAccount) -> Result<FinanceAccount, ServerFnError> {
    let mut account = clean_account(&input).map_err(err)?;
    let accounts = col::<FinanceAccount>(FINANCE_ACCOUNTS);
    let now = now_ms();
    if account.id.is_empty() {
        account.id = new_id();
        account.created_at = now;
        account.updated_at = now;
        accounts.insert_one(&account).await.map_err(db_err)?;
    } else {
        let stored = accounts
            .find_one(doc! { "_id": &account.id })
            .await
            .map_err(db_err)?
            .ok_or_else(|| err("Account not found"))?;
        account.created_at = stored.created_at;
        account.updated_at = now;
        accounts.replace_one(doc! { "_id": &account.id }, &account).await.map_err(db_err)?;
    }
    account.balance = balance_of(&account, &all_entries().await?);
    Ok(account)
}

pub async fn archive_account(id: &str, archived: bool) -> Result<FinanceAccount, ServerFnError> {
    let accounts = col::<FinanceAccount>(FINANCE_ACCOUNTS);
    let mut account = accounts
        .find_one(doc! { "_id": id })
        .await
        .map_err(db_err)?
        .ok_or_else(|| err("Account not found"))?;
    account.archived = archived;
    account.updated_at = now_ms();
    account.balance = 0; // computed on read; never stored
    accounts.replace_one(doc! { "_id": id }, &account).await.map_err(db_err)?;
    account.balance = balance_of(&account, &all_entries().await?);
    Ok(account)
}

async fn account_exists(id: &str) -> Result<bool, ServerFnError> {
    Ok(col::<FinanceAccount>(FINANCE_ACCOUNTS).find_one(doc! { "_id": id }).await.map_err(db_err)?.is_some())
}

// ---------- entries ----------

/// Mongo filter for the transaction list / CSV export.
pub fn entry_filter(q: &EntryQuery) -> Document {
    let mut and: Vec<Bson> = vec![];
    if FINANCE_ENTRY_TYPES.contains(&q.entry_type.as_str()) {
        and.push(Bson::Document(doc! { "type": &q.entry_type }));
    }
    if !q.account_id.trim().is_empty() {
        and.push(Bson::Document(doc! { "$or": [{ "account_id": &q.account_id }, { "to_account_id": &q.account_id }] }));
    }
    if !q.category.trim().is_empty() {
        and.push(Bson::Document(doc! { "category": clean(&q.category, 60) }));
    }
    let from = rules::dhaka_day_start(&q.from);
    let to = rules::dhaka_day_start(&q.to);
    if from.is_some() || to.is_some() {
        let mut range = doc! {};
        if let Some(f) = from {
            range.insert("$gte", f);
        }
        if let Some(t) = to {
            range.insert("$lt", t + DAY_MS);
        }
        and.push(Bson::Document(doc! { "date_ms": range }));
    }
    let text = q.q.trim();
    if !text.is_empty() {
        let re = bson::Regex { pattern: regex_escape(text), options: "i".into() };
        let or: Vec<Bson> = ["note", "category", "order_id"]
            .iter()
            .map(|f| Bson::Document(doc! { *f: re.clone() }))
            .collect();
        and.push(Bson::Document(doc! { "$or": or }));
    }
    if and.is_empty() { doc! {} } else { doc! { "$and": and } }
}

pub async fn list_entries(q: &EntryQuery) -> Result<EntryPage, ServerFnError> {
    use futures::TryStreamExt;
    let filter = entry_filter(q);
    let page = q.page.max(1);
    let limit = if q.limit > 0 { q.limit.min(100) } else { 30 };
    let entries = col::<FinanceEntry>(FINANCE_ENTRIES);
    let items = entries
        .find(filter.clone())
        .sort(doc! { "date_ms": -1, "created_at": -1, "_id": -1 })
        .skip((page - 1) * limit as u64)
        .limit(limit)
        .await
        .map_err(db_err)?
        .try_collect::<Vec<_>>()
        .await
        .map_err(db_err)?;
    let total = entries.count_documents(filter.clone()).await.map_err(db_err)?;
    // Totals over the filtered set (voided excluded), via aggregation so a big
    // ledger is never pulled into memory just to add it up.
    let rows = entries
        .aggregate(vec![
            doc! { "$match": filter },
            doc! { "$match": { "voided": { "$ne": true } } },
            doc! { "$group": { "_id": "$type", "sum": { "$sum": "$amount" } } },
        ])
        .await
        .map_err(db_err)?
        .try_collect::<Vec<_>>()
        .await
        .map_err(db_err)?;
    let (mut income, mut expense) = (0i64, 0i64);
    for r in rows {
        let sum = r.get_i64("sum").or_else(|_| r.get_i32("sum").map(i64::from)).unwrap_or(0);
        match r.get_str("_id").unwrap_or("") {
            "income" => income = sum,
            "expense" => expense = sum,
            _ => {}
        }
    }
    Ok(EntryPage { items, total, page, limit, income, expense })
}

pub async fn save_entry(input: EntryInput, actor: &Actor) -> Result<FinanceEntry, ServerFnError> {
    let input = clean_entry(&input).map_err(err)?;
    if !account_exists(&input.account_id).await? {
        return Err(err("Account not found"));
    }
    if !input.to_account_id.is_empty() && !account_exists(&input.to_account_id).await? {
        return Err(err("Destination account not found"));
    }
    let entries = col::<FinanceEntry>(FINANCE_ENTRIES);
    let now = now_ms();
    let date_ms = if input.date_ms > 0 { input.date_ms } else { now };
    if input.id.is_empty() {
        let entry = FinanceEntry {
            id: new_id(),
            entry_type: input.entry_type,
            amount: input.amount,
            account_id: input.account_id,
            to_account_id: input.to_account_id,
            category: input.category,
            date_ms,
            note: input.note,
            source: "manual".into(),
            kind: "other".into(),
            actor: actor.clone(),
            created_at: now,
            updated_at: now,
            ..Default::default()
        };
        entries.insert_one(&entry).await.map_err(db_err)?;
        Ok(entry)
    } else {
        let mut entry = entries
            .find_one(doc! { "_id": &input.id })
            .await
            .map_err(db_err)?
            .ok_or_else(|| err("Entry not found"))?;
        if entry.voided {
            return Err(err("A voided entry cannot be edited"));
        }
        if entry.source != "manual" {
            return Err(err("Auto-booked entries cannot be edited; void it and add a manual one if needed"));
        }
        entry.entry_type = input.entry_type;
        entry.amount = input.amount;
        entry.account_id = input.account_id;
        entry.to_account_id = input.to_account_id;
        entry.category = input.category;
        entry.date_ms = date_ms;
        entry.note = input.note;
        entry.updated_at = now;
        entries.replace_one(doc! { "_id": &entry.id }, &entry).await.map_err(db_err)?;
        Ok(entry)
    }
}

pub async fn void_entry(id: &str) -> Result<FinanceEntry, ServerFnError> {
    let entries = col::<FinanceEntry>(FINANCE_ENTRIES);
    let mut entry = entries.find_one(doc! { "_id": id }).await.map_err(db_err)?.ok_or_else(|| err("Entry not found"))?;
    if !entry.voided {
        entry.voided = true;
        entry.updated_at = now_ms();
        entries.replace_one(doc! { "_id": id }, &entry).await.map_err(db_err)?;
    }
    Ok(entry)
}

pub async fn categories() -> Result<Vec<String>, ServerFnError> {
    let mut set: BTreeSet<String> = FINANCE_CATEGORIES.iter().map(|c| c.to_string()).collect();
    for e in all_entries().await? {
        if !e.category.trim().is_empty() {
            set.insert(e.category);
        }
    }
    Ok(set.into_iter().collect())
}

// ---------- summary ----------

pub async fn summary(period: &str) -> Result<FinanceOverview, ServerFnError> {
    let period = match period {
        "7" | "30" | "90" | "all" => period,
        _ => "30",
    };
    let entries = all_entries().await?;
    let mut s = summarize(period, &entries, now_ms());
    s.accounts = list_accounts().await?;
    s.total_balance = s.accounts.iter().map(|a| a.balance).sum();
    Ok(s)
}

// ---------- settings ----------

pub async fn load_settings() -> Result<FinanceSettings, ServerFnError> {
    Ok(col::<FinanceSettings>(FINANCE_SETTINGS)
        .find_one(doc! { "_id": "finance" })
        .await
        .map_err(db_err)?
        .unwrap_or_default())
}

pub async fn save_settings(incoming: FinanceSettings, actor_id: &str) -> Result<FinanceSettings, ServerFnError> {
    let mut sales_accounts: std::collections::BTreeMap<String, String> = Default::default();
    for (method, account_id) in &incoming.sales_accounts {
        if !FINANCE_PAYMENT_METHODS.contains(&method.as_str()) {
            return Err(err(format!("Unknown payment method: {method}")));
        }
        let account_id = account_id.trim();
        if account_id.is_empty() {
            continue;
        }
        if !account_exists(account_id).await? {
            return Err(err("A mapped sales account no longer exists; pick another"));
        }
        sales_accounts.insert(method.clone(), account_id.to_string());
    }
    let stock_account = incoming.stock_purchase_account_id.trim().to_string();
    if !stock_account.is_empty() && !account_exists(&stock_account).await? {
        return Err(err("The stock purchase account no longer exists; pick another"));
    }
    let saved = FinanceSettings {
        id: "finance".into(),
        auto_book_sales: incoming.auto_book_sales,
        sales_accounts,
        book_cogs: incoming.book_cogs,
        book_stock_purchases: incoming.book_stock_purchases,
        stock_purchase_account_id: stock_account,
        updated_at: now_ms(),
        updated_by: actor_id.to_string(),
    };
    col::<FinanceSettings>(FINANCE_SETTINGS)
        .replace_one(doc! { "_id": "finance" }, &saved)
        .upsert(true)
        .await
        .map_err(db_err)?;
    Ok(saved)
}

// ---------- auto-booking ----------

/// Outcome of booking one delivered order (also the import's per-order tally).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Booked {
    pub sale: bool,
    pub cogs: bool,
    pub already: bool,
    pub no_account: bool,
}

/// Books sale income (+ COGS) for one delivered order under `settings`.
/// `book_sale` is the caller's switch (auto-book toggle, or the import's
/// explicit request); COGS follows `settings.book_cogs`. Existing live
/// entries for the order are never duplicated. Errors are returned for the
/// import to report; the order hook logs and swallows them.
pub async fn book_order(order: &Order, settings: &FinanceSettings, book_sale: bool, date_ms: i64, actor: &Actor) -> Result<Booked, String> {
    let (sale_amount, cogs_amount) = order_amounts(order);
    let entries = col::<FinanceEntry>(FINANCE_ENTRIES);
    let existing = find_vec(&entries, doc! { "order_id": &order.order_id, "voided": { "$ne": true } }, None, None)
        .await
        .map_err(|e| e.to_string())?;
    let mut out = Booked::default();
    let now = now_ms();
    let base = FinanceEntry {
        source: "order".into(),
        order_id: order.order_id.clone(),
        date_ms: if date_ms > 0 { date_ms } else { now },
        actor: actor.clone(),
        created_at: now,
        updated_at: now,
        ..Default::default()
    };
    if book_sale && sale_amount > 0 {
        if already_booked(&existing, &order.order_id, "sale") {
            out.already = true;
        } else if let Some(account_id) = settings.sales_account(&order.payment_method) {
            let entry = FinanceEntry {
                id: new_id(),
                entry_type: "income".into(),
                amount: sale_amount,
                account_id: account_id.to_string(),
                category: "Sales".into(),
                note: format!("Order {} ({})", order.order_id, order.payment_method),
                kind: "sale".into(),
                ..base.clone()
            };
            entries.insert_one(&entry).await.map_err(|e| e.to_string())?;
            out.sale = true;
        } else {
            out.no_account = true;
        }
    }
    if settings.book_cogs && cogs_amount > 0 {
        if already_booked(&existing, &order.order_id, "cogs") {
            out.already = true;
        } else {
            let entry = FinanceEntry {
                id: new_id(),
                entry_type: "expense".into(),
                amount: cogs_amount,
                // No account: non-cash. See the module doc.
                category: "COGS".into(),
                note: format!("Cost of goods, order {}", order.order_id),
                kind: "cogs".into(),
                ..base
            };
            entries.insert_one(&entry).await.map_err(|e| e.to_string())?;
            out.cogs = true;
        }
    }
    Ok(out)
}

/// Order-delivered hook. Best-effort by design: finance must never stop an
/// order from being delivered, so failures only reach the server log.
pub async fn on_order_delivered(order: &Order, actor: &Actor) {
    let settings = match load_settings().await {
        Ok(s) => s,
        Err(e) => {
            eprintln!("finance: settings load failed for order {}: {e}", order.order_id);
            return;
        }
    };
    if !settings.auto_book_sales && !settings.book_cogs {
        return;
    }
    if let Err(e) = book_order(order, &settings, settings.auto_book_sales, now_ms(), actor).await {
        eprintln!("finance: auto-book failed for order {}: {e}", order.order_id);
    }
}

/// Stock-increase hook: books the purchase expense for `delta` units at
/// `unit_cost`. Best-effort like the order hook; a missing cost or paying
/// account books nothing (the inventory page already warns about missing cost).
pub async fn on_stock_increase(product_name: &str, variant_label: &str, delta: i64, unit_cost: i64, actor: &Actor) {
    if delta <= 0 || unit_cost <= 0 {
        return;
    }
    let settings = match load_settings().await {
        Ok(s) => s,
        Err(e) => {
            eprintln!("finance: settings load failed for stock purchase {product_name}: {e}");
            return;
        }
    };
    if !settings.book_stock_purchases || settings.stock_purchase_account_id.is_empty() {
        return;
    }
    let label = if variant_label.is_empty() {
        product_name.to_string()
    } else {
        format!("{product_name} — {variant_label}")
    };
    let now = now_ms();
    let entry = FinanceEntry {
        id: new_id(),
        entry_type: "expense".into(),
        amount: delta * unit_cost,
        account_id: settings.stock_purchase_account_id.clone(),
        category: "Stock purchase".into(),
        date_ms: now,
        note: format!("Stock in: {label} x{delta} @ {}", tk(unit_cost)),
        source: "stock".into(),
        kind: "purchase".into(),
        actor: actor.clone(),
        created_at: now,
        updated_at: now,
        ..Default::default()
    };
    if let Err(e) = col::<FinanceEntry>(FINANCE_ENTRIES).insert_one(&entry).await {
        eprintln!("finance: stock purchase booking failed for {product_name}: {e}");
    }
}

/// Books every past Delivered order not yet booked. The explicit click is the
/// consent, so the auto-book toggle is ignored; the account mapping and the
/// COGS toggle still apply. Safe to run again: booked orders are skipped.
pub async fn import_delivered(actor: &Actor) -> Result<ImportReport, ServerFnError> {
    let settings = load_settings().await?;
    let orders = find_vec(&col::<Order>(ORDERS), doc! { "status": "Delivered" }, Some(doc! { "created_at": 1 }), None)
        .await
        .map_err(db_err)?;
    let mut report = ImportReport::default();
    for order in &orders {
        report.orders += 1;
        match book_order(order, &settings, true, delivered_at(order), actor).await {
            Ok(b) => {
                report.sales_booked += i64::from(b.sale);
                report.cogs_booked += i64::from(b.cogs);
                report.already_booked += i64::from(b.already && !b.sale && !b.cogs);
                report.no_account += i64::from(b.no_account);
            }
            Err(e) => {
                eprintln!("finance: import failed for order {}: {e}", order.order_id);
                report.no_account += 1;
            }
        }
    }
    Ok(report)
}

/// Account id -> name, for the CSV export.
pub async fn account_names() -> HashMap<String, String> {
    all_accounts().await.map(|v| v.into_iter().map(|a| (a.id, a.name)).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(entry_type: &str, amount: i64, account: &str) -> FinanceEntry {
        FinanceEntry {
            entry_type: entry_type.into(),
            amount,
            account_id: account.into(),
            kind: "other".into(),
            ..Default::default()
        }
    }

    #[test]
    fn balances_follow_entries_and_voids() {
        let cash = FinanceAccount { id: "cash".into(), opening_balance: 1000, ..Default::default() };
        let bkash = FinanceAccount { id: "bk".into(), opening_balance: 0, ..Default::default() };
        let mut transfer = entry("transfer", 300, "cash");
        transfer.to_account_id = "bk".into();
        let mut voided = entry("expense", 999, "cash");
        voided.voided = true;
        let entries = vec![entry("income", 500, "cash"), entry("expense", 200, "cash"), transfer, voided];
        assert_eq!(balance_of(&cash, &entries), 1000 + 500 - 200 - 300);
        assert_eq!(balance_of(&bkash, &entries), 300);
        // Non-cash COGS (no account) moves no balance.
        assert_eq!(entry_effect(&entry("expense", 400, ""), "cash"), 0);
    }

    #[test]
    fn idempotency_ignores_voided() {
        let mut sale = entry("income", 100, "cash");
        sale.order_id = "ORD-1".into();
        sale.kind = "sale".into();
        assert!(already_booked(std::slice::from_ref(&sale), "ORD-1", "sale"));
        assert!(!already_booked(std::slice::from_ref(&sale), "ORD-1", "cogs"));
        assert!(!already_booked(std::slice::from_ref(&sale), "ORD-2", "sale"));
        sale.voided = true;
        assert!(!already_booked(&[sale], "ORD-1", "sale"));
    }

    #[test]
    fn order_amounts_and_delivered_date() {
        let order = Order {
            total: 1500,
            items: vec![
                OrderItem { cost_price: 400, quantity: 2, ..Default::default() },
                OrderItem { cost_price: 0, quantity: 5, ..Default::default() },
            ],
            status_history: vec![
                StatusEvent { status: "Shipped".into(), at: 10, ..Default::default() },
                StatusEvent { status: "Delivered".into(), at: 20, ..Default::default() },
            ],
            ..Default::default()
        };
        assert_eq!(order_amounts(&order), (1500, 800));
        assert_eq!(delivered_at(&order), 20);
        let order = Order { updated_at: 7, created_at: 3, ..Default::default() };
        assert_eq!(delivered_at(&order), 7);
    }

    #[test]
    fn summary_totals_profit_and_series() {
        let now = rules::dhaka_day_start("2026-12-29").unwrap() + 12 * 3600 * 1000;
        let today = rules::dhaka_day_floor(now);
        let mut cogs = entry("expense", 400, "");
        cogs.kind = "cogs".into();
        cogs.date_ms = today;
        let mut purchase = entry("expense", 900, "cash");
        purchase.kind = "purchase".into();
        purchase.date_ms = today - DAY_MS;
        let mut sale = entry("income", 1000, "cash");
        sale.kind = "sale".into();
        sale.date_ms = today;
        let mut transfer = entry("transfer", 5000, "cash");
        transfer.to_account_id = "bk".into();
        transfer.date_ms = today;
        let mut old = entry("income", 777, "cash");
        old.date_ms = today - 40 * DAY_MS;
        let mut voided = entry("income", 555, "cash");
        voided.date_ms = today;
        voided.voided = true;
        let entries = vec![sale, cogs, purchase, transfer, old, voided];

        let s = summarize("7", &entries, now);
        assert_eq!((s.income, s.expense, s.profit), (1000, 1300, -300));
        assert_eq!((s.cogs, s.purchases, s.transfers, s.entries), (400, 900, 5000, 4));
        assert_eq!(s.series.len(), 7);
        assert_eq!(s.series[6].label, "2026-12-29");
        assert_eq!((s.series[6].income, s.series[6].expense), (1000, 400));
        assert_eq!((s.series[5].income, s.series[5].expense), (0, 900));

        let s = summarize("all", &entries, now);
        assert_eq!(s.income, 1777);
        assert!(!s.series.is_empty() && s.series.len() <= 31);

        let s = summarize("90", &entries, now);
        assert_eq!(s.series.len(), 13); // 90 days in weekly buckets
        assert_eq!(period_from("7", now), today - 6 * DAY_MS);
        assert_eq!(period_from("all", now), 0);
        assert_eq!(period_from("bogus", now), today - 29 * DAY_MS);
    }

    #[test]
    fn entry_and_account_validation() {
        let base = EntryInput { entry_type: "income".into(), amount: 100, account_id: "a".into(), ..Default::default() };
        let ok = clean_entry(&base).unwrap();
        assert_eq!(ok.category, "Other income");
        assert!(clean_entry(&EntryInput { amount: 0, ..base.clone() }).is_err());
        assert!(clean_entry(&EntryInput { entry_type: "bogus".into(), ..base.clone() }).is_err());
        assert!(clean_entry(&EntryInput { account_id: String::new(), ..base.clone() }).is_err());
        let transfer = EntryInput { entry_type: "transfer".into(), to_account_id: "a".into(), ..base.clone() };
        assert!(clean_entry(&transfer).is_err()); // same account both sides
        let transfer = EntryInput { to_account_id: "b".into(), ..transfer };
        assert_eq!(clean_entry(&transfer).unwrap().category, "Transfer");
        // A stray destination on income is dropped, never stored.
        let income = EntryInput { to_account_id: "b".into(), ..base };
        assert_eq!(clean_entry(&income).unwrap().to_account_id, "");

        let account = FinanceAccount { name: " Cash box ".into(), kind: "cash".into(), opening_balance: -50, ..Default::default() };
        assert_eq!(clean_account(&account).unwrap().name, "Cash box");
        assert!(clean_account(&FinanceAccount { kind: "cash".into(), ..Default::default() }).is_err());
        assert!(clean_account(&FinanceAccount { name: "X".into(), kind: "vault".into(), ..Default::default() }).is_err());
    }

    #[test]
    fn filter_shapes() {
        assert!(entry_filter(&EntryQuery::default()).is_empty());
        let q = EntryQuery { entry_type: "income".into(), account_id: "a1".into(), from: "2026-12-01".into(), q: "rent".into(), ..Default::default() };
        assert_eq!(entry_filter(&q).get_array("$and").unwrap().len(), 4);
        // Unknown type is ignored rather than matching nothing.
        let q = EntryQuery { entry_type: "bogus".into(), ..Default::default() };
        assert!(entry_filter(&q).is_empty());
    }
}
