//! Finance API (admin only): accounts, entries, summary, auto-booking settings.
//! Logic lives in `server::finance`; every function here checks `require_admin`.

use crate::model::{FinanceAccount, FinanceEntry, FinanceSettings};
use leptos::prelude::*;
use leptos::server_fn::codec::Json;
use serde::{Deserialize, Serialize};

/// Transaction list filters; also the CSV export's query string.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct EntryQuery {
    pub q: String,
    /// income | expense | transfer | "" (all)
    pub entry_type: String,
    pub account_id: String,
    pub category: String,
    /// YYYY-MM-DD in Dhaka.
    pub from: String,
    pub to: String,
    pub page: u64,
    pub limit: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct EntryPage {
    pub items: Vec<FinanceEntry>,
    pub total: u64,
    pub page: u64,
    pub limit: i64,
    /// Non-voided totals over the whole filtered set, not just this page.
    pub income: i64,
    pub expense: i64,
}

/// What the entry form sends; empty `id` creates, a set `id` edits a manual entry.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct EntryInput {
    pub id: String,
    /// income | expense | transfer
    pub entry_type: String,
    pub amount: i64,
    pub account_id: String,
    pub to_account_id: String,
    pub category: String,
    /// 0 = today (server time).
    pub date_ms: i64,
    pub note: String,
}

/// One bar of the overview chart: a day, or a week/month for long periods.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct FinancePoint {
    /// Dhaka date the bucket starts, YYYY-MM-DD.
    pub label: String,
    pub date_ms: i64,
    pub income: i64,
    pub expense: i64,
}

/// Overview numbers for one period. Balances are always all-time (money now);
/// income/expense/profit cover the period. Transfers count in neither.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct FinanceOverview {
    /// 7 | 30 | 90 | all
    pub period: String,
    pub from_ms: i64,
    pub income: i64,
    pub expense: i64,
    /// income - expense (COGS and stock purchases are expenses when booked).
    pub profit: i64,
    pub cogs: i64,
    pub purchases: i64,
    pub transfers: i64,
    pub entries: i64,
    /// Every account with its current balance filled in.
    pub accounts: Vec<FinanceAccount>,
    pub total_balance: i64,
    pub series: Vec<FinancePoint>,
}

/// What "import past delivered orders" did.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ImportReport {
    pub orders: i64,
    pub sales_booked: i64,
    pub cogs_booked: i64,
    /// Orders whose sale (or COGS) was already booked; skipped, never doubled.
    pub already_booked: i64,
    /// Orders skipped because no account is mapped for their payment method.
    pub no_account: i64,
}

#[server(input = Json)]
pub async fn finance_accounts() -> Result<Vec<FinanceAccount>, ServerFnError> {
    crate::server::auth::require_admin().await?;
    crate::server::finance::list_accounts().await
}

/// Empty `id` creates; a set `id` updates name/type/opening balance/archived.
#[server(input = Json)]
pub async fn finance_save_account(account: FinanceAccount) -> Result<FinanceAccount, ServerFnError> {
    crate::server::auth::require_admin().await?;
    crate::server::finance::save_account(account).await
}

#[server(input = Json)]
pub async fn finance_archive_account(id: String, archived: bool) -> Result<FinanceAccount, ServerFnError> {
    crate::server::auth::require_admin().await?;
    crate::server::finance::archive_account(&id, archived).await
}

#[server(input = Json)]
pub async fn finance_entries(query: EntryQuery) -> Result<EntryPage, ServerFnError> {
    crate::server::auth::require_admin().await?;
    crate::server::finance::list_entries(&query).await
}

#[server(input = Json)]
pub async fn finance_save_entry(input: EntryInput) -> Result<FinanceEntry, ServerFnError> {
    let me = crate::server::auth::require_admin().await?;
    crate::server::finance::save_entry(input, &crate::server::orders::actor(&me)).await
}

/// Voiding keeps the row for audit but removes it from every total and balance.
#[server(input = Json)]
pub async fn finance_void_entry(id: String) -> Result<FinanceEntry, ServerFnError> {
    crate::server::auth::require_admin().await?;
    crate::server::finance::void_entry(&id).await
}

/// period: "7" | "30" | "90" | "all" (Dhaka days, today included).
#[server(input = Json)]
pub async fn finance_summary(period: String) -> Result<FinanceOverview, ServerFnError> {
    crate::server::auth::require_admin().await?;
    crate::server::finance::summary(&period).await
}

/// Default categories plus every category already used on an entry.
#[server(input = Json)]
pub async fn finance_categories() -> Result<Vec<String>, ServerFnError> {
    crate::server::auth::require_admin().await?;
    crate::server::finance::categories().await
}

#[server(input = Json)]
pub async fn finance_get_settings() -> Result<FinanceSettings, ServerFnError> {
    crate::server::auth::require_admin().await?;
    crate::server::finance::load_settings().await
}

#[server(input = Json)]
pub async fn finance_save_settings(settings: FinanceSettings) -> Result<FinanceSettings, ServerFnError> {
    let me = crate::server::auth::require_admin().await?;
    crate::server::finance::save_settings(settings, &me.id).await
}

/// Books every past Delivered order that is not booked yet (idempotent).
#[server(input = Json)]
pub async fn finance_import_delivered() -> Result<ImportReport, ServerFnError> {
    let me = crate::server::auth::require_admin().await?;
    crate::server::finance::import_delivered(&crate::server::orders::actor(&me)).await
}
