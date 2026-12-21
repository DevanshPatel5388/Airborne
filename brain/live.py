"""Realtime live-talk loop. Uses local frames and OS speech only."""

from __future__ import annotations

from dataclasses import dataclass, field

from brain.pause import PauseSwitch
from brain.privacy.types import FrameInput
from brain.session import Session
from brain.speech import speak, transcribe_os


@dataclass
class LiveTurn:
    """One realtime observation and the commands it produced."""

    transcript: str
    commands: list[tuple[str, str]] = field(default_factory=list)
    spoken: str = ""


class LiveSession:
    """Keep a realtime loop: hear, see, plan, speak, act."""

    def __init__(self, session: Session, pause: PauseSwitch | None = None) -> None:
        self.session = session
        self.pause = pause or session.pause
        self.active = False
        self.last_frame: FrameInput | None = None

    def start(self) -> None:
        """Begin a live task and clear the previous gate state."""

        self.active = True
        self.session.gate.reset()

    def stop(self) -> None:
        """End the live task and clear injection memory."""

        self.active = False
        self.session.gate.reset()

    def observe_frame(self, frame: FrameInput) -> None:
        if self.pause.paused() or not self.active:
            return
        self.last_frame = frame

    def hear(self, audio: bytes = b"", text: str = "") -> LiveTurn:
        """Handle one live utterance and return commands immediately."""

        if self.pause.paused() or not self.active:
            return LiveTurn(transcript="", commands=[])
        transcript = text or transcribe_os(audio, cloud=False)
        if not transcript:
            return LiveTurn(transcript="", commands=[])
        if transcript.strip().lower() in {"stop", "pause", "cancel"}:
            self.pause.pause()
            spoken = speak("Paused", cloud=False)
            return LiveTurn(transcript=transcript, commands=[], spoken=spoken)
        commands = self.session.run(transcript, self.last_frame)
        spoken = ""
        for line, _verdict in commands:
            if line.startswith("say "):
                spoken = speak(line[4:].strip().strip('"'), cloud=False)
        return LiveTurn(transcript=transcript, commands=commands, spoken=spoken)
