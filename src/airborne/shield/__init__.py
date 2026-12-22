"""The privacy layer under Airborne: what leaves this computer, and to whom.

- text.py: private values in text become `[hidden: kind]`.
- calls.py: every planner, decider and Live call goes through that filter.
- net.py: connections only to this computer and the services in use.
- free.py: paid models are refused while `free_only` is on.

`harden` turns on the last two for a command the user started. It adds no
screen, setting page or command of its own.
"""

from __future__ import annotations

from ..config import Config

__all__ = ["harden"]


def harden(cfg: Config) -> Config:
    """Apply the free-only rule to `cfg`, then allow only its services."""
    from . import free, net

    free.apply(cfg)
    net.arm(cfg)
    return cfg
