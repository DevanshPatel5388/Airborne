/// Local shell loop state for the macOS app.
final class ShellLoop {
    /// Shared pause switch.
    let pause = PauseSwitch()
    /// Current companion state.
    var state: KeshavState = .idle

    /// Toggle pause and update the companion.
    func togglePause() {
        let paused = pause.toggle()
        state = paused ? .paused : .idle
    }

    /// Refuse actions while paused.
    func canAct() -> Bool {
        !pause.paused
    }
}
