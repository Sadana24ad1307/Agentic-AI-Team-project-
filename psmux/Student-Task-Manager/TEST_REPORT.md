# Student Task Manager — Test Report

**Test date:** 2026-12-10
**Environment:** Windows, Python 3.12.10, pytest 9.2.0, Streamlit 1.68.0
**Test command:** `.venv/Scripts/python.exe -m pytest -v`

## Final result

```text
============================= test session starts =============================
platform win32 -- Python 3.12.10 -- pytest-9.2.0 -- pluggy-1.7.0
collected 24 items

tests/test_app.py::test_empty_task_description_is_rejected PASSED        [  4%]
tests/test_app.py::test_dashboard_starts_with_zeroed_cards_and_an_empty_state PASSED [  8%]
tests/test_app.py::test_add_complete_and_delete_a_task PASSED            [ 12%]
tests/test_app.py::test_filters_show_only_the_tasks_of_the_selected_status PASSED [ 16%]
tests/test_app.py::test_progress_bar_reports_the_completion_percentage PASSED [ 20%]
tests/test_task_manager.py::test_add_task_trims_title_and_persists_new_task PASSED [ 25%]
tests/test_task_manager.py::test_add_task_generates_unique_ids PASSED     [ 29%]
tests/test_task_manager.py::test_add_task_rejects_blank_titles_without_writing_data[] PASSED [ 33%]
tests/test_task_manager.py::test_add_task_rejects_blank_titles_without_writing_data[   ] PASSED [ 37%]
tests/test_task_manager.py::test_add_task_rejects_blank_titles_without_writing_data[\t\n] PASSED [ 41%]
tests/test_task_manager.py::test_tasks_persist_across_manager_instances PASSED [ 45%]
tests/test_task_manager.py::test_complete_task_marks_task_completed_and_persists PASSED [ 50%]
tests/test_task_manager.py::test_complete_task_returns_false_for_unknown_id PASSED [ 54%]
tests/test_task_manager.py::test_delete_task_removes_task_and_persists PASSED [ 58%]
tests/test_task_manager.py::test_delete_task_returns_false_for_unknown_id PASSED [ 62%]
tests/test_task_manager.py::test_counts_reports_pending_and_completed_tasks PASSED [ 66%]
tests/test_task_manager.py::test_missing_data_file_is_treated_as_an_empty_task_list PASSED [ 70%]
tests/test_task_manager.py::test_invalid_stored_data_is_treated_as_an_empty_task_list[{not valid json] PASSED [ 75%]
tests/test_task_manager.py::test_invalid_stored_data_is_treated_as_an_empty_task_list[{"tasks": []}] PASSED [ 79%]
tests/test_task_manager.py::test_invalid_stored_data_is_treated_as_an_empty_task_list[null] PASSED [ 83%]
tests/test_task_manager.py::test_saving_leaves_no_temporary_file_behind PASSED [ 87%]
tests/test_task_manager.py::test_unreadable_data_file_is_backed_up_before_starting_empty PASSED [ 91%]
tests/test_task_manager.py::test_read_failures_are_reported_as_storage_errors PASSED [ 95%]
tests/test_task_manager.py::test_save_failures_are_reported_as_storage_errors PASSED [100%]

============================= 24 passed in 13.82s ==============================
```

**Summary:** 24 passed, 0 failed, 0 skipped, 0 errors.

## Test coverage

### TaskManager (`tests/test_task_manager.py`)

- Task creation, title trimming, UUID uniqueness, timestamps, and JSON persistence
- Rejection of empty and whitespace-only task titles without creating data
- Persistence across separate manager instances
- Completing an existing task and handling an unknown task ID
- Deleting an existing task and handling an unknown task ID
- Accurate pending/completed counts
- Missing, malformed, and non-list JSON data handled as an empty task list
- Atomic saves: no temporary file is left behind after a write
- Unreadable data files are backed up as `tasks.json.corrupt-<timestamp>`
- Read and write failures surface as `TaskStorageError` instead of a raw traceback

### Streamlit application (`tests/test_app.py`)

- Empty task descriptions produce the expected validation error
- The dashboard starts with zeroed Total/Pending/Completed cards and an empty state
- Adding a task updates the cards and confirms with a success message
- Completing a task moves it to Completed and updates the cards
- Deleting a task removes it from the board
- The All/Pending/Completed filter shows only the matching tasks
- The progress bar reports the completion percentage

The UI tests use Streamlit's `AppTest` framework against a temporary JSON file, so they never alter the user's persistent task data.

## Review findings addressed

`REVIEW_REPORT.md` listed three actionable storage findings. All three are fixed and covered by the tests above: writes are now atomic (temp file + `os.replace`), unreadable data is logged and backed up instead of being silently dropped, and I/O errors are reported as `TaskStorageError`, which the dashboard renders as a friendly message.
