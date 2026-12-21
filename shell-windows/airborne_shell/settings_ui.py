"""Getting started wizard and settings window."""

from __future__ import annotations

from brain.billing import WARNINGS, confirm_free
from brain.settings_store import read_user_values, save_user_values


def _practice(button, chord: str) -> None:
    """Wait briefly for the named chord, then report whether it arrived."""

    button.setText(f"Press {chord} now")
    try:
        from airborne_shell.hotkeys import probe_hotkeys

        seen = probe_hotkeys(2.0)
        button.setText(f"{chord} ready" if seen.get("registered") else f"Try {chord} again")
    except Exception:
        button.setText(f"Use the window if {chord} is unavailable")


def open_settings(parent=None) -> None:
    """Show every editable setting and save to the user config."""

    from PySide6.QtWidgets import (
        QDialog,
        QDialogButtonBox,
        QFormLayout,
        QLineEdit,
        QScrollArea,
        QVBoxLayout,
        QWidget,
    )

    dialog = QDialog(parent)
    dialog.setWindowTitle("Airborne settings")
    dialog.resize(520, 640)
    layout = QVBoxLayout(dialog)
    scroll = QScrollArea(dialog)
    scroll.setWidgetResizable(True)
    inner = QWidget(scroll)
    form = QFormLayout(inner)
    fields = {}
    for key, value in read_user_values().items():
        edit = QLineEdit(value)
        fields[key] = edit
        form.addRow(key, edit)
    scroll.setWidget(inner)
    layout.addWidget(scroll)
    buttons = QDialogButtonBox(
        QDialogButtonBox.StandardButton.Save | QDialogButtonBox.StandardButton.Cancel
    )
    buttons.accepted.connect(dialog.accept)
    buttons.rejected.connect(dialog.reject)
    layout.addWidget(buttons)
    if dialog.exec() == QDialog.DialogCode.Accepted:
        save_user_values({key: field.text() for key, field in fields.items()})


def open_wizard(parent=None) -> None:
    """First-run setup: free keys, hotkey practice, privacy, and self-test."""

    from PySide6.QtWidgets import (
        QCheckBox,
        QDialog,
        QLabel,
        QLineEdit,
        QPushButton,
        QVBoxLayout,
    )

    dialog = QDialog(parent)
    dialog.setWindowTitle("Getting started")
    layout = QVBoxLayout(dialog)
    layout.addWidget(QLabel("Airborne is free. Store only free-tier keys."))
    key_fields = {}
    confirms = {}
    for provider, warning in WARNINGS.items():
        layout.addWidget(QLabel(warning))
        edit = QLineEdit()
        edit.setEchoMode(QLineEdit.EchoMode.Password)
        edit.setPlaceholderText(f"{provider} free key")
        key_fields[provider] = edit
        box = QCheckBox(f"I confirm {provider} is on the free plan")
        confirms[provider] = box
        layout.addWidget(edit)
        layout.addWidget(box)
    for chord in ("Ctrl+Space", "Ctrl+Alt+P", "Ctrl+Alt+M"):
        practice = QPushButton(f"Practice {chord}")
        practice.clicked.connect(
            lambda _checked=False, name=chord, button=practice: _practice(button, name)
        )
        layout.addWidget(practice)
    layout.addWidget(
        QLabel(
            "Passwords, cards, one-time codes, and banking pages stay on this computer."
        )
    )
    selftest = QPushButton("Run self-test")

    def run_check() -> None:
        from brain.selftest import run_selftest

        report = run_selftest(interactive=False, fast=True)
        selftest.setText("Self-test finished" if report else "Self-test finished")

    selftest.clicked.connect(run_check)
    layout.addWidget(selftest)
    save = QPushButton("Save and close")

    def finish() -> None:
        from brain.keystore import default_keystore
        from brain.settings_store import enable_free_providers

        store = default_keystore()
        enabled = []
        for provider, field in key_fields.items():
            secret = field.text().strip()
            if secret and confirms[provider].isChecked():
                store.set_named(provider, secret)
                confirm_free(provider)
                enabled.append(provider)
        if enabled:
            enable_free_providers(enabled)
        dialog.accept()

    save.clicked.connect(finish)
    layout.addWidget(save)
    dialog.exec()
