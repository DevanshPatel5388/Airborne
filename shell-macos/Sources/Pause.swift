/// Pause lives in the shell process so it still works if the brain hangs.
final class PauseSwitch {
    /// True when capture and microphone must stay off.
    private(set) var paused = false

    /// Toggle pause and drop any unsent capture state.
    func toggle() -> Bool {
        paused.toggle()
        return paused
    }

    /// Badge text shown while paused.
    func badge() -> String {
        paused ? "Paused: Airborne can't see you" : ""
    }
}
