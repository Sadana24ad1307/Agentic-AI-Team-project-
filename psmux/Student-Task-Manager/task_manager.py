"""JSON-backed task storage for the Student Task Manager."""

import json
import logging
import os
import uuid
from datetime import datetime
from pathlib import Path

logger = logging.getLogger(__name__)

DATA_DIR = Path.home() / "Student-Task-Manager"
DATA_FILE = DATA_DIR / "tasks.json"


class TaskStorageError(RuntimeError):
    """Raised when saved tasks cannot be read or written."""


class TaskManager:
    """Stores tasks as a JSON list so they survive restarts."""

    def __init__(self, data_file: Path = DATA_FILE):
        self.data_file = Path(data_file)
        try:
            self.data_file.parent.mkdir(parents=True, exist_ok=True)
        except OSError as exc:
            logger.error("Could not create task data folder %s", self.data_file.parent, exc_info=True)
            raise TaskStorageError(
                f"Could not create the task data folder: {self.data_file.parent}"
            ) from exc

    def _load(self) -> list[dict]:
        try:
            raw = self.data_file.read_text(encoding="utf-8")
        except FileNotFoundError:
            return []
        except OSError as exc:
            logger.error("Could not read task data file %s", self.data_file, exc_info=True)
            raise TaskStorageError(
                f"Could not read saved tasks from {self.data_file}."
            ) from exc

        try:
            tasks = json.loads(raw)
        except json.JSONDecodeError:
            logger.warning(
                "Task data file %s contains invalid JSON; backing it up and starting empty.",
                self.data_file,
            )
            self._backup_unreadable_file()
            return []

        if not isinstance(tasks, list):
            logger.warning(
                "Task data file %s does not hold a task list; backing it up and starting empty.",
                self.data_file,
            )
            self._backup_unreadable_file()
            return []

        return tasks

    def _backup_unreadable_file(self) -> None:
        """Keep unreadable data around instead of silently dropping it."""
        backup = self.data_file.with_name(
            f"{self.data_file.name}.corrupt-{datetime.now():%Y%m%d-%H%M%S}"
        )
        try:
            os.replace(self.data_file, backup)
            logger.warning("Saved unreadable task data to %s", backup)
        except OSError:
            logger.error(
                "Could not back up unreadable task data file %s", self.data_file, exc_info=True
            )

    def _save(self, tasks: list[dict]) -> None:
        """Write the task list atomically so a crash cannot truncate the file."""
        temp_file = self.data_file.with_name(f"{self.data_file.name}.tmp")
        try:
            with temp_file.open("w", encoding="utf-8") as handle:
                json.dump(tasks, handle, indent=2)
                handle.flush()
                os.fsync(handle.fileno())
            os.replace(temp_file, self.data_file)
        except OSError as exc:
            logger.error("Could not save tasks to %s", self.data_file, exc_info=True)
            try:
                temp_file.unlink(missing_ok=True)
            except OSError:
                logger.error("Could not remove temporary task file %s", temp_file, exc_info=True)
            raise TaskStorageError(f"Could not save tasks to {self.data_file}.") from exc

    def add_task(self, title: str) -> dict:
        title = title.strip()
        if not title:
            raise ValueError("Task title cannot be empty.")
        tasks = self._load()
        task = {
            "id": uuid.uuid4().hex,
            "title": title,
            "completed": False,
            "created_at": datetime.now().isoformat(timespec="seconds"),
        }
        tasks.append(task)
        self._save(tasks)
        return task

    def list_tasks(self) -> list[dict]:
        return self._load()

    def complete_task(self, task_id: str) -> bool:
        tasks = self._load()
        for task in tasks:
            if task["id"] == task_id:
                task["completed"] = True
                self._save(tasks)
                return True
        return False

    def delete_task(self, task_id: str) -> bool:
        tasks = self._load()
        remaining = [task for task in tasks if task["id"] != task_id]
        if len(remaining) == len(tasks):
            return False
        self._save(remaining)
        return True

    def counts(self) -> tuple[int, int]:
        tasks = self._load()
        completed = sum(1 for task in tasks if task.get("completed"))
        return len(tasks) - completed, completed
