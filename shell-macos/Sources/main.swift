/// Airborne macOS menu-bar shell entry point.
/// Capture uses ScreenCaptureKit, actions use the Accessibility API and CGEvent
/// when those frameworks are linked on macOS 14+.
let pause = PauseSwitch()
print("Airborne macOS shell. Companion: \(Theme.companion). Protocol \(AirborneProtocol.version).")
print("Brain host: \(BrainLink.host)")
print(keshavLabel(.idle))
print("Dry-run is the default. Pass --drive only after you allow Drive mode.")
print(pause.badge())
print("Pause hotkey: Ctrl+Alt+P. Esc twice stops.")
