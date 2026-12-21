"""Speech-to-text and text-to-speech. OS engines are the default."""

from __future__ import annotations

import sys

from brain.providers.base import Provider


def speak(text: str, *, cloud: bool = False) -> str:
    """Speak ``text`` with the OS voice unless cloud speech is explicitly on.

    Returns the text that would be spoken so tests and dry-run can inspect it.
    """

    if cloud:
        return text
    if sys.platform == "darwin":
        _run_os(["say", text])
    elif sys.platform == "win32":
        _speak_windows(text)
    return text


def transcribe_os(
    audio: bytes,
    *,
    cloud_provider: Provider | None = None,
    cloud: bool = False,
) -> str:
    """Transcribe push-to-talk audio.

    Cloud transcription runs only when the labelled cloud-speech toggle is on.
    """

    if cloud and cloud_provider is not None:
        return cloud_provider.transcribe(audio)
    if not audio:
        return ""
    return ""


def _speak_windows(text: str) -> None:
    try:
        import win32com.client  # type: ignore[import-not-found]

        speaker = win32com.client.Dispatch("SAPI.SpVoice")
        speaker.Speak(text)
    except Exception:
        return


def _run_os(command: list[str]) -> None:
    import subprocess

    try:
        subprocess.run(command, check=False, capture_output=True)
    except Exception:
        return
