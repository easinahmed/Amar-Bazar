//! Tasks (/admin/tasks): any staffer creates/comments; creator, assignee or an
//! admin edits, moves and deletes. Assigning someone else rings their bell.

use crate::model::{Task, TaskChecklistItem};
#[cfg(feature = "ssr")]
use crate::model::TaskComment as CommentEntry;
use leptos::prelude::*;
use leptos::server_fn::codec::Json;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TaskQuery {
    /// all | mine
    pub scope: String,
    pub assignee_id: String,
    pub priority: String,
    pub overdue: bool,
    pub q: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TaskInput {
    pub title: String,
    pub details: String,
    pub priority: String,
    pub assignee_id: String,
    /// Start of due day in Dhaka, 0 = none.
    pub due_at: i64,
    /// Order code (ORD-...) or _id, empty = no link.
    pub order_ref: String,
    pub checklist: Vec<TaskChecklistItem>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct StaffOption {
    pub id: String,
    pub name: String,
    pub role: String,
}

/// Active staff for assignee pickers (staff_list is admin-only; this is not).
#[server(input = Json)]
pub async fn task_staff_options() -> Result<Vec<StaffOption>, ServerFnError> {
    use crate::server::auth::UserDoc;
    use crate::server::db::*;
    crate::server::auth::require_staff().await?;
    let staff = find_vec(
        &col::<UserDoc>(USERS),
        bson::doc! { "role": { "$in": ["admin", "moderator"] }, "is_active": true },
        Some(bson::doc! { "full_name": 1 }),
        None,
    )
    .await
    .map_err(super::db_err)?;
    Ok(staff.into_iter().map(|u| StaffOption { id: u.id, name: u.full_name, role: u.role }).collect())
}

#[server(input = Json)]
pub async fn tasks_list(query: TaskQuery) -> Result<Vec<Task>, ServerFnError> {
    use crate::server::db::*;
    let me = crate::server::auth::require_staff().await?;
    let mut filter = bson::doc! {};
    if query.scope == "mine" {
        filter.insert("assignee_id", &me.id);
    } else if !query.assignee_id.is_empty() {
        filter.insert("assignee_id", &query.assignee_id);
    }
    if !query.priority.is_empty() {
        filter.insert("priority", &query.priority);
    }
    let q = query.q.trim();
    if !q.is_empty() {
        let rx = bson::Regex { pattern: regex_escape(q), options: "i".into() };
        filter.insert(
            "$or",
            vec![
                bson::doc! { "title": &rx },
                bson::doc! { "details": &rx },
                bson::doc! { "order_code": &rx },
            ],
        );
    }
    let mut tasks = find_vec(&col::<Task>(TASKS), filter, Some(bson::doc! { "created_at": -1 }), Some(500))
        .await
        .map_err(super::db_err)?;
    if query.overdue {
        let now = now_ms();
        tasks.retain(|t| t.is_overdue(now));
    }
    Ok(tasks)
}

#[cfg(feature = "ssr")]
async fn apply_input(task: &mut Task, input: &TaskInput) -> Result<(), ServerFnError> {
    use crate::rules::clean;
    use crate::server::tasks as core;
    let (title, details, priority) = core::clean_fields(&input.title, &input.details, &input.priority).map_err(super::err)?;
    task.title = title;
    task.details = details;
    task.priority = priority;
    task.due_at = input.due_at.max(0);
    if input.assignee_id.is_empty() {
        task.assignee_id = String::new();
        task.assignee_name = String::new();
    } else {
        let member = core::staff_member(&input.assignee_id)
            .await
            .ok_or_else(|| super::err("Assignee is not an active team member"))?;
        task.assignee_id = member.id;
        task.assignee_name = member.full_name;
    }
    let (order_id, order_code) = core::resolve_order(&input.order_ref).await.map_err(super::err)?;
    task.order_id = order_id;
    task.order_code = order_code;
    task.checklist = input
        .checklist
        .iter()
        .map(|c| TaskChecklistItem { text: clean(&c.text, 200), done: c.done })
        .filter(|c| !c.text.is_empty())
        .take(50)
        .collect();
    Ok(())
}

#[cfg(feature = "ssr")]
async fn notify_assignee(task: &Task, actor_id: &str) {
    if !task.assignee_id.is_empty() && task.assignee_id != actor_id {
        crate::server::notify::notify_admins(
            "task",
            &format!("Task assigned to {}", task.assignee_name),
            &task.title,
            "/admin/tasks",
        )
        .await;
    }
}

#[server(input = Json)]
pub async fn task_create(input: TaskInput) -> Result<Task, ServerFnError> {
    use crate::server::db::*;
    use crate::server::tasks as core;
    let me = crate::server::auth::require_staff().await?;
    let now = now_ms();
    let mut task = Task {
        id: new_id(),
        status: "todo".into(),
        creator_id: me.id.clone(),
        creator_name: me.full_name.clone(),
        created_at: now,
        updated_at: now,
        ..Default::default()
    };
    apply_input(&mut task, &input).await?;
    let title = task.title.clone();
    core::log(&mut task, "created", &me.full_name, &title);
    if !task.assignee_name.is_empty() {
        let name = task.assignee_name.clone();
        core::log(&mut task, "assigned", &me.full_name, &name);
    }
    col::<Task>(TASKS).insert_one(&task).await.map_err(super::db_err)?;
    notify_assignee(&task, &me.id).await;
    Ok(task)
}

#[cfg(feature = "ssr")]
async fn editable(id: &str) -> Result<(crate::server::auth::UserDoc, Task), ServerFnError> {
    let me = crate::server::auth::require_staff().await?;
    let task = crate::server::tasks::find(id).await.ok_or_else(|| super::err("Task not found"))?;
    if !crate::server::tasks::can_edit(&me, &task) {
        return Err(super::err("Only the creator, assignee or an admin can change this task"));
    }
    Ok((me, task))
}

#[server(input = Json)]
pub async fn task_update(id: String, input: TaskInput) -> Result<Task, ServerFnError> {
    use crate::server::tasks as core;
    let (me, mut task) = editable(&id).await?;
    let prev_assignee = task.assignee_id.clone();
    apply_input(&mut task, &input).await?;
    if task.assignee_id != prev_assignee {
        let detail = if task.assignee_name.is_empty() { "Unassigned".to_string() } else { task.assignee_name.clone() };
        core::log(&mut task, "assigned", &me.full_name, &detail);
    } else {
        core::log(&mut task, "edited", &me.full_name, "");
    }
    core::save(&mut task).await.map_err(super::err)?;
    if task.assignee_id != prev_assignee {
        notify_assignee(&task, &me.id).await;
    }
    Ok(task)
}

#[server(input = Json)]
pub async fn task_move(id: String, status: String) -> Result<Task, ServerFnError> {
    use crate::server::tasks as core;
    core::check_status(&status).map_err(super::err)?;
    let (me, mut task) = editable(&id).await?;
    if task.status != status {
        task.status = status.clone();
        core::log(&mut task, "status", &me.full_name, &status);
        core::save(&mut task).await.map_err(super::err)?;
    }
    Ok(task)
}

/// Any staffer may comment, even when they cannot edit the task.
#[server(input = Json)]
pub async fn task_comment(id: String, text: String) -> Result<Task, ServerFnError> {
    use crate::rules::clean;
    use crate::server::db::now_ms;
    use crate::server::tasks as core;
    let me = crate::server::auth::require_staff().await?;
    let text = clean(&text, 2000);
    if text.is_empty() {
        return Err(super::err("Write a comment first"));
    }
    let mut task = core::find(&id).await.ok_or_else(|| super::err("Task not found"))?;
    task.comments.push(CommentEntry { author_id: me.id.clone(), author_name: me.full_name.clone(), text, at: now_ms() });
    if task.comments.len() > 200 {
        let drop = task.comments.len() - 200;
        task.comments.drain(..drop);
    }
    core::log(&mut task, "comment", &me.full_name, "");
    core::save(&mut task).await.map_err(super::err)?;
    Ok(task)
}

#[server(input = Json)]
pub async fn task_delete(id: String) -> Result<(), ServerFnError> {
    use crate::server::db::*;
    editable(&id).await?;
    col::<Task>(TASKS).delete_one(bson::doc! { "_id": &id }).await.map_err(super::db_err)?;
    Ok(())
}
