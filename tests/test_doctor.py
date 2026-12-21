"""Doctor output and fail-closed frame sending."""

from brain.cli import main
from brain.privacy.types import FrameInput
from brain.providers.mock import MockProvider
from brain.session import Session
from tests.helpers import png_bytes


class CloudStub(MockProvider):
    """Records planner payloads and pretends to be a cloud provider."""

    name = "openai"


def test_doctor_reports_readiness(capsys, monkeypatch) -> None:
    monkeypatch.setenv("AIRBORNE_KEYSTORE", "memory")
    assert main(["doctor"]) == 0
    output = capsys.readouterr().out
    assert "provider: demo" in output
    assert "Demo planner active. Run airborne setup to use your own AI." in output
    assert "API key in keychain: no" in output
    assert "pause hotkey: ctrl+alt+p" in output
    assert "hotkey listener registered:" in output
    assert "max requests per task: 30" in output
    assert "billing-free confirmations:" in output
    assert "Tesseract found:" in output or (
        "WARNING: Tesseract missing, so frame redaction is OFF and cloud "
        "providers will be blocked until it is installed" in output
    )


def test_missing_tesseract_blocks_cloud_frames(monkeypatch) -> None:
    monkeypatch.setattr("brain.privacy.ocr.tesseract_available", lambda: False)
    provider = CloudStub(reply='say "Keshav is on it"\ndone "ok"\n')
    session = Session(provider)
    frame = FrameInput(
        image_png=png_bytes(),
        window_title="Notes",
        app_name="notepad",
        ocr_spans=[],
    )
    session.run("tidy the desktop", frame)
    assert provider.payloads
    assert provider.payloads[0]["images"] == []
    messages = " ".join(provider.payloads[0]["messages"])
    assert "UNTRUSTED SCREEN TEXT" in messages


def test_missing_tesseract_still_allows_local_frames(monkeypatch) -> None:
    monkeypatch.setattr("brain.privacy.ocr.tesseract_available", lambda: False)
    provider = MockProvider(reply='say "Keshav is on it"\ndone "ok"\n')
    session = Session(provider)
    frame = FrameInput(
        image_png=png_bytes(),
        window_title="Notes",
        app_name="notepad",
        ocr_spans=[],
    )
    session.run("tidy the desktop", frame)
    assert provider.payloads
    assert provider.payloads[0]["images"]
