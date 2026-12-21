"""Airborne main control window."""

from __future__ import annotations

import json
from pathlib import Path

from airborne_shell.controller import ShellController
from airborne_shell.viewmodel import plan_rows, protected_banner, state_pill, usage_bars


def theme_colours(dark: bool) -> dict[str, str]:
    """Load light or dark colours from assets/theme.json."""

    path = Path(__file__).resolve().parents[2] / "assets" / "theme.json"
    data = json.loads(path.read_text(encoding="utf-8"))
    palette = data["dark" if dark else "light"]
    palette["red"] = data["error"]["red"]
    palette["amber"] = data["error"]["amber"]
    return palette


def build_window(controller: ShellController):
    """Create the main window. Caller must have a QApplication."""

    from PySide6.QtGui import QFont, QKeySequence, QShortcut
    from PySide6.QtWidgets import (
        QButtonGroup,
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

    colours = theme_colours(dark=False)
    window = QWidget()
    window.setWindowTitle("Airborne")
    window.resize(520, 720)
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
    bars: dict[str, QProgressBar] = {}

    activity = QListWidget()
    activity.setObjectName("activityLog")
    root.addWidget(activity)
    copy = QPushButton("Copy")
    root.addWidget(copy)

    footer = QHBoxLayout()
    for name in ("Settings", "Skills", "Logs", "Setup", "Help"):
        footer.addWidget(QPushButton(name))
    root.addLayout(footer)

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
            if row.badge == "Needs approval":
                allow = QPushButton("Allow once")
                deny = QPushButton("Deny")
                allow.clicked.connect(lambda: (controller.approve(), refresh()))
                deny.clicked.connect(lambda: (controller.deny(), refresh()))
        text = protected_banner(controller.runtime.last_window_title)
        banner.setText(text)
        banner.setVisible(bool(text))
        activity.clear()
        for event in controller.events[-50:]:
            activity.addItem(event)
        usage.setText(f"Mode: {current}")
        pending = controller.runtime.pending_confirm
        if pending and not getattr(window, "_asking", False):
            window._asking = True
            answer = QMessageBox.question(
                window,
                "Airborne wants to:",
                f"{pending}\nAllow once?",
            )
            if answer == QMessageBox.StandardButton.Yes:
                controller.approve()
            else:
                controller.deny()
            window._asking = False

    def start_task() -> None:
        text = task.text().strip()
        if text:
            controller.start_task(text)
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

    start.clicked.connect(start_task)
    task.returnPressed.connect(start_task)
    pause.clicked.connect(lambda: (controller.toggle_pause(), refresh()))
    stop.clicked.connect(lambda: (controller.stop_task(), refresh()))
    for name, button in mode_buttons.items():
        button.clicked.connect(lambda _checked=False, value=name: choose_mode(value))
    from PySide6.QtWidgets import QApplication

    copy.clicked.connect(
        lambda: QApplication.clipboard().setText("\n".join(controller.events))
    )
    mic.pressed.connect(lambda: setattr(controller.runtime, "state", "listening"))
    mic.released.connect(lambda: (controller.talk(), refresh()))

    QShortcut(QKeySequence("Ctrl+,"), window, activated=lambda: None)
    window.refresh = refresh  # type: ignore[attr-defined]
    window.pill = pill  # type: ignore[attr-defined]
    window.plan = plan  # type: ignore[attr-defined]
    window.task_input = task  # type: ignore[attr-defined]
    window.usage_bars = bars  # type: ignore[attr-defined]
    window.usage_model = usage_bars  # type: ignore[attr-defined]
    refresh()
    return window
