# Student Task Manager

A simple, modern task manager for students, built with Python and Streamlit. Tasks are stored in a JSON file so they are kept permanently between sessions, and the interface works on both desktop and mobile.

Private repository: <https://github.com/Sadana24ad1307/Student-Task-Manager>

## Features

- Modern dashboard with a blue/purple theme, responsive layout and custom CSS
- Three summary cards: Total, Pending and Completed task counts
- Progress bar showing the task completion percentage
- Add tasks with a description
- View all tasks as cards with status badges and creation time
- Mark tasks as completed
- Delete tasks
- Filter the board by All, Pending or Completed
- Success feedback for every action and a friendly empty state
- Permanent local storage in JSON

## Project structure

```
Student-Task-Manager/
├── app.py             # Streamlit dashboard (UI and custom CSS)
├── task_manager.py    # JSON storage and task operations
├── tests/
│   ├── test_app.py    # Streamlit AppTest UI tests
│   └── test_task_manager.py
├── requirements.txt   # Python dependencies
├── README.md
├── REVIEW_REPORT.md   # Code review findings
├── TEST_REPORT.md     # Test run report
└── .gitignore
```

## Setup

```bash
cd $HOME/Student-Task-Manager
python -m venv .venv
```

Activate the virtual environment:

- macOS / Linux: `source .venv/bin/activate`
- Windows PowerShell: `.venv\Scripts\Activate.ps1`

Install the dependencies:

```bash
pip install -r requirements.txt
```

## Run the app

```bash
streamlit run app.py
```

Then open <http://localhost:8501> in your browser.

## Run the tests

```bash
python -m pytest
```

The UI tests use Streamlit's `AppTest` framework against a temporary data file, so running them never touches your saved tasks.

## Where tasks are stored

Tasks are saved to `$HOME/Student-Task-Manager/tasks.json` (on Windows:
`C:\Users\<you>\Student-Task-Manager\tasks.json`). The file is created the first
time a task is added.

Writes are atomic, so an interrupted save cannot corrupt the file. If the file
is ever unreadable, it is kept as `tasks.json.corrupt-<timestamp>` instead of
being silently discarded.

## Notes

- The app runs locally only. Saved tasks, the virtual environment, logs and
  agent caches are excluded from version control.
- Review is handled by Claude Code and testing by Pi Agent.
