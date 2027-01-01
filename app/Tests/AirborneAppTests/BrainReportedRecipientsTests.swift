import Foundation
import Testing
@testable import AirborneApp
@testable import AirborneClient
@testable import AirborneCore

/// Public #1250: a brain started by hand with a hosted planner and an OpenAI
/// key in its shell uses OpenAI for the safety check and speech-to-text. The
/// app names what the brain reports in `session.created`, and closes the
/// session before sending anything to a company the user has not accepted.
@MainActor
struct BrainReportedRecipientsTests {
    /// The app on `provider`/`model`, with consent for exactly what its own
    /// settings name, and a session that reports `created`.
    func connected(_ created: SessionCreated, provider: String = "Local", model: String = "qwen2.5vl:7b")
        -> (AppState, ClientSession, () -> Int) {
        let state = onboardingState()
        state.provider = provider
        state.model = model
        state.consent = Disclosure.Consent(accepted: Set(state.recipients(includeLive: false)))
        #expect(state.disclosureAccepted)
        var disclosed = 0
        state.showDisclosure = { disclosed += 1 }
        state.pendingText = ["open Notes"]
        let s = ClientSession(config: SessionConfig())
        state.session = s
        state.status = .connecting
        state.wire(s)
        s.events.connected(created)
        return (state, s, { disclosed })
    }

    @Test func aBrainUsingOpenAIClosesAndAsks() {
        let (state, _, disclosed) = connected(SessionCreated(
            session: "s-hand", provider: "ollama:qwen2.5vl:7b", decider: "openai:gpt-6-luna",
            stt: "openai:gpt-4o-mini-transcribe", voice_local: false))
        #expect(state.recipients(includeLive: false) == ["OpenAI"])
        #expect(state.disclosureText.contains("OpenAI"))
        #expect(!state.disclosureAccepted && state.needsDisclosure && disclosed() == 1)
        #expect(state.session == nil && state.status == .off)
        #expect(state.pendingText == ["open Notes"])  // not sent; waits for the answer

        // Accepting asks the brain again; this time OpenAI is accepted.
        state.consent.accept(state.shownRecipients)
        #expect(state.consent.covers(["OpenAI"]))
    }

    @Test func speechToTextAloneIsNamed() {
        let (state, _, _) = connected(SessionCreated(
            session: "s-stt", provider: "ollama:qwen2.5vl:7b", decider: "local",
            stt: "openai:gpt-4o-mini-transcribe", voice_local: false))
        #expect(state.recipients(includeLive: false) == ["OpenAI"])
        #expect(state.session == nil)
    }

    /// The default setup: OpenRouter with its key saved, no OpenAI key, voice
    /// not on this Mac. The brain the app starts turns the checker and
    /// speech-to-text it has no key for off (serve_notes), so it reports
    /// nothing the consent does not already cover.
    @Test func theDefaultSetupConnectsWithoutAskingAgain() {
        let (state, s, disclosed) = connected(SessionCreated(
            session: "s-app", provider: "openrouter:google/gemini-3.1-flash-lite", decider: "local",
            stt: "off", voice_local: false), provider: "OpenRouter", model: "google/gemini-3.1-flash-lite")
        #expect(state.recipients(includeLive: false) == ["OpenRouter (Google model)"])
        #expect(state.disclosureAccepted && disclosed() == 0)
        #expect(state.status == .connected && state.session === s)
    }

    @Test func aBrainThatStaysHereConnects() {
        let (state, s, disclosed) = connected(SessionCreated(
            session: "s-loc", provider: "ollama:qwen2.5vl:7b", decider: "local",
            stt: "openai:gpt-4o-mini-transcribe", voice_local: true))
        #expect(state.recipients(includeLive: false).isEmpty)
        #expect(state.disclosureAccepted && disclosed() == 0)
        #expect(state.status == .connected && state.session === s)
        #expect(state.pendingText.isEmpty)  // sent
    }

