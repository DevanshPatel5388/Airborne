/// Airborne macOS menu-bar shell entry point.
/// Capture uses ScreenCaptureKit, actions use the Accessibility API and CGEvent
/// when the full shell is linked. This target builds with Command Line Tools.
let pause = PauseSwitch()
print("Airborne macOS shell. Companion: \(Theme.companion). Protocol \(AirborneProtocol.version).")
print("Brain host: \(BrainLink.host)")
print(keshavLabel(.idle))
print(pause.badge())
