"""Airborne main control window."""

from __future__ import annotations

import json
from pathlib import Path

from airborne_shell.controller import ShellController
from airborne_shell.task import plain_words
from airborne_shell.viewmodel import plan_rows, protected_banner, state_pill, usage_bars


def _asset_path(name: str) -> Path:
    """Find a theme file in the repo or in a portable build."""

    import sys

    roots = [Path(__file__).resolve().parents[2] / "assets"]
    frozen = getattr(sys, "_MEIPASS", "")
    if frozen:
        roots.insert(0, Path(frozen) / "assets")
    for root in roots:
        candidate = root / name
        if candidate.exists():
            return candidate
    return roots[0] / name


def theme_colours(dark: bool) -> dict[str, str]:
    """Load light or dark colours from assets/theme.json."""

    path = _asset_path("theme.json")
    data = json.loads(path.read_text(encoding="utf-8"))
    palette = data["dark" if dark else "light"]
    palette["red"] = data["error"]["red"]
    palette["amber"] = data["error"]["amber"]
    return palette


def _system_dark() -> bool:
    try:
        from PySide6.QtCore import Qt
        from PySide6.QtWidgets import QApplication

        app = QApplication.instance()
        if app is None:
            return False
        scheme = app.styleHints().colorScheme()
        return scheme == Qt.ColorScheme.Dark
    except Exception:
        return False


