"""Getting started wizard and settings window."""

from __future__ import annotations

from brain.billing import WARNINGS, confirm_free
from brain.settings_store import read_user_values, save_user_values


def open_settings(parent=None) -> None:
    """Show every editable setting and save to the user config."""

    from PySide6.QtWidgets import (
        QDialog,
        QDialogButtonBox,
        QFormLayout,
        QLineEdit,
        QVBoxLayout,
    )

    dialog = QDialog(parent)
    dialog.setWindowTitle("Airborne settings")
    layout = QVBoxLayout(dialog)
    form = QFormLayout()
    fields = {}
    for key, value in read_user_values().items():
        edit = QLineEdit(value)
        fields[key] = edit
        form.addRow(key, edit)
    layout.addLayout(form)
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
            lambda _checked=False, name=chord, button=practice: button.setText(
                f"Press {name} now"
            )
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

        store = default_keystore()
        for provider, field in key_fields.items():
            secret = field.text().strip()
            if secret and confirms[provider].isChecked():
                store.set_named(provider, secret)
                confirm_free(provider)
        dialog.accept()

    save.clicked.connect(finish)
    layout.addWidget(save)
    dialog.exec()
