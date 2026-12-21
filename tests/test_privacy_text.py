"""Text redaction for cards, keys, IBANs, and labeled secrets."""

from brain.privacy.patterns import iban_ok, luhn_ok
from brain.privacy.text import redact_clipboard_for_paste, redact_text
from tests.helpers import (
    fake_aws_key,
    fake_card,
    fake_card_spaced,
    fake_github_key,
    fake_iban,
    fake_jwt,
    fake_openai_key,
    invalid_luhn_card,
)


def test_luhn_and_iban_helpers() -> None:
    assert luhn_ok(fake_card())
    assert not luhn_ok(invalid_luhn_card())
    assert iban_ok(fake_iban())
    assert not iban_ok("GB00 WEST 1234 5698 7654 32")


def test_redacts_fake_card_numbers() -> None:
    text = f"Pay with {fake_card_spaced()} today"
    redacted, kinds = redact_text(text)
    assert fake_card() not in redacted.replace(" ", "")
    assert "4111" not in redacted
    assert "card" in kinds
    assert "[REDACTED]" in redacted


def test_does_not_treat_invalid_luhn_as_card() -> None:
    text = f"Order id {invalid_luhn_card()}"
    redacted, kinds = redact_text(text)
    assert invalid_luhn_card() in redacted
    assert "card" not in kinds


def test_redacts_iban_and_keys() -> None:
    blob = " ".join(
        [
            fake_iban(),
            fake_openai_key(),
            fake_github_key(),
            fake_aws_key(),
            fake_jwt(),
        ]
    )
    redacted, kinds = redact_text(blob)
    assert fake_iban().replace(" ", "") not in redacted.replace(" ", "")
    assert fake_openai_key() not in redacted
    assert fake_github_key() not in redacted
    assert fake_aws_key() not in redacted
    assert fake_jwt() not in redacted
    assert "iban" in kinds
    assert "api_key" in kinds
    assert "jwt" in kinds


def test_redacts_labeled_password_and_otp() -> None:
    text = "password: hunter2 OTP code 123456"
    redacted, kinds = redact_text(text)
    assert "hunter2" not in redacted
    assert "123456" not in redacted
    assert "labeled_secret" in kinds
    assert "otp" in kinds


def test_clipboard_is_redacted_before_paste() -> None:
    redacted, kinds = redact_clipboard_for_paste(f"card {fake_card()}")
    assert fake_card() not in redacted
    assert "card" in kinds
