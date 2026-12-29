use super::*;
use crate::api::tasks::*;
use crate::model::{Task, TaskChecklistItem, TASK_PRIORITIES, TASK_STATUSES};
use crate::rules::{dhaka_date, dhaka_day_start};

fn status_label(s: &str, bn: bool) -> &'static str {
    match (s, bn) {
        ("todo", false) => "To do",
        ("todo", true) => "করতে হবে",
        ("in_progress", false) => "In progress",
        ("in_progress", true) => "চলমান",
        ("review", false) => "Review",
        ("review", true) => "রিভিউ",
        ("done", false) => "Done",
        ("done", true) => "সম্পন্ন",
        _ => "—",
    }
}

fn priority_label(s: &str, bn: bool) -> &'static str {
    match (s, bn) {
        ("low", false) => "Low",
        ("low", true) => "কম",
        ("high", false) => "High",
        ("high", true) => "বেশি",
        (_, true) => "মাঝারি",
        _ => "Medium",
    }
}

#[component]
fn PriorityBadge(priority: String) -> impl IntoView {
    let l = expect_context::<Lang>().0;
    let color = match priority.as_str() {
        "high" => "bg-red-100 text-red-700",
        "low" => "bg-gray-100 text-gray-600",
        _ => "bg-amber-100 text-amber-800",
    };
    view! {
        <span class=format!("inline-block px-2 py-0.5 text-xs font-semibold {color}")>
            {move || priority_label(&priority, l.get())}
        </span>
    }
}

fn now_client_ms() -> i64 {
    // Overdue display only; the server re-checks for the filter.
    chrono::Utc::now().timestamp_millis()
}

