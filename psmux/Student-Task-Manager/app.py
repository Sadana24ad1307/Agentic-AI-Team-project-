"""Student Task Manager - Streamlit dashboard."""

import logging
from datetime import datetime
from html import escape

import streamlit as st

from task_manager import TaskManager, TaskStorageError

logging.basicConfig(level=logging.INFO, format="%(levelname)s %(name)s: %(message)s")

st.set_page_config(page_title="Student Task Manager", layout="wide")

APP_CSS = """
<style>
    .stApp {
        background:
            radial-gradient(1100px 520px at 8% -12%, #e8edff 0%, rgba(232, 237, 255, 0) 60%),
            radial-gradient(900px 480px at 102% -6%, #e6f0ff 0%, rgba(230, 240, 255, 0) 55%),
            #f8fafc;
    }
    .block-container { padding-top: 2.4rem; padding-bottom: 3.5rem; max-width: 1180px; }

    .app-header { display: flex; align-items: center; gap: 1.1rem; margin-bottom: 1.6rem; }
    .app-icon {
        width: 58px; height: 58px; min-width: 58px; border-radius: 18px;
        background: linear-gradient(135deg, #4f46e5 0%, #2563eb 100%);
        display: flex; align-items: center; justify-content: center;
        box-shadow: 0 12px 26px rgba(79, 70, 229, 0.28);
    }
    .app-icon svg { width: 30px; height: 30px; stroke: #ffffff; }
    .app-title {
        margin: 0; font-size: 2.05rem; font-weight: 700; color: #0f172a;
        letter-spacing: -0.02em; line-height: 1.15;
    }
    .app-subtitle { margin: 0.3rem 0 0; font-size: 0.98rem; color: #64748b; }

    [data-testid="stMetric"] {
        background: #ffffff; border: 1px solid #e6eaf2; border-radius: 16px;
        padding: 1.05rem 1.25rem; box-shadow: 0 6px 18px rgba(15, 23, 42, 0.06);
    }
    [data-testid="stMetric"] [data-testid="stMetricLabel"] { color: #64748b; font-weight: 600; }
    [data-testid="stMetric"] [data-testid="stMetricValue"] {
        font-size: 2.15rem; font-weight: 700; color: #0f172a; letter-spacing: -0.02em;
    }
    [data-testid="stColumn"]:nth-child(1) [data-testid="stMetric"] { border-top: 4px solid #4f46e5; }
    [data-testid="stColumn"]:nth-child(2) [data-testid="stMetric"] { border-top: 4px solid #f59e0b; }
    [data-testid="stColumn"]:nth-child(3) [data-testid="stMetric"] { border-top: 4px solid #10b981; }

    [data-testid="stProgress"] > div > div > div > div {
        background: linear-gradient(90deg, #4f46e5 0%, #2563eb 100%);
    }
    .progress-label { font-size: 0.9rem; font-weight: 600; color: #475569; margin-top: 0.45rem; }

    [data-testid="stForm"] {
        background: #ffffff; border: 1px solid #e6eaf2; border-radius: 18px;
        padding: 1.15rem 1.4rem 0.6rem; box-shadow: 0 8px 24px rgba(15, 23, 42, 0.06);
    }
    [data-testid="stForm"] label { font-weight: 600; color: #334155; }

    [data-testid="stButton"] button {
        border-radius: 12px; font-weight: 600; border: 1px solid #e2e8f0;
        background: #ffffff; color: #334155; padding: 0.4rem 0.9rem;
        transition: transform 0.15s ease, border-color 0.15s ease, color 0.15s ease;
    }
    [data-testid="stButton"] button:hover {
        border-color: #4f46e5; color: #4f46e5; transform: translateY(-1px);
    }
    [data-testid="stButton"] button[kind="secondary"]:hover {
        border-color: #ef4444; color: #ef4444;
    }
    [data-testid="stFormSubmitButton"] button {
        background: linear-gradient(135deg, #4f46e5 0%, #2563eb 100%); color: #ffffff;
        border: none; box-shadow: 0 8px 18px rgba(79, 70, 229, 0.26);
    }
    [data-testid="stFormSubmitButton"] button:hover { color: #ffffff; filter: brightness(1.06); }

    [data-testid="stRadio"] div[role="radiogroup"] {
        display: inline-flex; gap: 0.35rem; background: #eef2ff; padding: 0.35rem;
        border-radius: 14px; border: 1px solid #e0e7ff;
    }
    [data-testid="stRadioOption"] {
        background: transparent; border-radius: 11px; padding: 0.35rem 1.05rem;
        font-weight: 600; color: #64748b; margin: 0; cursor: pointer;
    }
    [data-testid="stRadioOption"] div > div { border-color: #cbd5e1 !important; }
    [data-testid="stRadioOption"][data-selected="true"] {
        background: #ffffff; color: #4f46e5; box-shadow: 0 4px 12px rgba(79, 70, 229, 0.16);
    }
    [data-testid="stRadioOption"][data-selected="true"] div > div { border-color: #4f46e5 !important; }
    [data-testid="stRadioOption"][data-selected="true"] div > div > div { background-color: #4f46e5 !important; }

    [data-testid="stVerticalBlockBorderWrapper"] {
        background: #ffffff; border: 1px solid #e6eaf2; border-radius: 16px;
        box-shadow: 0 4px 14px rgba(15, 23, 42, 0.05);
    }
    .task-title { font-size: 1.08rem; font-weight: 650; color: #0f172a; word-break: break-word; }
    .task-title.done { text-decoration: line-through; color: #94a3b8; }
    .badge {
        display: inline-block; padding: 0.16rem 0.62rem; border-radius: 999px;
        font-size: 0.76rem; font-weight: 700; letter-spacing: 0.02em;
    }
    .badge-pending { background: #fef3c7; color: #b45309; }
    .badge-completed { background: #d1fae5; color: #047857; }
    .task-time { color: #94a3b8; font-size: 0.8rem; margin-left: 0.45rem; }

    .empty-state {
        text-align: center; padding: 2.4rem 1rem; background: #ffffff;
        border: 1px dashed #c7d2fe; border-radius: 18px;
    }
    .empty-state svg { stroke: #818cf8; }
    .empty-state h3 { margin: 0.7rem 0 0.25rem; color: #1e293b; font-size: 1.1rem; }
    .empty-state p { margin: 0; color: #64748b; font-size: 0.94rem; }

    @media (max-width: 640px) {
        .block-container { padding-left: 1rem; padding-right: 1rem; padding-top: 1.4rem; }
        .app-header { gap: 0.85rem; }
        .app-icon { width: 48px; height: 48px; min-width: 48px; border-radius: 15px; }
        .app-icon svg { width: 25px; height: 25px; }
        .app-title { font-size: 1.45rem; }
        .app-subtitle { font-size: 0.88rem; }
        [data-testid="stMetric"] { padding: 0.85rem 1rem; }
        [data-testid="stMetric"] [data-testid="stMetricValue"] { font-size: 1.65rem; }
        [data-testid="stRadio"] div[role="radiogroup"] { flex-wrap: wrap; }
    }
</style>
"""

