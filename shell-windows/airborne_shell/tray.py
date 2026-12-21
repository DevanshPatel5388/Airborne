"""Windows tray, main window, and click-through Keshav overlay."""

from __future__ import annotations

import threading

from airborne_shell.consent import grant_consent, has_consent
from airborne_shell.controller import ShellController
from airborne_shell.loop import run_loop
from airborne_shell.runtime import ShellRuntime
from airborne_shell.window import build_window


def run_tray(runtime: ShellRuntime, *, smoke_ms: int = 0) -> int:
    """Show the main window, tray icon, and Keshav overlay."""

    from PySide6.QtCore import Qt, QTimer
    from PySide6.QtWidgets import (
        QApplication,
        QHBoxLayout,
        QLabel,
        QMenu,
        QMessageBox,
        QSystemTrayIcon,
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

    controller = ShellController(runtime)
    window = build_window(controller)
    window.show()
    from brain.settings_store import user_config_path

    if smoke_ms <= 0 and not user_config_path().exists():
        from airborne_shell.settings_ui import open_wizard

        open_wizard(window)
        host = getattr(runtime, "brain_host", None)
        if host is not None:
            host.reload()

    tray = QSystemTrayIcon()
    tray.setToolTip("Airborne · Keshav")
    tray.setVisible(True)
    menu = QMenu()
    def start_from_tray() -> None:
        text = window.task_input.text().strip()
        if text:
            window.start_task()
            window.refresh()
        else:
            window.show()
            window.task_input.setFocus()

    menu.addAction("Start task", start_from_tray)
    menu.addAction("Pause/Resume", lambda: (controller.toggle_pause(), window.refresh()))
    menu.addAction("Stop", lambda: (controller.stop_task(), window.refresh()))
    for mode in ("dry-run", "guide", "drive", "background"):
        menu.addAction(
            mode,
            lambda checked=False, value=mode: window.choose_mode(value),
        )
    from airborne_shell.skills_ui import open_logs, open_skills

    menu.addAction("Open window", window.show)
    menu.addAction("Skills", lambda: open_skills(window, runtime))
    menu.addAction("Logs", lambda: open_logs(window))
    from airborne_shell.settings_ui import open_settings, open_wizard

    menu.addAction("Settings", lambda: open_settings(window))
    def open_setup() -> None:
        open_wizard(window)
        host = getattr(runtime, "brain_host", None)
        if host is not None:
            host.reload()

    menu.addAction("Getting started", open_setup)
    menu.addAction("Quit", app.quit)
    tray.setContextMenu(menu)

    overlay = QWidget()
    overlay.setWindowFlags(
        Qt.FramelessWindowHint
        | Qt.WindowStaysOnTopHint
        | Qt.Tool
        | Qt.WindowTransparentForInput
    )
    overlay.setAttribute(Qt.WA_TransparentForMouseEvents, True)
    layout = QHBoxLayout(overlay)
    label = QLabel("Keshav", overlay)
    label.setStyleSheet("color: #E6EEFF; background: #2563EB; padding: 6px; border-radius: 8px;")
    layout.addWidget(label)
    overlay.resize(120, 36)
    overlay.show()

    from airborne_shell.hotkeys import start_hotkeys

    talk_started = {"on": False}

    def talk_start() -> None:
        talk_started["on"] = True
        controller.talk_start()
        window.refresh()

    def talk_end() -> None:
        if not talk_started["on"]:
            return
        talk_started["on"] = False
        runtime.state = "thinking"
        controller.talk()
        window.refresh()

    listener = start_hotkeys(
        on_pause=lambda: (controller.toggle_pause(), window.refresh()),
        on_talk_start=talk_start,
        on_talk_end=talk_end,
        on_esc=lambda now: (runtime.esc(now) and controller.stop_task(), window.refresh()),
        on_private=runtime.toggle_private_mode,
    )
    if listener is None:
        from brain.friendly import friendly_error

        message, fix = friendly_error("hotkey")
        controller.last_error = message
        controller.last_fix = fix
        tray.showMessage("Airborne", f"{message} {fix}")
        window.refresh()
    from brain.privacy.ocr import tesseract_available

    if runtime.live and not tesseract_available():
        from brain.friendly import friendly_error

        message, fix = friendly_error("tesseract")
        controller.last_error = message
        controller.last_fix = fix
        window.refresh()

    from airborne_shell.companion import CompanionMotion

    motion = CompanionMotion()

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
            f"color: #E6EEFF; background: {motion.colour()}; padding: 6px; border-radius: 8px;"
        )
        near = abs(point.x() - x) < 48 and abs(point.y() - y) < 48
        if motion.bubble:
            label.setText(motion.bubble)
        elif near:
            label.setText(f"Keshav · {motion.state}")
        else:
            label.setText("")
        if motion.ripple:
            label.setStyleSheet(
                "color: #E6EEFF; background: #38BDF8; padding: 8px; border: 2px solid #E6EEFF;"
            )

    timer = QTimer()
    timer.timeout.connect(window.refresh)
    timer.start(400)
    motion_timer = QTimer()
    motion_timer.timeout.connect(follow)
    motion_timer.start(16)

    worker = threading.Thread(target=run_loop, args=(runtime,), daemon=True)
    worker.start()

    def shutdown() -> None:
        runtime.running = False
        controller.recorder.stop()
        overlay.close()
        window.close()
        tray.hide()
        host = getattr(runtime, "brain_host", None)
        if host is not None:
            host.stop()

    app.aboutToQuit.connect(shutdown)

    import signal

    def _interrupt(_signum: int, _frame: object) -> None:
        app.quit()

    signal.signal(signal.SIGINT, _interrupt)
    signal.signal(signal.SIGTERM, _interrupt)

    original_close = window.closeEvent

    def close_event(event: object) -> None:
        app.quit()
        if original_close is not None:
            original_close(event)

    window.closeEvent = close_event  # type: ignore[method-assign]
    if smoke_ms > 0:
        QTimer.singleShot(smoke_ms, app.quit)
    return app.exec()
