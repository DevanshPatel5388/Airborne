/// On-screen companion states for Keshav.
enum KeshavState: String {
    case idle, listening, thinking, working, paused, error, done
}

/// Hover label for the companion.
func keshavLabel(_ state: KeshavState) -> String {
    if state == .paused { return "Keshav is paused" }
    if state == .working { return "Keshav is on it" }
    return "Keshav is \(state.rawValue)"
}
