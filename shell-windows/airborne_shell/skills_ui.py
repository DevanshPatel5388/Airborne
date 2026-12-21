"""Skills and logs windows."""

from __future__ import annotations

from brain.logs import search_logs
from brain.privacy.types import AccessibleNode
from brain.skills import delete_skill, list_skills, load_skill, replay_steps


def play_skill(
    name: str,
    nodes: list[AccessibleNode] | None = None,
    runtime: object | None = None,
) -> list[tuple[str, str]]:
    """Replay a skill with zero AI calls. A missing target stops and asks."""

    skill = load_skill(name)
    steps = [str(item) for item in skill["steps"]]
    planned = replay_steps(steps, nodes or [])
    if runtime is not None:
        for line, verdict in planned:
            if verdict == "block":
                break
            result = runtime.act(line, approved=False)
            if result in {"confirm", "block", "paused"} or "could not find" in line:
                break
    return planned


def open_skills(parent=None, runtime: object | None = None) -> None:
    """List, show, play, and delete local skills."""

    from PySide6.QtWidgets import (
        QDialog,
        QHBoxLayout,
        QListWidget,
        QPushButton,
        QTextEdit,
        QVBoxLayout,
    )

    dialog = QDialog(parent)
    dialog.setWindowTitle("Skills")
    layout = QVBoxLayout(dialog)
    listing = QListWidget()
    for name in list_skills():
        listing.addItem(name)
    detail = QTextEdit()
    detail.setReadOnly(True)
    layout.addWidget(listing)
    layout.addWidget(detail)
    row = QHBoxLayout()
    show = QPushButton("Show")
    play = QPushButton("Play")
    delete = QPushButton("Delete")
    row.addWidget(show)
    row.addWidget(play)
    row.addWidget(delete)
    layout.addLayout(row)

    def current() -> str:
        item = listing.currentItem()
        return item.text() if item is not None else ""

    def show_skill() -> None:
        name = current()
        if not name:
            return
        skill = load_skill(name)
        detail.setPlainText("\n".join(str(step) for step in skill["steps"]))

    def play_current() -> None:
        name = current()
        if not name:
            return
        nodes = getattr(runtime, "last_nodes", []) if runtime is not None else []
        planned = play_skill(name, nodes, runtime)
        detail.setPlainText("\n".join(f"{line} [{verdict}]" for line, verdict in planned))

    def delete_current() -> None:
        name = current()
        if not name:
            return
        delete_skill(name)
        listing.clear()
        for item in list_skills():
            listing.addItem(item)
        detail.clear()

    show.clicked.connect(show_skill)
    play.clicked.connect(play_current)
    delete.clicked.connect(delete_current)
    dialog.exec()


def open_logs(parent=None) -> None:
    """Search the replay log and the What was sent log."""

    from PySide6.QtWidgets import QDialog, QLineEdit, QListWidget, QVBoxLayout

    dialog = QDialog(parent)
    dialog.setWindowTitle("Logs")
    layout = QVBoxLayout(dialog)
    query = QLineEdit()
    query.setPlaceholderText("Search replay and What was sent")
    listing = QListWidget()
    layout.addWidget(query)
    layout.addWidget(listing)

    def refresh() -> None:
        listing.clear()
        for line in search_logs(query.text()):
            listing.addItem(line)

    query.textChanged.connect(lambda _text: refresh())
    refresh()
    dialog.exec()
