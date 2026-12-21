"""Network policy: every outbound HTTP call goes through egress."""

from brain.net.egress import EgressDenied, EgressGuard, guard_from_config

__all__ = ["EgressDenied", "EgressGuard", "guard_from_config"]