HEADER_HTML = """
<div class="app-header">
    <div class="app-icon">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"
             stroke-linecap="round" stroke-linejoin="round">
            <path d="M9 11l3 3L22 4"></path>
            <path d="M21 12v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11"></path>
        </svg>
    </div>
    <div>
        <h1 class="app-title">Student Task Manager</h1>
        <p class="app-subtitle">Plan your study work, track progress, and keep every task saved locally.</p>
    </div>
</div>
"""

EMPTY_STATE_ICON = """
<svg width="42" height="42" viewBox="0 0 24 24" fill="none" stroke="currentColor"
     stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
    <rect x="3" y="4" width="18" height="16" rx="3"></rect>
    <path d="M8 2v4M16 2v4M3 10h18"></path>
</svg>
"""


def format_created_at(value: str) -> str:
    """Turn the stored ISO timestamp into a friendly label."""
    try:
        return datetime.fromisoformat(value).strftime("%d %b %Y, %H:%M")
    except (TypeError, ValueError):
        return value


def empty_state(title: str, message: str) -> None:
    st.markdown(
        f'<div class="empty-state">{EMPTY_STATE_ICON}<h3>{escape(title)}</h3>'
        f"<p>{escape(message)}</p></div>",
        unsafe_allow_html=True,
    )


