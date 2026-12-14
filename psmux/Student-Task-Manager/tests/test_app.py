"""End-to-end tests for the Streamlit interface using Streamlit's AppTest."""

from pathlib import Path

import pytest
from streamlit.testing.v1 import AppTest

import task_manager


@pytest.fixture
def app_test(tmp_path, monkeypatch):
    """Run the app against an isolated temporary task data file."""
    data_file = tmp_path / "tasks.json"
    original_manager = task_manager.TaskManager

    def isolated_manager(*args, **kwargs):
        return original_manager(data_file)

    monkeypatch.setattr(task_manager, "TaskManager", isolated_manager)
    application = AppTest.from_file(
        str(Path(__file__).parents[1] / "app.py"), default_timeout=10
    ).run()
    assert not application.exception
    return application


def visible_text(application: AppTest) -> str:
    """Collect every piece of text the page shows."""
    chunks = []
    for name in ("markdown", "text", "info", "success", "error", "warning", "html"):
        for element in getattr(application, name, []):
            value = getattr(element, "value", "")
            if isinstance(value, str):
                chunks.append(value)
    return "\n".join(chunks)


def metric_map(application: AppTest) -> dict[str, str]:
    return {metric.label: metric.value for metric in application.metric}


def add_task(application: AppTest, title: str) -> None:
    application.text_input[0].input(title)
    application.form_submit_button[0].click().run()
    assert not application.exception


def click_button(application: AppTest, label: str) -> None:
    button = next(item for item in application.button if item.label == label)
    button.click().run()
    assert not application.exception


def test_empty_task_description_is_rejected(app_test):
    app_test.text_input[0].input("   ")
    app_test.form_submit_button[0].click().run()

    assert not app_test.exception
    assert app_test.error
    assert "Please enter a task description." in app_test.error[0].value
    assert metric_map(app_test)["Total tasks"] == "0"


def test_dashboard_starts_with_zeroed_cards_and_an_empty_state(app_test):
    cards = metric_map(app_test)

    assert cards["Total tasks"] == "0"
    assert cards["Pending tasks"] == "0"
    assert cards["Completed tasks"] == "0"
    text = visible_text(app_test).lower()
    assert app_test.info or "no task" in text or "empty" in text or "nothing" in text


def test_add_complete_and_delete_a_task(app_test):
    add_task(app_test, "Finish calculus assignment")

    assert metric_map(app_test)["Total tasks"] == "1"
    assert metric_map(app_test)["Pending tasks"] == "1"
    assert app_test.success and app_test.success[0].value == "Task added."
    assert "Finish calculus assignment" in visible_text(app_test)

    click_button(app_test, "Complete")

    assert metric_map(app_test)["Pending tasks"] == "0"
    assert metric_map(app_test)["Completed tasks"] == "1"
    assert app_test.success and app_test.success[0].value == "Task completed."

    click_button(app_test, "Delete")

    assert metric_map(app_test)["Total tasks"] == "0"
    assert app_test.success and app_test.success[0].value == "Task deleted."
    assert "Finish calculus assignment" not in visible_text(app_test)


def test_filters_show_only_the_tasks_of_the_selected_status(app_test):
    add_task(app_test, "Start the lab report")
    click_button(app_test, "Complete")
    add_task(app_test, "Finish the lab report")

    app_test.radio[0].set_value("Pending").run()
    assert not app_test.exception
    text = visible_text(app_test)
    assert "Start the lab report" not in text
    assert "Finish the lab report" in text

    app_test.radio[0].set_value("Completed").run()
    assert not app_test.exception
    text = visible_text(app_test)
    assert "Start the lab report" in text
    assert "Finish the lab report" not in text

    app_test.radio[0].set_value("All").run()
    assert not app_test.exception
    text = visible_text(app_test)
    assert "Start the lab report" in text
    assert "Finish the lab report" in text


def test_progress_bar_reports_the_completion_percentage(app_test):
    add_task(app_test, "Read chapter one")
    add_task(app_test, "Read chapter two")
    click_button(app_test, "Complete")

    assert "50%" in visible_text(app_test)
