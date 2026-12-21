"""Per-task token and cost accounting."""

from __future__ import annotations

from dataclasses import dataclass, field

# Conservative default prices in USD per million tokens.
DEFAULT_PRICES = {
    "planner_in": 3.0,
    "planner_out": 15.0,
    "decision_in": 0.15,
    "decision_out": 0.60,
}


@dataclass
class Budget:
    """Tracks spend for one task and stops when the cap is reached."""

    limit_usd: float
    spent_usd: float = 0.0
    input_tokens: int = 0
    output_tokens: int = 0
    prices: dict[str, float] = field(default_factory=lambda: dict(DEFAULT_PRICES))

    def add(
        self,
        *,
        input_tokens: int,
        output_tokens: int,
        lane: str = "planner",
    ) -> float:
        """Add usage and return the incremental cost in USD."""

        in_price = self.prices["decision_in" if lane == "decision" else "planner_in"]
        out_price = self.prices["decision_out" if lane == "decision" else "planner_out"]
        cost = (input_tokens / 1_000_000) * in_price + (output_tokens / 1_000_000) * out_price
        self.input_tokens += input_tokens
        self.output_tokens += output_tokens
        self.spent_usd += cost
        return cost

    def exceeded(self) -> bool:
        """Return True when spend has reached the per-task cap."""

        return self.spent_usd >= self.limit_usd

    def snapshot(self) -> dict[str, float | int]:
        """Return counters safe to show in the tray."""

        return {
            "spent_usd": round(self.spent_usd, 6),
            "limit_usd": self.limit_usd,
            "input_tokens": self.input_tokens,
            "output_tokens": self.output_tokens,
        }


def estimate_tokens(text: str, image_bytes: int = 0) -> int:
    """Cheap token estimate used before a provider returns usage."""

    return max(1, len(text) // 4 + image_bytes // 750)
