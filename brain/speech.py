"""Speech-to-text and text-to-speech. OS engines are the default."""

from __future__ import annotations

import subprocess
import sys
import tempfile
from pathlib import Path

from brain.providers.base import Provider


def speak(text: str, *, cloud: bool = False) -> str:
    """Speak ``text`` with the OS voice. Cloud TTS stays off."""

    if cloud:
        return text
    if sys.platform == "darwin":
        _run_os(["say", text])
    elif sys.platform == "win32":
        _speak_windows(text)
    return text


def transcribe(audio: bytes) -> str:
    """Transcribe with the OS engine, or free Groq Whisper when the toggle is on."""

    if _cloud_speech_allowed():
        provider = _cloud_speech_provider()
        if provider is not None:
            try:
                text = transcribe_os(audio, cloud=True, cloud_provider=provider)
            except Exception:
                text = ""
            if text:
                return text
    return transcribe_os(audio, cloud=False)


def transcribe_os(
    audio: bytes,
    *,
    cloud_provider: Provider | None = None,
    cloud: bool = False,
) -> str:
    """Transcribe push-to-talk audio with the OS engine by default."""

    if cloud and cloud_provider is not None and _cloud_speech_allowed():
        return cloud_provider.transcribe(audio)
    if cloud:
        return ""
    if not audio:
        return ""
    if sys.platform == "win32":
        return _transcribe_windows(audio)
    if sys.platform == "darwin":
        return ""
    return ""


def _speak_windows(text: str) -> None:
    script = (
        "Add-Type -AssemblyName System.Speech; "
        "$s = New-Object System.Speech.Synthesis.SpeechSynthesizer; "
        "$onecore = $s.GetInstalledVoices() | Where-Object { "
        "$_.VoiceInfo.Name -match 'OneCore|David|Zira' } | Select-Object -First 1; "
        "if ($onecore) { $s.SelectVoice($onecore.VoiceInfo.Name) }; "
        f"$s.Speak({_ps_quote(text)})"
    )
    _run_os(["powershell", "-NoProfile", "-Command", script])


def _cloud_speech_allowed() -> bool:
    """Return True only when the labelled cloud-speech toggle is on."""

    try:
        from brain.runtime import load_runtime_config

        config = load_runtime_config()
    except Exception:
        return False
    return bool(config.cloud_speech) and "groq" in config.free_providers


def _cloud_speech_provider() -> Provider | None:
    """Return the free router when Groq is enabled and keyed."""

    try:
        from brain.runtime import build_session

        provider = build_session().provider
    except Exception:
        return None
    if getattr(provider, "name", "") == "router" and hasattr(provider, "transcribe"):
        return provider
    return None


def _transcribe_windows(audio: bytes) -> str:
    with tempfile.NamedTemporaryFile(suffix=".wav", delete=False) as handle:
        handle.write(audio)
        wav = Path(handle.name)
    script = (
        "Add-Type -AssemblyName System.Speech; "
        "$r = New-Object System.Speech.Recognition.SpeechRecognitionEngine; "
        "$r.LoadGrammar((New-Object System.Speech.Recognition.DictationGrammar)); "
        f"$r.SetInputToWaveFile('{wav}'); "
        "$result = $r.Recognize(); "
        "if ($result) { $result.Text }"
    )
    try:
        completed = subprocess.run(
            ["powershell", "-NoProfile", "-Command", script],
            check=False,
            capture_output=True,
            text=True,
        )
        return (completed.stdout or "").strip()
    finally:
        wav.unlink(missing_ok=True)


def _ps_quote(text: str) -> str:
    return "'" + text.replace("'", "''") + "'"


def _run_os(command: list[str]) -> None:
    try:
        subprocess.run(command, check=False, capture_output=True)
    except Exception:
        return
