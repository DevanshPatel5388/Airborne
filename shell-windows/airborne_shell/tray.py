"""Windows tray and Keshav overlay. Imported only on Windows."""

from __future__ import annotations

import threading

from airborne_shell.loop import run_loop
from airborne_shell.runtime import ShellRuntime


def run_tray(runtime: ShellRuntime) -> int:
    """Show a blue tray tooltip, Keshav overlay, and the capture loop."""

    from PySide6.QtCore import Qt
    from PySide6.QtWidgets import (
        QApplication,
        QLabel,
        QMessageBox,
        QSystemTrayIcon,
        QWidget,
    )

    app = QApplication.instance() or QApplication([])
    tray = QSystemTrayIcon()
    tray.setToolTip("Airborne · Keshav")
    tray.setVisible(True)
    from airborne_shell.hotkeys import start_hotkeys

    start_hotkeys(on_pause=runtime.toggle_pause)
    overlay = QWidget()
    overlay.setWindowFlags(Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint | Qt.Tool)
    label = QLabel("Keshav", overlay)
    label.setStyleSheet("color: #E6EEFF; background: #0B1220; padding: 6px;")
    overlay.resize(120, 32)
    overlay.show()

    def ask_confirm() -> None:
        if not runtime.pending_confirm:
            return
        answer = QMessageBox.question(
            overlay,
            "Airborne",
            f"Keshav wants to run:\n{runtime.pending_confirm}\nAllow this?",
        )
        if answer == QMessageBox.StandardButton.Yes:
            runtime.approve()
        else:
            runtime.pending_confirm = None

    worker = threading.Thread(target=run_loop, args=(runtime,), daemon=True)
    worker.start()
    _ = ask_confirm
    return app.exec()