#[component]
pub fn Tasks() -> impl IntoView {
    let me = expect_context::<MeResource>();
    let my_id = move || me.get().and_then(Result::ok).flatten().map(|u| u.id).unwrap_or_default();
    let query = RwSignal::new(TaskQuery::default());
    let search = RwSignal::new(String::new());
    let board = RwSignal::new(true);
    let list = Resource::new(move || query.get(), |q| tasks_list(q));
    let staff = Resource::new(|| (), |_| task_staff_options());
    let selected = RwSignal::new(None::<Task>);
    let dragging = RwSignal::new(String::new());
    let error = RwSignal::new(String::new());
    let show_new = RwSignal::new(false);

    // New-task form fields.
    let n_title = RwSignal::new(String::new());
    let n_details = RwSignal::new(String::new());
    let n_priority = RwSignal::new("medium".to_string());
    let n_assignee = RwSignal::new(String::new());
    let n_due = RwSignal::new(String::new());
    let n_order = RwSignal::new(String::new());
    let create = Action::new(|input: &TaskInput| task_create(input.clone()));
    Effect::new(move |_| match create.value().get() {
        Some(Ok(_)) => {
            n_title.set(String::new());
            n_details.set(String::new());
            n_order.set(String::new());
            n_due.set(String::new());
            show_new.set(false);
            list.refetch();
        }
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });

    let move_act = Action::new(|(id, s): &(String, String)| task_move(id.clone(), s.clone()));
    Effect::new(move |_| match move_act.value().get() {
        Some(Ok(task)) => {
            if selected.get_untracked().map(|t| t.id) == Some(task.id.clone()) {
                selected.set(Some(task));
            }
            list.refetch();
        }
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });

    let set_q = move |f: &dyn Fn(&mut TaskQuery)| query.update(|q| f(q));
    let l = expect_context::<Lang>().0;
    let staff_options = move || staff.get().and_then(Result::ok).unwrap_or_default();
    let counts = move || {
        let tasks = list.get().and_then(Result::ok).unwrap_or_default();
        let now = now_client_ms();
        let mine = my_id();
        (
            tasks.len(),
            tasks.iter().filter(|t| t.is_open()).count(),
            tasks.iter().filter(|t| t.is_overdue(now)).count(),
            tasks.iter().filter(|t| t.is_open() && t.assignee_id == mine).count(),
        )
    };

    let submit_new = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        error.set(String::new());
        create.dispatch(TaskInput {
            title: n_title.get(),
            details: n_details.get(),
            priority: n_priority.get(),
            assignee_id: n_assignee.get(),
            due_at: dhaka_day_start(&n_due.get()).unwrap_or(0),
            order_ref: n_order.get(),
            checklist: vec![],
        });
    };

    view! {
        <div class="space-y-4">
            <div class="flex flex-wrap items-center gap-3">
                <h1 class="text-2xl font-bold">{t("Tasks", "টাস্ক")}</h1>
                <div class="ml-auto flex items-center gap-2">
                    <div class="inline-flex border border-gray-200 bg-white p-0.5 text-xs font-semibold">
                        <button class=move || if board.get() { "bg-brand px-2 py-1 text-white" } else { "px-2 py-1 text-gray-600" }
                            on:click=move |_| board.set(true)>{t("Board", "বোর্ড")}</button>
                        <button class=move || if !board.get() { "bg-brand px-2 py-1 text-white" } else { "px-2 py-1 text-gray-600" }
                            on:click=move |_| board.set(false)>{t("List", "তালিকা")}</button>
                    </div>
                    <button class=BTN_SM on:click=move |_| show_new.update(|s| *s = !*s)>
                        {t("New task", "নতুন টাস্ক")}
                    </button>
                </div>
            </div>
            <ErrorLine msg=error/>

            <Transition fallback=|| ()>
                <div class="grid grid-cols-2 gap-3 sm:grid-cols-4">
                    <Tile label=Signal::derive(t("Shown", "দেখানো হচ্ছে")) value=Signal::derive(move || counts().0.to_string())/>
                    <Tile label=Signal::derive(t("Open", "খোলা")) value=Signal::derive(move || counts().1.to_string())/>
                    <Tile label=Signal::derive(t("Overdue", "সময় পেরিয়েছে")) value=Signal::derive(move || counts().2.to_string())
                        active=Signal::derive(move || query.read().overdue)
                        on_click=Callback::new(move |_| set_q(&|q| q.overdue = !q.overdue))/>
                    <Tile label=Signal::derive(t("Mine, open", "আমার খোলা")) value=Signal::derive(move || counts().3.to_string())
                        active=Signal::derive(move || query.read().scope == "mine")
                        on_click=Callback::new(move |_| set_q(&|q| q.scope = if q.scope == "mine" { String::new() } else { "mine".into() }))/>
                </div>
            </Transition>

            <div class="flex flex-wrap items-center gap-3">
                <input class=format!("{INPUT} max-w-sm") placeholder=t("Search title, details, order — Enter", "শিরোনাম, বিবরণ, অর্ডার খুঁজুন — Enter")
                    bind:value=search on:keydown=move |ev| if ev.key() == "Enter" { let v = search.get_untracked(); set_q(&move |q| q.q = v.clone()) }/>
                <select class=format!("{INPUT} w-40") prop:value=move || query.read().scope.clone()
                    on:change=move |ev| { let v = event_target_value(&ev); set_q(&move |q| q.scope = v.clone()) }>
                    <option value="">{t("Everyone", "সবাই")}</option>
                    <option value="mine">{t("Mine", "আমার")}</option>
                </select>
                <select class=format!("{INPUT} w-44") prop:value=move || query.read().assignee_id.clone()
                    on:change=move |ev| { let v = event_target_value(&ev); set_q(&move |q| q.assignee_id = v.clone()) }>
                    <option value="">{t("Any assignee", "যেকোনো দায়িত্বপ্রাপ্ত")}</option>
                    <Transition fallback=|| ()>
                    {move || staff_options().into_iter().map(|s| view! {
                        <option value=s.id.clone()>{s.name.clone()}</option>
                    }).collect_view()}
                    </Transition>
                </select>
                <select class=format!("{INPUT} w-40") prop:value=move || query.read().priority.clone()
                    on:change=move |ev| { let v = event_target_value(&ev); set_q(&move |q| q.priority = v.clone()) }>
                    <option value="">{t("Any priority", "যেকোনো অগ্রাধিকার")}</option>
                    {TASK_PRIORITIES.map(|p| view! { <option value=p>{move || priority_label(p, l.get())}</option> })}
                </select>
                <label class="flex items-center gap-2 text-sm">
                    <input type="checkbox" prop:checked=move || query.read().overdue
                        on:change=move |ev| { let v = event_target_checked(&ev); set_q(&move |q| q.overdue = v) }/>
                    {t("Overdue only", "শুধু সময় পেরোনো")}
                </label>
            </div>

            <Show when=move || show_new.get()>
                <form on:submit=submit_new class=format!("{CARD} space-y-3")>
                    <h2 class="font-semibold">{t("New task", "নতুন টাস্ক")}</h2>
                    <div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
                        <div class="sm:col-span-2">
                            <label class=LABEL>{t("Title", "শিরোনাম")}</label>
                            <input class=INPUT required bind:value=n_title/>
                        </div>
                        <div>
                            <label class=LABEL>{t("Assignee", "দায়িত্বপ্রাপ্ত")}</label>
                            <select class=INPUT prop:value=move || n_assignee.get()
                                on:change=move |ev| n_assignee.set(event_target_value(&ev))>
                                <option value="">{t("Unassigned", "দায়িত্ব দেওয়া হয়নি")}</option>
                                <Transition fallback=|| ()>
                                {move || staff_options().into_iter().map(|s| view! {
                                    <option value=s.id.clone()>{format!("{} ({})", s.name, s.role)}</option>
                                }).collect_view()}
                                </Transition>
                            </select>
                        </div>
                        <div class="sm:col-span-2 lg:col-span-3">
                            <label class=LABEL>{t("Details", "বিবরণ")}</label>
                            <textarea class=INPUT rows="2" bind:value=n_details></textarea>
                        </div>
                        <div>
                            <label class=LABEL>{t("Priority", "অগ্রাধিকার")}</label>
                            <select class=INPUT prop:value=move || n_priority.get()
                                on:change=move |ev| n_priority.set(event_target_value(&ev))>
                                {TASK_PRIORITIES.map(|p| view! { <option value=p>{move || priority_label(p, l.get())}</option> })}
                            </select>
                        </div>
                        <div>
                            <label class=LABEL>{t("Due date", "শেষ তারিখ")}</label>
                            <input class=INPUT type="date" bind:value=n_due/>
                        </div>
                        <div>
                            <label class=LABEL>{t("Linked order (ORD-…)", "সংযুক্ত অর্ডার (ORD-…)")}</label>
                            <input class=INPUT bind:value=n_order placeholder="ORD-"/>
                        </div>
                    </div>
                    <button type="submit" class=BTN_SM disabled=move || create.pending().get()>
                        {t("Create task", "টাস্ক তৈরি করুন")}
                    </button>
                </form>
            </Show>

            <Transition fallback=Loading>
                {move || list.get().map(|r| match r {
                    Err(e) => view! { <p class="text-red-600">{err_text(&e)}</p> }.into_any(),
                    Ok(tasks) if board.get() => view! {
                        <div class="grid gap-3 md:grid-cols-2 xl:grid-cols-4">
                            {TASK_STATUSES.map(|status| {
                                let col_tasks: Vec<Task> = tasks.iter().filter(|t| t.status == status).cloned().collect();
                                let count = col_tasks.len();
                                view! {
                                    <section
                                        class="min-h-40 border border-gray-200 bg-gray-100/60 p-2"
                                        on:dragover=move |ev| ev.prevent_default()
                                        on:drop=move |ev| {
                                            ev.prevent_default();
                                            let id = dragging.get_untracked();
                                            if !id.is_empty() {
                                                error.set(String::new());
                                                move_act.dispatch((id, status.to_string()));
                                            }
                                            dragging.set(String::new());
                                        }
                                    >
                                        <h2 class="flex items-center justify-between px-1 pb-2 text-sm font-bold">
                                            {move || status_label(status, l.get())}
                                            <span class="bg-white px-2 py-0.5 text-xs text-gray-600 ring-1 ring-gray-200">{count}</span>
                                        </h2>
                                        <div class="space-y-2">
                                            {col_tasks.into_iter().map(|task| {
                                                let open_task = task.clone();
                                                let drag_id = task.id.clone();
                                                view! {
                                                    <article
                                                        class="cursor-pointer border border-gray-200 bg-white p-3 shadow-sm hover:border-brand"
                                                        draggable="true"
                                                        on:dragstart=move |_| dragging.set(drag_id.clone())
                                                        on:click=move |_| selected.set(Some(open_task.clone()))
                                                    >
                                                        <TaskCardBody task=task.clone()/>
                                                    </article>
                                                }
                                            }).collect_view()}
                                        </div>
                                    </section>
                                }
                            })}
                        </div>
                    }.into_any(),
                    Ok(tasks) => view! {
                        <div class=format!("{CARD} overflow-x-auto p-0")>
                            <table class="min-w-full text-sm">
                                <thead class="bg-gray-50"><tr>
                                    <th class=TH>{t("Task", "টাস্ক")}</th>
                                    <th class=TH>{t("Status", "অবস্থা")}</th>
                                    <th class=TH>{t("Priority", "অগ্রাধিকার")}</th>
                                    <th class=TH>{t("Assignee", "দায়িত্বপ্রাপ্ত")}</th>
                                    <th class=TH>{t("Due", "শেষ তারিখ")}</th>
                                    <th class=TH>{t("Order", "অর্ডার")}</th>
                                </tr></thead>
                                <tbody class="divide-y divide-gray-100">
                                    {tasks.into_iter().map(|task| {
                                        let open_task = task.clone();
                                        let overdue = task.is_overdue(now_client_ms());
                                        view! {
                                            <tr class="cursor-pointer hover:bg-gray-50" on:click=move |_| selected.set(Some(open_task.clone()))>
                                                <td class=TD>
                                                    <span class="font-medium">{task.title.clone()}</span>
                                                    <span class="block text-xs text-gray-500">{task.creator_name.clone()}</span>
                                                </td>
                                                <td class=TD>{move || status_label(&task.status, l.get())}</td>
                                                <td class=TD><PriorityBadge priority=task.priority.clone()/></td>
                                                <td class=TD>{if task.assignee_name.is_empty() { "—".to_string() } else { task.assignee_name.clone() }}</td>
                                                <td class=if overdue { format!("{TD} font-semibold text-red-600") } else { TD.to_string() }>
                                                    {if task.due_at > 0 { dhaka_date(task.due_at) } else { "—".into() }}
                                                </td>
                                                <td class=TD>{if task.order_code.is_empty() { "—".to_string() } else { task.order_code.clone() }}</td>
                                            </tr>
                                        }
                                    }).collect_view()}
                                </tbody>
                            </table>
                        </div>
                    }.into_any(),
                })}
            </Transition>

            {move || selected.get().map(|task| view! {
                <TaskDrawer
                    task=task
                    staff=staff_options()
                    on_close=Callback::new(move |_| selected.set(None))
                    on_saved=Callback::new(move |task: Task| { selected.set(Some(task)); list.refetch(); })
                    on_deleted=Callback::new(move |_| { selected.set(None); list.refetch(); })
                />
            })}
        </div>
    }
}