def build_window(controller: ShellController):
    """Create the main window. Caller must have a QApplication."""

    from PySide6.QtGui import QFont, QKeySequence, QShortcut
    from PySide6.QtWidgets import (
        QApplication,
        QButtonGroup,
        QDialog,
        QHBoxLayout,
        QLabel,
        QLineEdit,
        QListWidget,
        QListWidgetItem,
        QMessageBox,
        QProgressBar,
        QPushButton,
        QVBoxLayout,
        QWidget,
    )

    colours = theme_colours(dark=_system_dark())
    window = QWidget()
    window.setWindowTitle("Airborne")
    window.resize(560, 780)
    window.setFont(QFont("Segoe UI", 10))
    window.setStyleSheet(
        f"QWidget {{ background: {colours['background']}; color: {colours['text']}; }}"
        "QPushButton { background: "
        f"{colours['primary']}; color: white; border-radius: 8px; padding: 8px; }}"
        "QLineEdit, QListWidget { background: "
        f"{colours['surface']}; border-radius: 8px; padding: 6px; }}"
    )
    root = QVBoxLayout(window)
    root.setSpacing(8)

    header = QHBoxLayout()
    mark = QLabel("●")
    mark.setStyleSheet(f"color: {colours['primary']}; font-size: 18px;")
    title = QLabel("Airborne")
    pill = QLabel("Idle")
    pill.setObjectName("statePill")
    header.addWidget(mark)
    header.addWidget(title)
    header.addStretch()
    header.addWidget(pill)
    root.addLayout(header)

    banner = QLabel("")
    banner.setObjectName("protectedBanner")
    banner.setVisible(False)
    root.addWidget(banner)

    error = QLabel("")
    error.setObjectName("friendlyError")
    error.setWordWrap(True)
    error.setVisible(False)
    root.addWidget(error)

    buttons = QHBoxLayout()
    start = QPushButton("Start task")
    pause = QPushButton("Pause")
    stop = QPushButton("Stop")
    stop.setStyleSheet(
        f"background: {colours['red']}; color: white; border-radius: 8px; padding: 8px;"
    )
    buttons.addWidget(start)
    buttons.addWidget(pause)
    buttons.addWidget(stop)
    root.addLayout(buttons)

    modes = QHBoxLayout()
    mode_group = QButtonGroup(window)
    mode_buttons = {}
    for name, label in (
        ("dry-run", "Dry-run"),
        ("guide", "Guide"),
        ("drive", "Drive"),
        ("background", "Background"),
    ):
        button = QPushButton(label)
        button.setCheckable(True)
        mode_group.addButton(button)
        modes.addWidget(button)
        mode_buttons[name] = button
    mode_buttons["dry-run"].setChecked(True)
    root.addLayout(modes)

    task_row = QHBoxLayout()
    task = QLineEdit()
    task.setPlaceholderText("Ask Keshav to do something")
    mic = QPushButton("Mic")
    task_row.addWidget(task)
    task_row.addWidget(mic)
    root.addLayout(task_row)
    transcript = QLabel("")
    transcript.setObjectName("transcript")
    root.addWidget(transcript)

    plan = QListWidget()
    plan.setObjectName("planPanel")
    root.addWidget(plan)

    usage = QLabel("Requests this task: 0")
    usage.setObjectName("usageCard")
    root.addWidget(usage)
    bars_box = QVBoxLayout()
    root.addLayout(bars_box)
    bars: dict[str, QProgressBar] = {}

    activity = QListWidget()
    activity.setObjectName("activityLog")
    root.addWidget(activity)
    copy_row = QHBoxLayout()
    copy = QPushButton("Copy")
    replay = QPushButton("Full replay")
    remember = QPushButton("Remember skill")
    copy_row.addWidget(copy)
    copy_row.addWidget(replay)
    copy_row.addWidget(remember)
    root.addLayout(copy_row)

    footer = QHBoxLayout()
    footer_buttons = {}
    for name in ("Settings", "Skills", "Logs", "Setup", "Help"):
        button = QPushButton(name)
        footer.addWidget(button)
        footer_buttons[name] = button
    root.addLayout(footer)

    def ask_approval(command: str) -> bool:
        dialog = QDialog(window)
        dialog.setWindowTitle("Airborne wants to:")
        box = QVBoxLayout(dialog)
        app_name = controller.runtime.last_window_title or "this window"
        box.addWidget(QLabel(f"{plain_words(command)} in {app_name}"))
        row = QHBoxLayout()
        allow = QPushButton("Allow once")
        deny = QPushButton("Deny")
        row.addWidget(allow)
        row.addWidget(deny)
        box.addLayout(row)
        choice = {"ok": False}

        def accept() -> None:
            choice["ok"] = True
            dialog.accept()

        allow.clicked.connect(accept)
        deny.clicked.connect(dialog.reject)
        dialog.exec()
        return choice["ok"]

    def refresh() -> None:
        label, colour = state_pill(
            "paused" if controller.runtime.pause.paused else controller.runtime.state
        )
        pill.setText(label)
        pill.setStyleSheet(
            f"background: {colour}; color: white; border-radius: 8px; padding: 4px 8px;"
        )
        pause.setText("Resume" if controller.runtime.pause.paused else "Pause")
        current = controller.runtime.executor.mode
        for name, button in mode_buttons.items():
            button.setChecked(name == current)
        transcript.setText(controller.last_transcript)
        plan.clear()
        for row in plan_rows(controller.last_run.steps):
            item = QListWidgetItem(f"{row.status}  {row.text}  [{row.badge}]")
            plan.addItem(item)
            if row.badge == "Needs approval" and row.status == "waiting":
                holder = QWidget()
                line = QHBoxLayout(holder)
                line.setContentsMargins(0, 0, 0, 0)
                allow = QPushButton("Allow once")
                deny = QPushButton("Deny")
                allow.clicked.connect(lambda: (controller.approve(), refresh()))
                deny.clicked.connect(lambda: (controller.deny(), refresh()))
                line.addWidget(QLabel(f"{row.text}  [{row.badge}]"))
                line.addWidget(allow)
                line.addWidget(deny)
                plan.setItemWidget(item, holder)
        text = protected_banner(controller.runtime.last_window_title)
        banner.setText(text)
        banner.setVisible(bool(text))
        if controller.last_error:
            error.setText(f"{controller.last_error} {controller.last_fix}")
            error.setVisible(True)
        else:
            error.setVisible(False)
        activity.clear()
        for event in controller.events[-50:]:
            activity.addItem(event)
        usage.setText(
            f"Requests this task: {controller.requests_used} · Mode: {current}"
        )
        _refresh_bars()

    def _refresh_bars() -> None:
        from brain.providers.quota import QuotaBook
        from brain.runtime import load_runtime_config

        config = load_runtime_config()
        limits = config.quota_limits or {
            "gemini": (10, 500),
            "groq": (30, 1000),
            "openrouter": (20, 50),
            "cloudflare": (10, 40),
        }
        names = config.free_providers or ()
        book = QuotaBook(limits=limits)
        used = {}
        for name in names:
            snap = book.remaining(name)
            minute_cap = max(1, int(limits.get(name, (10, 100))[0] * 0.9))
            day_cap = max(1, int(limits.get(name, (10, 100))[1] * 0.9))
            used[name] = (minute_cap - snap.minute_left, day_cap - snap.day_left)
        shown = {name: limits[name] for name in names if name in limits}
        for bar in usage_bars(shown, used):
            widget = bars.get(bar.provider)
            if widget is None:
                widget = QProgressBar()
                widget.setObjectName(f"usage-{bar.provider}")
                bars_box.addWidget(QLabel(bar.provider))
                bars_box.addWidget(widget)
                bars[bar.provider] = widget
            widget.setMaximum(bar.day_cap)
            widget.setValue(min(bar.day_used, bar.day_cap))
            widget.setFormat(f"{bar.provider} {bar.minute_used}/{bar.minute_cap} per min")

    def start_task() -> None:
        text = task.text().strip()
        if not text:
            return
        controller.start_task(text)
        pending = controller.runtime.pending_confirm
        if pending:
            if ask_approval(pending):
                controller.approve()
            else:
                controller.deny()
        refresh()

    def choose_mode(mode: str) -> None:
        needs_notice = controller.set_mode(mode)
        if needs_notice:
            QMessageBox.information(
                window,
                "Drive mode",
                "Airborne will act on your screen. Confirm steps still wait for you.",
            )
            controller.accept_drive_notice()
        refresh()

    def open_help() -> None:
        QMessageBox.information(
            window,
            "Help",
            "Hold Ctrl+Space to talk. Ctrl+Alt+P pauses. Esc twice stops. "
            "Dry-run plans only. Guide points. Drive acts after you confirm.",
        )

    def remember_skill() -> None:
        name = task.text().strip() or "last task"
        controller.remember(name)
        refresh()

    start.clicked.connect(start_task)
    task.returnPressed.connect(start_task)
    pause.clicked.connect(lambda: (controller.toggle_pause(), refresh()))
    stop.clicked.connect(lambda: (controller.stop_task(), refresh()))
    for name, button in mode_buttons.items():
        button.clicked.connect(lambda _checked=False, value=name: choose_mode(value))
    copy.clicked.connect(
        lambda: QApplication.clipboard().setText("\n".join(controller.events))
    )
    replay.clicked.connect(_open_replay)
    remember.clicked.connect(remember_skill)
    mic.pressed.connect(controller.talk_start)
    mic.released.connect(lambda: (controller.talk(), refresh()))

    from airborne_shell.settings_ui import open_settings, open_wizard
    from airborne_shell.skills_ui import open_logs, open_skills

    footer_buttons["Settings"].clicked.connect(lambda: open_settings(window))
    footer_buttons["Skills"].clicked.connect(
        lambda: open_skills(window, controller.runtime)
    )
    footer_buttons["Logs"].clicked.connect(lambda: open_logs(window))
    def open_setup() -> None:
        open_wizard(window)
        host = getattr(controller.runtime, "brain_host", None)
        if host is not None:
            host.reload()

    footer_buttons["Setup"].clicked.connect(open_setup)
    footer_buttons["Help"].clicked.connect(open_help)
    QShortcut(QKeySequence("Ctrl+,"), window, activated=lambda: open_settings(window))
    window.refresh = refresh  # type: ignore[attr-defined]
    window.start_task = start_task  # type: ignore[attr-defined]
    window.choose_mode = choose_mode  # type: ignore[attr-defined]
    window.pill = pill  # type: ignore[attr-defined]
    window.plan = plan  # type: ignore[attr-defined]
    window.task_input = task  # type: ignore[attr-defined]
    window.usage_bars = bars  # type: ignore[attr-defined]
    window.usage_model = usage_bars  # type: ignore[attr-defined]
    refresh()
    return window


def _open_replay() -> None:
    from airborne_shell.skills_ui import open_logs

    open_logs()