st.markdown(APP_CSS, unsafe_allow_html=True)
st.markdown(HEADER_HTML, unsafe_allow_html=True)

flash = st.session_state.pop("flash", None)
if flash:
    st.success(flash)

manager = TaskManager()

summary_slot = st.container()
input_slot = st.container()

with input_slot:
    with st.form("add_task", clear_on_submit=True):
        title = st.text_input(
            "Task description", placeholder="e.g. Finish math homework"
        )
        submitted = st.form_submit_button("Add task")
    if submitted:
        if title.strip():
            try:
                manager.add_task(title)
                st.success("Task added.")
            except TaskStorageError as exc:
                st.error(str(exc))
        else:
            st.error("Please enter a task description.")

try:
    tasks = manager.list_tasks()
    pending, completed = manager.counts()
except TaskStorageError as exc:
    st.error(str(exc))
    st.stop()

total = pending + completed
percentage = round(completed / total * 100) if total else 0

with summary_slot:
    total_col, pending_col, completed_col = st.columns(3)
    total_col.metric("Total tasks", total)
    pending_col.metric("Pending tasks", pending)
    completed_col.metric("Completed tasks", completed)

    st.progress(percentage / 100)
    st.markdown(
        f'<div class="progress-label">{percentage}% complete &middot; '
        f"{completed} of {total} tasks finished</div>",
        unsafe_allow_html=True,
    )

st.subheader("Tasks")

selected = st.radio(
    "Filter", ["All", "Pending", "Completed"], horizontal=True, label_visibility="collapsed"
)

if selected == "Pending":
    visible_tasks = [task for task in tasks if not task.get("completed")]
elif selected == "Completed":
    visible_tasks = [task for task in tasks if task.get("completed")]
else:
    visible_tasks = tasks

if not tasks:
    empty_state("No tasks yet", "Add your first task above to get started.")
elif not visible_tasks:
    empty_state(
        f"No {selected.lower()} tasks",
        "Switch the filter to see the rest of your tasks.",
    )
else:
    for task in visible_tasks:
        done = bool(task.get("completed"))
        with st.container(border=True):
            title_col, complete_col, delete_col = st.columns([5, 1, 1])
            with title_col:
                badge_class = "badge-completed" if done else "badge-pending"
                badge_label = "Completed" if done else "Pending"
                st.markdown(
                    f'<div class="task-title{" done" if done else ""}">'
                    f'{escape(task["title"])}</div>'
                    f'<span class="badge {badge_class}">{badge_label}</span>'
                    f'<span class="task-time">Added '
                    f'{escape(format_created_at(task.get("created_at", "")))}</span>',
                    unsafe_allow_html=True,
                )
            with complete_col:
                if not done and st.button(
                    "Complete", key=f"complete_{task['id']}", type="primary"
                ):
                    try:
                        manager.complete_task(task["id"])
                    except TaskStorageError as exc:
                        st.error(str(exc))
                    else:
                        st.session_state["flash"] = "Task completed."
                        st.rerun()
            with delete_col:
                if st.button("Delete", key=f"delete_{task['id']}"):
                    try:
                        manager.delete_task(task["id"])
                    except TaskStorageError as exc:
                        st.error(str(exc))
                    else:
                        st.session_state["flash"] = "Task deleted."
                        st.rerun()
