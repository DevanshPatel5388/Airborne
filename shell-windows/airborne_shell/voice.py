"""Free local voice capture and playback. No cloud speech."""

from __future__ import annotations

import io
import wave
from collections.abc import Callable

from brain.speech import speak, transcribe_os


class VoiceSession:
    """Push-to-talk and live-talk capture using the OS mic when available."""

    def __init__(self) -> None:
        self.chunks: list[bytes] = []
        self.listening = False
        self.live = False

    def start(self) -> None:
        self.chunks = []
        self.listening = True

    def add(self, chunk: bytes) -> None:
        if self.listening and chunk:
            self.chunks.append(chunk)

    def stop(self) -> bytes:
        self.listening = False
        return b"".join(self.chunks)

    def transcribe(self, audio: bytes | None = None) -> str:
        payload = audio if audio is not None else b"".join(self.chunks)
        return transcribe_os(payload, cloud=False)

    def say(self, text: str) -> str:
        return speak(text, cloud=False)


def record_seconds(seconds: float = 3.0, sample_rate: int = 16000) -> bytes:
    """Record a short WAV clip from the default microphone."""

    try:
        import sounddevice as sd
    except Exception:
        return b""
    frames = int(seconds * sample_rate)
    recording = sd.rec(frames, samplerate=sample_rate, channels=1, dtype="int16")
    sd.wait()
    return _wav_bytes(recording.tobytes(), sample_rate)


def listen_once(on_partial: Callable[[str], None] | None = None) -> str:
    """Capture one utterance and return the OS transcript."""

    audio = record_seconds(3.0)
    text = transcribe_os(audio, cloud=False)
    if on_partial and text:
        on_partial(text)
    return text


def _wav_bytes(pcm: bytes, sample_rate: int) -> bytes:
    buffer = io.BytesIO()
    with wave.open(buffer, "wb") as handle:
        handle.setnchannels(1)
        handle.setsampwidth(2)
        handle.setframerate(sample_rate)
        handle.writeframes(pcm)
    return buffer.getvalue()
