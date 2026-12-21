"""Start the local brain with the shell and restart it if it dies."""

from __future__ import annotations

import os
import time
from dataclasses import dataclass, field

from brain.paths import data_dir
from brain.serve import BrainServer, start_brain


@dataclass
class BrainHost:
    """Owns the in-process brain and a pid file for ``airborne stop``."""

    server: BrainServer | None = None
    token: str = ""
    port: int = 0
    restarts: list[float] = field(default_factory=list)

    def start(self) -> None:
        """Start the brain and write the session files."""

        self.server, self.token, self.port = start_brain()
        data = data_dir()
        _write_secret(data / "session.token", self.token)
        _write_secret(data / "session.port", str(self.port))
        (data / "airborne.pid").write_text(str(os.getpid()), encoding="utf-8")

    def alive(self) -> bool:
        """Return True when the brain thread is still running."""

        if self.server is None or self.server._thread is None:
            return False
        if self.server._stop.is_set():
            return False
        return self.server._thread.is_alive()

    def reload(self) -> None:
        """Restart the brain so newly saved free keys take effect."""

        self.stop()
        self.start()

    def restart_if_dead(self) -> bool:
        """Restart a dead brain, at most three times a minute."""

        if self.alive():
            return False
        now = time.time()
        self.restarts = [stamp for stamp in self.restarts if now - stamp <= 60]
        if len(self.restarts) >= 3:
            return False
        self.stop()
        self.start()
        self.restarts.append(now)
        return True

    def stop(self) -> None:
        """Stop the brain and remove the pid file."""

        if self.server is not None:
            self.server.stop()
            self.server = None
        pid_path = data_dir() / "airborne.pid"
        if pid_path.exists():
            pid_path.unlink()


def _write_secret(path, value: str) -> None:
    """Write a session file and restrict it to the current user."""

    import os
    import stat
    import subprocess
    import sys

    path.write_text(value, encoding="utf-8")
    if sys.platform == "win32":
        user = os.environ.get("USERNAME") or ""
        if user:
            subprocess.run(
                ["icacls", str(path), "/inheritance:r", "/grant:r", f"{user}:F"],
                check=False,
                capture_output=True,
                text=True,
            )
        return
    path.chmod(stat.S_IRUSR | stat.S_IWUSR)