    @Test func anOlderBrainWithoutSpeechToTextNamesItAsUnknown() {
        let (state, _, disclosed) = connected(SessionCreated(session: "s-old", provider: "ollama:qwen2.5vl:7b", decider: "local"))
        #expect(state.recipients(includeLive: false) == ["an unknown speech-to-text service"])
        #expect(state.session == nil && disclosed() == 1)
        // With the voice on this Mac it has nothing to name.
        let (here, s, _) = connected(SessionCreated(session: "s-old2", provider: "ollama:qwen2.5vl:7b", decider: "local",
                                                     voice_local: true))
        #expect(here.status == .connected && here.session === s)
    }

    /// A self-hosted model on another computer: close, and ask with its host named.
    @Test func aRemoteSelfHostedServerClosesAndAsks() {
        let (state, _, disclosed) = connected(SessionCreated(
            session: "s-gpu", provider: "ollama:qwen2.5vl:7b", decider: "local", stt: "off", voice_local: false,
            remote_hosts: ["gpu-box.lan"]))
        #expect(state.shownRecipients == ["your own server at gpu-box.lan"])
        #expect(state.disclosureText.contains("your own server at gpu-box.lan") && !state.disclosureText.contains("on this Mac only"))
        #expect(state.notesRecipient == "your own server at gpu-box.lan")
        #expect(state.session == nil && state.status == .off && state.needsDisclosure && disclosed() == 1)
        #expect(state.pendingText == ["open Notes"])
    }

    /// A brain the app did not start is accepted by its host, before any connection.
    @Test func aBrainTheAppDidNotStartIsAskedAboutBeforeConnecting() {
        let state = onboardingState()  // consent for what the settings name, with the app's own brain
        #expect(state.unstartedBrain == nil && state.disclosureAccepted)
        var disclosed = 0
        state.showDisclosure = { disclosed += 1 }
        state.brainURL = "wss://brain.example/v1/session"
        state.connect()
        #expect(state.session == nil && state.status == .off && state.needsDisclosure && disclosed == 1)
        #expect(state.disclosureText.contains("did not start the brain at brain.example and has not verified it"))
        state.consent.accept(state.shownRecipients)
        #expect(state.disclosureAccepted)
        state.brainURL = "wss://other.example/v1/session"
        #expect(!state.disclosureAccepted, "consent for one brain never covers another host")
        // The same on this Mac with auto-start off.
        state.brainURL = "ws://127.0.0.1:8765/v1/session"
        #expect(state.disclosureAccepted)
        state.autoStartBrain = false
        #expect(state.unstartedBrain == "the brain at 127.0.0.1" && !state.disclosureAccepted)
    }

    /// A brain started by hand on this Mac with a valid pairing file is not
    /// named as unverified: the session makes it prove the token instead.
    @Test func aBrainWithAPairingFileMustProveItInsteadOfBeingAskedAbout() throws {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("pairing-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
        defer { try? FileManager.default.removeItem(at: dir) }
        let state = onboardingState()
        state.autoStartBrain = false
        state.brainURL = "ws://127.0.0.1:8765/v1/session"
        state.pairingDirectory = dir
        #expect(state.unstartedBrain == "the brain at 127.0.0.1")
        let token = String(repeating: "0a", count: 32)
        let file = dir.appendingPathComponent("pair-8765.token")
        try Data((token + "\n").utf8).write(to: file)
        try FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: file.path)
        #expect(state.unstartedBrain == nil && state.disclosureAccepted)
        #expect(!state.disclosureText.contains("has not verified it"))
        // Another computer is never paired, even on the same port.
        state.brainURL = "wss://brain.example:8765/v1/session"
        #expect(state.unstartedBrain == "the brain at brain.example")
    }

    @Test func aCleartextBrainOnAnotherComputerIsRefused() {
        let state = onboardingState()
        var disclosed = 0
        state.showDisclosure = { disclosed += 1 }
        state.brainURL = "ws://gpu-box.lan:8765/v1/session"
        state.connect()
        #expect(state.session == nil && disclosed == 0)
        #expect(state.status == .unreachable(BrainLaunch.cleartextRefusal) && state.brainNote == BrainLaunch.cleartextRefusal)
    }

    @Test func otherAgentsAreOffUntilTurnedOn() {
        let state = onboardingState()
        #expect(!state.otherAgents)
        state.otherAgents = true
        #expect(state.defaults.bool(forKey: "otherAgents"))
        state.otherAgents = false
        #expect(!state.defaults.bool(forKey: "otherAgents"))
    }
}
