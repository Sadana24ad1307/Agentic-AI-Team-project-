"""Tests for the JSON-backed TaskManager."""

import json

import pytest

import task_manager
from task_manager import TaskManager, TaskStorageError


@pytest.fixture
def manager(tmp_path):
    """Return a manager backed by an isolated temporary data file."""
    return TaskManager(tmp_path / "tasks.json")


def test_add_task_trims_title_and_persists_new_task(manager):
    task = manager.add_task("  Finish math homework  ")

    assert task["title"] == "Finish math homework"
    assert task["completed"] is False
    assert task["id"]
    assert task["created_at"]

    saved = json.loads(manager.data_file.read_text(encoding="utf-8"))
    assert saved == [task]
    assert manager.list_tasks() == [task]


def test_add_task_generates_unique_ids(manager):
    first = manager.add_task("Read chapter one")
    second = manager.add_task("Read chapter two")

    assert first["id"] != second["id"]


@pytest.mark.parametrize("title", ["", "   ", "\t\n"])
def test_add_task_rejects_blank_titles_without_writing_data(manager, title):
    with pytest.raises(ValueError, match="Task title cannot be empty"):
        manager.add_task(title)

    assert not manager.data_file.exists()
    assert manager.list_tasks() == []


def test_tasks_persist_across_manager_instances(tmp_path):
    data_file = tmp_path / "tasks.json"

    created = TaskManager(data_file).add_task("Submit lab report")

    assert TaskManager(data_file).list_tasks() == [created]


def test_complete_task_marks_task_completed_and_persists(manager):
    task = manager.add_task("Prepare presentation")

    assert manager.complete_task(task["id"]) is True
    assert manager.list_tasks()[0]["completed"] is True
    assert manager.counts() == (0, 1)


def test_complete_task_returns_false_for_unknown_id(manager):
    manager.add_task("Existing task")

    assert manager.complete_task("missing-id") is False
    assert manager.counts() == (1, 0)


def test_delete_task_removes_task_and_persists(manager):
    task = manager.add_task("Task to remove")

    assert manager.delete_task(task["id"]) is True
    assert manager.list_tasks() == []
    assert json.loads(manager.data_file.read_text(encoding="utf-8")) == []


def test_delete_task_returns_false_for_unknown_id(manager):
    task = manager.add_task("Keep this task")

    assert manager.delete_task("missing-id") is False
    assert manager.list_tasks() == [task]


def test_counts_reports_pending_and_completed_tasks(manager):
    pending = manager.add_task("Pending task")
    completed = manager.add_task("Completed task")
    manager.complete_task(completed["id"])

    assert manager.counts() == (1, 1)
    assert manager.list_tasks()[0]["id"] == pending["id"]


def test_missing_data_file_is_treated_as_an_empty_task_list(tmp_path):
    manager = TaskManager(tmp_path / "not-created-yet.json")

    assert manager.list_tasks() == []
    assert manager.counts() == (0, 0)


@pytest.mark.parametrize("contents", ["{not valid json", '{"tasks": []}', "null"])
def test_invalid_stored_data_is_treated_as_an_empty_task_list(tmp_path, contents):
    data_file = tmp_path / "tasks.json"
    data_file.write_text(contents, encoding="utf-8")
    manager = TaskManager(data_file)

    assert manager.list_tasks() == []
    assert manager.counts() == (0, 0)


def test_saving_leaves_no_temporary_file_behind(manager):
    manager.add_task("Atomic write")

    temp_file = manager.data_file.with_name(f"{manager.data_file.name}.tmp")
    assert not temp_file.exists()
    assert json.loads(manager.data_file.read_text(encoding="utf-8"))[0]["title"] == "Atomic write"


def test_unreadable_data_file_is_backed_up_before_starting_empty(tmp_path):
    data_file = tmp_path / "tasks.json"
    data_file.write_text("{not valid json", encoding="utf-8")
    manager = TaskManager(data_file)

    assert manager.list_tasks() == []

    backups = list(tmp_path.glob("tasks.json.corrupt-*"))
    assert len(backups) == 1
    assert backups[0].read_text(encoding="utf-8") == "{not valid json"


def test_read_failures_are_reported_as_storage_errors(tmp_path):
    data_file = tmp_path / "tasks.json"
    data_file.mkdir()
    manager = TaskManager(data_file)

    with pytest.raises(TaskStorageError):
        manager.list_tasks()


def test_save_failures_are_reported_as_storage_errors(manager, monkeypatch):
    def broken_replace(source, target):
        raise OSError("disk is full")

    monkeypatch.setattr(task_manager.os, "replace", broken_replace)

    with pytest.raises(TaskStorageError):
        manager.add_task("Never saved")

    assert not manager.data_file.with_name(f"{manager.data_file.name}.tmp").exists()
    assert manager.list_tasks() == []
