"""Hide sensitive values before text or a frame leaves this computer."""

from airborne.privacy.text import hide_text, task_has_private_data

__all__ = ["hide_text", "task_has_private_data"]
