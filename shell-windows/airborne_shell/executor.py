"""Execute one command line according to the current mode."""

from __future__ import annotations

from dataclasses import dataclass, field


@dataclass
class Executor:
    """Dry-run by default. Drive mode records actions for tests."""

    mode: str = "dry-run"
    actions: list[str] = field(default_factory=list)
    held_keys: list[str] = field(default_factory=list)

    def run(self, command: str, *, paused: bool) -> str:
        if paused:
            return "paused"
        if self.mode in {"dry-run", "guide"}:
            self.actions.append(f"preview:{command}")
            return "preview"
        if self.mode == "background":
            self.actions.append(f"background:{command}")
            return "background"
        self.actions.append(f"drive:{command}")
        return "drive"

    def kill(self) -> None:
        """Esc-twice: drop held keys and stop."""

        self.held_keys.clear()
        self.actions.append("kill")
