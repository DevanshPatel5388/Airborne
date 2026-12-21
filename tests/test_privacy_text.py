"""Text redaction for cards, keys, IBANs, and labeled secrets."""

from io import BytesIO

import pytest
from brain.privacy.ocr import ocr_image, tesseract_available
from brain.privacy.patterns import iban_ok, luhn_ok
from brain.privacy.pipeline import filter_payload
from brain.privacy.text import redact_clipboard_for_paste, redact_text
from brain.privacy.types import FrameInput
from PIL import Image, ImageDraw, ImageFont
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


def test_redacts_password_is_phrase() -> None:
    redacted, _kinds = redact_text("my password is Tr0ub4dor&3")
    assert redacted == "my password is [REDACTED]"


def test_redacts_canadian_banking_line() -> None:
    redacted, kinds = redact_text("transit 12345 institution 003 account 1234567")
    assert "12345" not in redacted
    assert "003" not in redacted
    assert "1234567" not in redacted
    assert "transit" in redacted
    assert "institution" in redacted
    assert "account" in redacted
    assert "transit" in kinds or "institution" in kinds or "account" in kinds


def test_redacts_short_password_labels() -> None:
    for text in ("pw: abc123", "pwd=abc123", "passwd abc123"):
        redacted, _kinds = redact_text(text)
        assert "abc123" not in redacted
        assert "[REDACTED]" in redacted
        assert text.split()[0].split(":")[0].split("=")[0] in redacted


def test_redacts_arrow_and_dash_password_labels() -> None:
    for text in ("password - hunter2", "password → hunter2"):
        redacted, _kinds = redact_text(text)
        assert "hunter2" not in redacted
        assert redacted.startswith("password")


def test_redacts_void_cheque_and_contact_info() -> None:
    redacted, kinds = redact_text("void 12345-003-1234567 mail me@example.com call 416-555-0100")
    assert "12345-003-1234567" not in redacted
    assert "me@example.com" not in redacted
    assert "416-555-0100" not in redacted
    assert "void_cheque" in kinds
    assert "email" in kinds
    assert "phone" in kinds


def test_contact_info_toggle_can_leave_email() -> None:
    text = "write to me@example.com"
    redacted, kinds = redact_text(text, redact_contact_info=False)
    assert redacted == text
    assert "email" not in kinds


def test_plain_text_dates_prices_and_versions_stay() -> None:
    samples = [
        "Please open the notes app and scroll down.",
        "Meeting on 2026-12-21 at 12:30.",
        "The total is $1,234.56 today.",
        "Airborne version 3.11.2 is installed.",
        "Order number 1234567 is ready.",
        "Order number 99887766554 shipped.",
    ]
    for sample in samples:
        redacted, kinds = redact_text(sample)
        assert redacted == sample
        assert kinds == []


def test_redacts_pass_label_and_verification_codes() -> None:
    redacted, _kinds = redact_text("my pass is hunter2")
    assert redacted == "my pass is [REDACTED]"
    code, _kinds = redact_text("the code is 482913")
    assert "482913" not in code
    spaced, _kinds = redact_text("Your verification code: 77 41 92")
    assert "77 41 92" not in spaced
    assert "77" not in spaced


def test_redacts_dob_only_beside_a_birth_label() -> None:
    labeled, _kinds = redact_text("DOB 1999-04-12")
    assert "1999-04-12" not in labeled
    words, _kinds = redact_text("date of birth April 12 1999")
    assert "April 12 1999" not in words
    plain, kinds = redact_text("Meeting on 2026-12-21 at 12:30.")
    assert plain == "Meeting on 2026-12-21 at 12:30."
    assert kinds == []


def test_redacts_postal_code_when_contact_info_is_on() -> None:
    redacted, kinds = redact_text("postal M5V 2T6")
    assert "M5V 2T6" not in redacted
    assert "postal" in kinds
    kept, kept_kinds = redact_text("postal M5V 2T6", redact_contact_info=False)
    assert kept == "postal M5V 2T6"
    assert kept_kinds == []


def test_last_four_card_digits_stay() -> None:
    text = "credit card ending 4417"
    redacted, kinds = redact_text(text)
    assert redacted == text
    assert kinds == []


def test_ocr_frame_redacts_password_and_canadian_account() -> None:
    if not tesseract_available():
        pytest.skip("Tesseract is not installed")

    image = Image.new("RGB", (900, 160), (255, 255, 255))
    draw = ImageDraw.Draw(image)
    try:
        font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 28)
    except OSError:
        font = ImageFont.load_default()
    draw.text((16, 24), "my password is Tr0ub4dor&3", fill=(0, 0, 0), font=font)
    banking = "transit 12345 institution 003 account 1234567"
    draw.text((16, 88), banking, fill=(0, 0, 0), font=font)
    buffer = BytesIO()
    image.save(buffer, format="PNG")
    frame = FrameInput(image_png=buffer.getvalue(), window_title="Notes", app_name="notepad")
    result = filter_payload(frame, run_ocr=True)
    seen = " ".join(span.text for span in ocr_image(result.image_png))
    assert "Tr0ub4dor" not in seen
    assert "1234567" not in seen
    assert "labeled_secret" in result.findings or "account" in result.findings
