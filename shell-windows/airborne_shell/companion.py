"""Keshav overlay: eased motion, click ripple, and a short speech bubble."""

from __future__ import annotations

from airborne_shell.keshav import COLOURS, describe


def ease(current: float, target: float, factor: float = 0.22) -> float:
    """Return the next eased position toward ``target``."""

    return current + (target - current) * factor


class CompanionMotion:
    """Track Keshav at about 60 fps with low CPU."""

    def __init__(self) -> None:
        self.x = 40.0
        self.y = 40.0
        self.ripple = 0
        self.bubble = ""
        self.state = "idle"

    def step(self, target_x: float, target_y: float) -> tuple[int, int]:
        """Advance one eased frame."""

        self.x = ease(self.x, target_x)
        self.y = ease(self.y, target_y)
        if self.ripple > 0:
            self.ripple -= 1
        return int(self.x), int(self.y)

    def click(self) -> None:
        """Start a short click ripple."""

        self.ripple = 12

    def say(self, text: str) -> None:
        """Show a short status bubble."""

        self.bubble = text[:80]

    def colour(self) -> str:
        """Return the companion colour. Errors are the only non-blue state."""

        return COLOURS.get(self.state, COLOURS["idle"])

    def label(self) -> str:
        """Return the bubble or hover text."""

        return self.bubble or describe(self.state)
