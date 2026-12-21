"""Frame pipeline: password blanking, blocklist, OCR redaction, mock provider."""

from __future__ import annotations

from io import BytesIO

from brain.privacy.fields import accessibility_dump, is_secure_field
from brain.privacy.pipeline import filter_payload
from brain.privacy.types import (
    AccessibleNode,
    FrameInput,
    OcrSpan,
    Rect,
    TextBundle,
    WindowInfo,
)
from PIL import Image
from tests.helpers import fake_card, fake_iban, fake_openai_key, fake_password, pixel, png_bytes


class MockProvider:
    """Records payloads that would be sent after the privacy pipeline."""

    def __init__(self) -> None:
        self.payloads: list[dict[str, object]] = []

    def send(self, payload: dict[str, object]) -> None:
        self.payloads.append(payload)


def test_secure_field_detection() -> None:
    assert is_secure_field(AccessibleNode(role="AXSecureTextField"))
    assert is_secure_field(AccessibleNode(role="Edit", is_password=True))
    assert not is_secure_field(AccessibleNode(role="Edit", value="hello"))


def test_password_value_never_appears_in_accessibility_dump() -> None:
    nodes = [
        AccessibleNode(
            role="AXSecureTextField",
            name="Password",
            value=fake_password(),
            bounds=Rect(10, 10, 80, 20),
            is_password=True,
        )
    ]
    dump = accessibility_dump(nodes)
    assert fake_password() not in dump


def test_password_field_is_blanked_on_the_frame() -> None:
    frame = FrameInput(
        image_png=png_bytes(),
        nodes=[
            AccessibleNode(
                role="Edit",
                name="Password",
                value=fake_password(),
                bounds=Rect(10, 10, 40, 20),
                is_password=True,
            )
        ],
        ocr_spans=[],
    )
    result = filter_payload(frame, run_ocr=False)
    assert pixel(result.image_png, 20, 15) == (0, 0, 0)
    assert pixel(result.image_png, 200, 60) == (255, 255, 255)
    assert fake_password() not in result.accessibility
    assert "secure_field" in result.findings


def test_banking_window_becomes_protected_placeholder() -> None:
    frame = FrameInput(
        image_png=png_bytes(color=(20, 80, 200)),
        window_title="Wealthsimple - Sign in",
        app_name="chrome",
        url="https://my.wealthsimple.com/login",
        ocr_spans=[OcrSpan(fake_card(), Rect(8, 8, 120, 16))],
        nodes=[
            AccessibleNode(
                role="AXSecureTextField",
                value=fake_password(),
                bounds=Rect(10, 30, 80, 16),
                is_password=True,
            )
        ],
    )
    result = filter_payload(frame, run_ocr=False)
    assert result.protected is True
    assert result.pause_actions is True
    assert result.placeholder == "Protected"
    image = Image.open(BytesIO(result.image_png)).convert("RGB")
    colors = set(image.get_flattened_data())
    assert (20, 80, 200) not in colors
    blob = result.image_png + result.accessibility.encode()
    assert fake_card().encode() not in blob
    assert fake_password().encode() not in blob


def test_ocr_card_is_blanked_when_window_is_ordinary() -> None:
    card = fake_card()
    frame = FrameInput(
        image_png=png_bytes(),
        window_title="Notes",
        app_name="notepad",
        ocr_spans=[OcrSpan(card, Rect(8, 8, 160, 20))],
    )
    result = filter_payload(frame, run_ocr=False)
    assert result.protected is False
    assert pixel(result.image_png, 20, 12) == (0, 0, 0)
    assert "card" in result.findings


def test_private_mode_masks_other_apps() -> None:
    frame = FrameInput(
        image_png=png_bytes(width=100, height=40, color=(10, 200, 10)),
        windows=[
            WindowInfo(
                title="Editor",
                app_name="Notes",
                bounds=Rect(0, 0, 40, 40),
            ),
            WindowInfo(
                title="Mail",
                app_name="Mail",
                bounds=Rect(50, 0, 50, 40),
            ),
        ],
        private_mode_app="Notes",
        ocr_spans=[],
    )
    result = filter_payload(frame, run_ocr=False)
    assert pixel(result.image_png, 10, 10) == (10, 200, 10)
    assert pixel(result.image_png, 70, 10) == (0, 0, 0)


def test_mock_provider_receives_none_of_the_secrets() -> None:
    card = fake_card()
    password = fake_password()
    iban = fake_iban()
    key = fake_openai_key()
    frame = FrameInput(
        image_png=png_bytes(color=(90, 90, 90)),
        window_title="RBC Royal Bank - Accounts",
        app_name="msedge",
        url="https://www.rbcroyalbank.com/",
        ocr_spans=[
            OcrSpan(card, Rect(4, 4, 140, 14)),
            OcrSpan(iban, Rect(4, 20, 180, 14)),
        ],
        nodes=[
            AccessibleNode(
                role="AXSecureTextField",
                name="Password",
                value=password,
                bounds=Rect(4, 40, 100, 16),
                is_password=True,
            )
        ],
        windows=[
            WindowInfo(
                title="RBC Royal Bank - Accounts",
                app_name="msedge",
                url="https://www.rbcroyalbank.com/",
                focused=True,
            )
        ],
    )
    texts = TextBundle(
        accessibility=f"Password {password}",
        clipboard=f"card {card}",
        notes=f"key {key}",
        tool_output=iban,
    )
    result = filter_payload(frame, texts, run_ocr=False)
    provider = MockProvider()
    provider.send(
        {
            "image_png": result.image_png,
            "accessibility": result.accessibility,
            "clipboard": result.clipboard,
            "notes": result.notes,
            "tool_output": result.tool_output,
        }
    )
    recorded = provider.payloads[0]
    haystack = b"".join(
        value if isinstance(value, bytes) else str(value).encode()
        for value in recorded.values()
    )
    for secret in (card, password, iban.replace(" ", ""), iban, key):
        assert secret.encode() not in haystack
        assert secret not in str(recorded)
    assert result.protected is True
