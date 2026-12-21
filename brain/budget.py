"""Per-task request accounting. Money never applies."""

from __future__ import annotations

from dataclasses import dataclass


@dataclass
class Budget:
    """Tracks model requests for one task and stops at the request cap."""

    max_requests: int = 30
    requests: int = 0
    input_tokens: int = 0
    output_tokens: int = 0

    def add(
        self,
        *,
        input_tokens: int,
        output_tokens: int,
        lane: str = "planner",
    ) -> int:
        """Count one request and return the running request total.

        Args:
            input_tokens: Estimated or reported input tokens.
            output_tokens: Estimated or reported output tokens.
            lane: planner or decision. Kept for callers; unused for the cap.
        """

        del lane
        self.input_tokens += input_tokens
        self.output_tokens += output_tokens
        self.requests += 1
        return self.requests

    def exceeded(self) -> bool:
        """Return True when this task has used its request cap."""

        return self.requests >= self.max_requests

    def snapshot(self) -> dict[str, int]:
        """Return counters safe to show in the tray."""

        return {
            "requests": self.requests,
            "max_requests": self.max_requests,
            "input_tokens": self.input_tokens,
            "output_tokens": self.output_tokens,
        }


def estimate_tokens(text: str, image_bytes: int = 0) -> int:
    """Cheap token estimate used before a provider returns usage."""

    return max(1, len(text) // 4 + image_bytes // 750)
