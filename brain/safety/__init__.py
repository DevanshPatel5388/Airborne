"""Action safety gate."""

from brain.safety.gate import GateDecision, classify, screen_text_is_untrusted

__all__ = ["GateDecision", "classify", "screen_text_is_untrusted"]
