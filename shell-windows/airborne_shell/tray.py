"""Windows tray and Keshav overlay. Imported only on Windows."""

from __future__ import annotations

from airborne_shell.runtime import ShellRuntime


def run_tray(runtime: ShellRuntime) -> int:
    """Show a blue tray tooltip and a simple overlay window."""

    from PySide6.QtCore import Qt
    from PySide6.QtGui import QIcon
    from PySide6.QtWidgets import QApplication, QLabel, QSystemTrayIcon, QWidget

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
    _ = QIcon()
    return app.exec()