#[component]
fn TaskCardBody(task: Task) -> impl IntoView {
    let l = expect_context::<Lang>().0;
    let overdue = task.is_overdue(now_client_ms());
    let (done, total) = task.checklist_done();
    view! {
        <p class="text-sm font-semibold leading-5">{task.title.clone()}</p>
        {(!task.details.is_empty()).then(|| view! {
            <p class="mt-1 line-clamp-2 text-xs text-gray-600">{task.details.clone()}</p>
        })}
        <div class="mt-2 flex flex-wrap items-center gap-1.5 text-xs text-gray-600">
            <PriorityBadge priority=task.priority.clone()/>
            {(!task.assignee_name.is_empty()).then(|| view! {
                <span class="bg-gray-100 px-2 py-0.5 font-semibold">{task.assignee_name.clone()}</span>
            })}
            {(task.due_at > 0).then(|| view! {
                <span class=if overdue { "bg-red-100 px-2 py-0.5 font-semibold text-red-700" } else { "bg-gray-100 px-2 py-0.5" }>
                    {dhaka_date(task.due_at)}
                </span>
            })}
            {(total > 0).then(|| view! {
                <span class="bg-gray-100 px-2 py-0.5">{format!("{done}/{total}")}</span>
            })}
            {(!task.order_code.is_empty()).then(|| view! {
                <span class="bg-brand/10 px-2 py-0.5 font-semibold text-brand">{task.order_code.clone()}</span>
            })}
            {(!task.comments.is_empty()).then(|| view! {
                <span class="bg-gray-100 px-2 py-0.5">{move || format!("{} {}", task.comments.len(), if l.get() { "মন্তব্য" } else { "comments" })}</span>
            })}
        </div>
    }
}

