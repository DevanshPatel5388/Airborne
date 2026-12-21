"""Windows tray and Keshav overlay. Imported only on Windows."""

from __future__ import annotations

import threading

from airborne_shell.consent import grant_consent, has_consent
from airborne_shell.loop import handle_user_text, run_loop
from airborne_shell.runtime import ShellRuntime


def _request_cap_line() -> str:
    from brain.runtime import load_runtime_config

    config = load_runtime_config()
    return f"task requests: max {config.max_requests_per_task}"


def _quota_lines() -> list[str]:
    from brain.providers.quota import QuotaBook
    from brain.runtime import load_runtime_config

    config = load_runtime_config()
    book = QuotaBook(limits=config.quota_limits)
    names = config.free_providers or ("gemini", "groq", "openrouter", "cloudflare")
    lines = []
    for name in names:
        snap = book.remaining(name)
        lines.append(f"{name} quota: {snap.minute_left}/min, {snap.day_left}/day")
    return lines


def run_tray(runtime: ShellRuntime) -> int:
    """Show a blue tray tooltip, Keshav overlay, and the capture loop."""

    from brain.settings import contact_info_enabled, set_cloud_speech, set_redact_contact_info
    from PySide6.QtCore import Qt, QTimer
    from PySide6.QtWidgets import (
        QApplication,
        QCheckBox,
        QDialog,
        QDialogButtonBox,
        QHBoxLayout,
        QLabel,
        QLineEdit,
        QMenu,
        QMessageBox,
        QPushButton,
        QSystemTrayIcon,
        QVBoxLayout,
        QWidget,
    )

    app = QApplication.instance() or QApplication([])
    if runtime.live and not has_consent():
        accepted = QMessageBox.question(
            None,
            "Airborne",
            "Airborne will capture this screen and send redacted frames only to "
            "the one AI provider you chose. Continue?",
        )
        if accepted != QMessageBox.StandardButton.Yes:
            return 1
        grant_consent()

    tray = QSystemTrayIcon()
    tray.setToolTip("Airborne · Keshav")
    tray.setVisible(True)
    menu = QMenu()
    menu.addAction("Pause", runtime.toggle_pause)
    menu.addAction("Live talk", lambda: runtime.set_live_talk(not runtime.live_talk))
    menu.addAction("Settings", lambda: _open_settings(overlay))
    for line in _quota_lines():
        menu.addAction(line)
    menu.addAction(_request_cap_line())
    for mode in ("dry-run", "background", "drive", "guide"):
        menu.addAction(mode, lambda checked=False, value=mode: runtime.set_mode(value))
    menu.addAction("Quit", app.quit)
    tray.setContextMenu(menu)

    overlay = QWidget()
    overlay.setWindowFlags(Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint | Qt.Tool)
    layout = QHBoxLayout(overlay)
    label = QLabel("Keshav", overlay)
    label.setStyleSheet("color: #E6EEFF; background: #0B1220; padding: 6px;")
    ask = QLineEdit(overlay)
    ask.setPlaceholderText("Ask Keshav")
    send = QPushButton("Go", overlay)
    layout.addWidget(label)
    layout.addWidget(ask)
    layout.addWidget(send)
    overlay.resize(360, 40)
    overlay.show()

    def submit() -> None:
        text = ask.text().strip()
        if not text:
            return
        from airborne_shell.loop import _connect

        handle_user_text(runtime, text, _connect())
        ask.clear()
        refresh()

    def refresh() -> None:
        badge = runtime.pause.badge()
        label.setText(badge or runtime.hover())
        tray.setToolTip(badge or "Airborne · Keshav")
        if runtime.pending_confirm:
            answer = QMessageBox.question(
                overlay,
                "Airborne",
                f"Keshav wants to run:\n{runtime.pending_confirm}\nAllow this?",
            )
            if answer == QMessageBox.StandardButton.Yes:
                runtime.approve()
            else:
                runtime.pending_confirm = None

    send.clicked.connect(submit)
    ask.returnPressed.connect(submit)

    def _open_settings(parent: QWidget) -> None:
        from brain.skills import list_skills
        from PySide6.QtWidgets import QListWidget, QTabWidget

        dialog = QDialog(parent)
        dialog.setWindowTitle("Airborne settings")
        box = QVBoxLayout(dialog)
        tabs = QTabWidget(dialog)
        privacy = QWidget(dialog)
        privacy_box = QVBoxLayout(privacy)
        contact = QCheckBox("Redact email addresses and phone numbers", privacy)
        contact.setChecked(contact_info_enabled())
        privacy_box.addWidget(contact)
        cloud = QCheckBox(
            "Optional free cloud speech-to-text (off by default)",
            privacy,
        )
        from brain.runtime import load_runtime_config

        cloud.setChecked(load_runtime_config().cloud_speech)
        privacy_box.addWidget(cloud)
        skills = QListWidget(dialog)
        for name in list_skills():
            skills.addItem(name)
        tabs.addTab(privacy, "Privacy")
        tabs.addTab(skills, "Skills")
        box.addWidget(tabs)
        buttons = QDialogButtonBox(QDialogButtonBox.StandardButton.Save, dialog)
        buttons.accepted.connect(dialog.accept)
        box.addWidget(buttons)
        if dialog.exec() == QDialog.DialogCode.Accepted:
            set_redact_contact_info(contact.isChecked())
            set_cloud_speech(cloud.isChecked())

    from airborne_shell.hotkeys import start_hotkeys

    talk_started = {"on": False}

    def talk_start() -> None:
        talk_started["on"] = True
        runtime.state = "listening"

    def talk_end() -> None:
        if not talk_started["on"]:
            return
        talk_started["on"] = False
        runtime.state = "thinking"
        from airborne_shell.loop import _connect, send_talk
        from airborne_shell.voice import record_seconds

        send_talk(runtime, record_seconds(2.5), _connect())

    listener = start_hotkeys(
        on_pause=runtime.toggle_pause,
        on_talk_start=talk_start,
        on_talk_end=talk_end,
        on_esc=runtime.esc,
        on_private=runtime.toggle_private_mode,
    )
    if listener is None:
        tray.showMessage(
            "Airborne",
            "Hotkeys failed: pause, push-to-talk, Private mode, Esc-twice. "
            "Tray Pause still works.",
        )

    from airborne_shell.companion import CompanionMotion

    motion = CompanionMotion()
    send.clicked.connect(motion.click)
    overlay.mousePressEvent = lambda _event: motion.click()

    def follow() -> None:
        from PySide6.QtGui import QCursor

        point = QCursor.pos()
        motion.state = "paused" if runtime.pause.paused else runtime.state
        if runtime.quota_used_up:
            motion.state = "quota"
            motion.say("Free quota used up for now")
        x, y = motion.step(point.x() + 18, point.y() + 18)
        overlay.move(x, y)
        label.setStyleSheet(
            f"color: #E6EEFF; background: {motion.colour()}; padding: 6px;"
        )
        if motion.bubble:
            label.setText(motion.bubble)
        if motion.ripple:
            label.setStyleSheet(
                "color: #E6EEFF; background: #38BDF8; padding: 8px; border: 2px solid #E6EEFF;"
            )

    timer = QTimer()
    timer.timeout.connect(refresh)
    timer.start(400)
    motion_timer = QTimer()
    motion_timer.timeout.connect(follow)
    motion_timer.start(16)

    worker = threading.Thread(target=run_loop, args=(runtime,), daemon=True)
    worker.start()
    return app.exec()
