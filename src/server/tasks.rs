//! Task storage: optimistic-lock saves (like orders), permissions, activity log.

use super::auth::UserDoc;
use super::db::{col, find_vec, now_ms, ORDERS, TASKS, USERS};
use crate::model::{Order, Task, TaskActivity, TASK_PRIORITIES, TASK_STATUSES};
use crate::rules::clean;
use bson::doc;
use std::collections::HashMap;

pub fn can_edit(user: &UserDoc, task: &Task) -> bool {
    user.role == "admin" || user.id == task.creator_id || user.id == task.assignee_id
}

pub fn log(task: &mut Task, kind: &str, actor: &str, detail: &str) {
    task.activity.push(TaskActivity { kind: kind.into(), actor: actor.into(), at: now_ms(), detail: clean(detail, 200) });
    // Keep the log bounded; the newest entries matter.
    if task.activity.len() > 100 {
        let drop = task.activity.len() - 100;
        task.activity.drain(..drop);
    }
}

/// Saves with the optimistic lock: refused when someone saved after we loaded.
pub async fn save(task: &mut Task) -> Result<(), String> {
    let prev = task.version;
    task.version += 1;
    task.updated_at = now_ms();
    let res = col::<Task>(TASKS)
        .replace_one(doc! { "_id": &task.id, "version": prev }, &*task)
        .await
        .map_err(|e| e.to_string())?;
    if res.matched_count == 0 {
        task.version = prev;
        return Err("This task was just changed by someone else. Reload and try again.".into());
    }
    Ok(())
}

pub async fn find(id: &str) -> Option<Task> {
    col::<Task>(TASKS).find_one(doc! { "_id": id }).await.ok()?
}

/// Active staff member by id (for assignee validation + display name).
pub async fn staff_member(id: &str) -> Option<UserDoc> {
    col::<UserDoc>(USERS)
        .find_one(doc! { "_id": id, "role": { "$in": ["admin", "moderator"] }, "is_active": true })
        .await
        .ok()?
}

/// Resolves a typed order reference (ORD- code or _id) to (id, code).
pub async fn resolve_order(reference: &str) -> Result<(String, String), String> {
    let r = reference.trim();
    if r.is_empty() {
        return Ok((String::new(), String::new()));
    }
    let order = col::<Order>(ORDERS)
        .find_one(doc! { "$or": [{ "order_id": r }, { "_id": r }] })
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("Order {r} not found"))?;
    Ok((order.id, order.order_id))
}

/// Validates + normalises the editable fields shared by create/update.
pub fn clean_fields(title: &str, details: &str, priority: &str) -> Result<(String, String, String), String> {
    let title = clean(title, 200);
    if title.is_empty() {
        return Err("Give the task a title".into());
    }
    if !TASK_PRIORITIES.contains(&priority) {
        return Err("Priority must be low, medium or high".into());
    }
    Ok((title, clean(details, 4000), priority.to_string()))
}

pub fn check_status(status: &str) -> Result<(), String> {
    if TASK_STATUSES.contains(&status) {
        Ok(())
    } else {
        Err("Status must be todo, in_progress, review or done".into())
    }
}

/// Open (not done) task count per assignee id, for the Team page.
pub async fn open_counts() -> HashMap<String, i64> {
    let tasks = find_vec(&col::<Task>(TASKS), doc! { "status": { "$ne": "done" } }, None, None).await.unwrap_or_default();
    let mut out: HashMap<String, i64> = HashMap::new();
    for t in tasks {
        if !t.assignee_id.is_empty() {
            *out.entry(t.assignee_id).or_default() += 1;
        }
    }
    out
}