#[component]
fn TaskDrawer(
    task: Task,
    staff: Vec<StaffOption>,
    on_close: Callback<()>,
    on_saved: Callback<Task>,
    on_deleted: Callback<()>,
) -> impl IntoView {
    let me = expect_context::<MeResource>();
    let (my_id, is_admin) = me
        .get_untracked()
        .and_then(Result::ok)
        .flatten()
        .map(|u| (u.id, u.role == "admin"))
        .unwrap_or_default();
    let can_edit = is_admin || my_id == task.creator_id || my_id == task.assignee_id;
    let l = expect_context::<Lang>().0;
    let error = RwSignal::new(String::new());

    let title = RwSignal::new(task.title.clone());
    let details = RwSignal::new(task.details.clone());
    let priority = RwSignal::new(task.priority.clone());
    let assignee = RwSignal::new(task.assignee_id.clone());
    let due = RwSignal::new(if task.due_at > 0 { dhaka_date(task.due_at) } else { String::new() });
    let order_ref = RwSignal::new(task.order_code.clone());
    let checklist = RwSignal::new(task.checklist.clone());
    let new_item = RwSignal::new(String::new());
    let comment = RwSignal::new(String::new());
    let status = RwSignal::new(task.status.clone());

    let update = Action::new(|(id, input): &(String, TaskInput)| task_update(id.clone(), input.clone()));
    let move_act = Action::new(|(id, s): &(String, String)| task_move(id.clone(), s.clone()));
    let comment_act = Action::new(|(id, text): &(String, String)| task_comment(id.clone(), text.clone()));
    let delete = Action::new(|id: &String| task_delete(id.clone()));
    for act_value in [update.value(), move_act.value(), comment_act.value()] {
        Effect::new(move |_| match act_value.get() {
            Some(Ok(task)) => on_saved.run(task),
            Some(Err(e)) => error.set(err_text(&e)),
            None => {}
        });
    }
    Effect::new(move |_| match delete.value().get() {
        Some(Ok(())) => on_deleted.run(()),
        Some(Err(e)) => error.set(err_text(&e)),
        None => {}
    });

    let id_save = task.id.clone();
    let save = move |_| {
        error.set(String::new());
        update.dispatch((
            id_save.clone(),
            TaskInput {
                title: title.get(),
                details: details.get(),
                priority: priority.get(),
                assignee_id: assignee.get(),
                due_at: dhaka_day_start(&due.get()).unwrap_or(0),
                order_ref: order_ref.get(),
                checklist: checklist.get(),
            },
        ));
    };
    let id_comment = StoredValue::new(task.id.clone());
    let send_comment = move |_| {
        let text = comment.get();
        if text.trim().is_empty() {
            return;
        }
        error.set(String::new());
        comment.set(String::new());
        comment_act.dispatch((id_comment.get_value(), text));
    };
    let id_move = task.id.clone();
    let id_delete = task.id.clone();
    let comments = task.comments.clone();
    let activity: Vec<_> = task.activity.iter().rev().cloned().collect();
    let order_link = (!task.order_id.is_empty()).then(|| format!("/admin/orders/{}", task.order_id));
    let order_code = task.order_code.clone();
    let creator_line = format!("{} · {}", task.creator_name, date_time(task.created_at));

    view! {
        <div class="fixed inset-0 z-50">
            <div class="absolute inset-0 bg-black/40" on:click=move |_| on_close.run(())></div>
            <aside class="absolute right-0 top-0 flex h-full w-full max-w-md flex-col overflow-y-auto bg-white shadow-2xl">
                <div class="sticky top-0 flex items-start justify-between gap-3 border-b bg-white px-4 py-3">
                    <div>
                        <h2 class="font-bold leading-5">{task.title.clone()}</h2>
                        <p class="mt-0.5 text-xs text-gray-500">{creator_line}</p>
                    </div>
                    <button aria-label="Close" class="text-gray-500 hover:text-brand" on:click=move |_| on_close.run(())>
                        <Icon d=ic::X cls="w-5 h-5"/>
                    </button>
                </div>
                <div class="space-y-4 px-4 py-4">
                    <ErrorLine msg=error/>
                    {order_link.map(|href| view! {
                        <a href=href class="block bg-brand/10 px-3 py-2 text-sm font-semibold text-brand hover:bg-brand/20">
                            {t("Linked order", "সংযুক্ত অর্ডার")}": "{order_code}
                        </a>
                    })}
                    <div>
                        <label class=LABEL>{t("Status", "অবস্থা")}</label>
                        <select class=INPUT disabled=!can_edit prop:value=move || status.get()
                            on:change=move |ev| {
                                let v = event_target_value(&ev);
                                status.set(v.clone());
                                error.set(String::new());
                                move_act.dispatch((id_move.clone(), v));
                            }>
                            {TASK_STATUSES.map(|s| view! { <option value=s>{move || status_label(s, l.get())}</option> })}
                        </select>
                    </div>
                    <div>
                        <label class=LABEL>{t("Title", "শিরোনাম")}</label>
                        <input class=INPUT disabled=!can_edit bind:value=title/>
                    </div>
                    <div>
                        <label class=LABEL>{t("Details", "বিবরণ")}</label>
                        <textarea class=INPUT rows="3" disabled=!can_edit bind:value=details></textarea>
                    </div>
                    <div class="grid grid-cols-2 gap-3">
                        <div>
                            <label class=LABEL>{t("Assignee", "দায়িত্বপ্রাপ্ত")}</label>
                            <select class=INPUT disabled=!can_edit prop:value=move || assignee.get()
                                on:change=move |ev| assignee.set(event_target_value(&ev))>
                                <option value="">{t("Unassigned", "দায়িত্ব দেওয়া হয়নি")}</option>
                                {staff.into_iter().map(|s| view! {
                                    <option value=s.id.clone()>{s.name.clone()}</option>
                                }).collect_view()}
                            </select>
                        </div>
                        <div>
                            <label class=LABEL>{t("Priority", "অগ্রাধিকার")}</label>
                            <select class=INPUT disabled=!can_edit prop:value=move || priority.get()
                                on:change=move |ev| priority.set(event_target_value(&ev))>
                                {TASK_PRIORITIES.map(|p| view! { <option value=p>{move || priority_label(p, l.get())}</option> })}
                            </select>
                        </div>
                        <div>
                            <label class=LABEL>{t("Due date", "শেষ তারিখ")}</label>
                            <input class=INPUT type="date" disabled=!can_edit bind:value=due/>
                        </div>
                        <div>
                            <label class=LABEL>{t("Linked order (ORD-…)", "সংযুক্ত অর্ডার (ORD-…)")}</label>
                            <input class=INPUT disabled=!can_edit bind:value=order_ref placeholder="ORD-"/>
                        </div>
                    </div>

                    <div>
                        <h3 class="mb-2 text-sm font-bold">{t("Checklist", "চেকলিস্ট")}</h3>
                        <div class="space-y-1.5">
                            {move || checklist.get().into_iter().enumerate().map(|(i, item)| view! {
                                <label class="flex items-center gap-2 border border-gray-100 bg-gray-50 px-2 py-1.5 text-sm">
                                    <input type="checkbox" disabled=!can_edit prop:checked=item.done
                                        on:change=move |ev| checklist.update(|c| if let Some(it) = c.get_mut(i) { it.done = event_target_checked(&ev) })/>
                                    <span class=if item.done { "flex-1 text-gray-400 line-through" } else { "flex-1" }>{item.text.clone()}</span>
                                    {can_edit.then(|| view! {
                                        <button class="text-xs font-semibold text-red-600" on:click=move |_| checklist.update(|c| { c.remove(i); })>
                                            {t("Remove", "সরান")}
                                        </button>
                                    })}
                                </label>
                            }).collect_view()}
                        </div>
                        {can_edit.then(|| view! {
                            <div class="mt-2 flex gap-2">
                                <input class=INPUT placeholder=t("Add checklist item — Enter", "চেকলিস্ট আইটেম যোগ করুন — Enter")
                                    bind:value=new_item
                                    on:keydown=move |ev| {
                                        if ev.key() == "Enter" {
                                            let text = new_item.get_untracked();
                                            if !text.trim().is_empty() {
                                                checklist.update(|c| c.push(TaskChecklistItem { text, done: false }));
                                                new_item.set(String::new());
                                            }
                                        }
                                    }/>
                            </div>
                        })}
                    </div>

                    {can_edit.then(|| view! {
                        <div class="flex items-center gap-2">
                            <button class=BTN_SM disabled=move || update.pending().get() on:click=save>
                                {t("Save changes", "পরিবর্তন সংরক্ষণ করুন")}
                            </button>
                            <ConfirmButton
                                label=Signal::derive(move || if l.get() { "টাস্ক মুছুন" } else { "Delete task" })
                                on_confirm=Callback::new(move |_| { error.set(String::new()); delete.dispatch(id_delete.clone()); })/>
                        </div>
                    })}
                    {(!can_edit).then(|| view! {
                        <p class="bg-gray-50 px-3 py-2 text-xs text-gray-600">
                            {t("Only the creator, assignee or an admin can edit this task. You can still comment.",
                               "শুধু তৈরি করা ব্যক্তি, দায়িত্বপ্রাপ্ত বা অ্যাডমিন এই টাস্ক বদলাতে পারেন। আপনি মন্তব্য করতে পারবেন।")}
                        </p>
                    })}

                    <div>
                        <h3 class="mb-2 text-sm font-bold">{t("Comments", "মন্তব্য")}</h3>
                        <div class="space-y-2">
                            {comments.into_iter().map(|c| view! {
                                <div class="border border-gray-100 bg-gray-50 px-3 py-2">
                                    <p class="text-xs font-semibold">{c.author_name.clone()}
                                        <span class="ml-2 font-normal text-gray-400">{date_time(c.at)}</span>
                                    </p>
                                    <p class="mt-0.5 whitespace-pre-wrap text-sm">{c.text.clone()}</p>
                                </div>
                            }).collect_view()}
                        </div>
                        <div class="mt-2 flex gap-2">
                            <input class=INPUT placeholder=t("Write a comment — Enter", "মন্তব্য লিখুন — Enter")
                                bind:value=comment
                                on:keydown=move |ev| if ev.key() == "Enter" { send_comment(()) }/>
                            <button class=BTN_GHOST on:click=move |_| send_comment(())>{t("Send", "পাঠান")}</button>
                        </div>
                    </div>

                    <div>
                        <h3 class="mb-2 text-sm font-bold">{t("Activity", "কার্যকলাপ")}</h3>
                        <ul class="space-y-1 text-xs text-gray-600">
                            {activity.into_iter().map(|a| view! {
                                <li class="flex flex-wrap gap-x-2 border-b border-gray-50 py-1">
                                    <span class="font-semibold">{a.actor.clone()}</span>
                                    <span>{a.kind.clone()}</span>
                                    {(!a.detail.is_empty()).then(|| view! { <span class="text-gray-500">{a.detail.clone()}</span> })}
                                    <span class="ml-auto text-gray-400">{date_time(a.at)}</span>
                                </li>
                            }).collect_view()}
                        </ul>
                    </div>
                </div>
            </aside>
        </div>
    }
}
