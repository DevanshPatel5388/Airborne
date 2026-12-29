import Foundation
import Testing
import AirborneCore

@Test(arguments: ["", "local-brain", "http://localhost:8765/v1/session", "ws:/v1/session", "ws://localhost:99999"])
func brainURLRejectsInvalidWebSockets(_ value: String) {
    #expect(BrainLaunch.sessionURL(value) == nil)
}

@Test(arguments: ["ws://127.0.0.1:8765/v1/session", "wss://brain.example/v1/session"])
func brainURLAcceptsLocalAndSecureRemoteWebSockets(_ value: String) {
    #expect(BrainLaunch.sessionURL(" \(value) \n")?.absoluteString == value)
}

@Test(arguments: ["ws://127.0.0.1:8765/v1/session", "ws://127.0.0.2/v1/session", "ws://localhost:8765/v1/session",
                  "WS://LocalHost:8765/v1/session", "ws://[::1]:8765/v1/session", "wss://brain.example/v1/session",
                  "WSS://brain.example/v1/session", "wss://[2001:db8::1]/v1/session"])
func brainLinkAllowsLoopbackAndEncryptedHosts(_ value: String) throws {
    let url = try #require(URL(string: value))
    #expect(BrainLaunch.linkAllowed(url))
}

@Test(arguments: ["ws://brain.example/v1/session", "WS://192.168.1.20:8765/v1/session", "ws://[2001:db8::1]:8765/v1/session",
                  "ws://localhost.evil.com/v1/session", "ws://127.0.0.1.evil.com/v1/session", "ws://127.0.0.1@example.com/v1/session",
                  "ws:///v1/session", "ws:/v1/session", "http://localhost:8765/v1/session"])
func brainLinkRefusesCleartextToOtherComputers(_ value: String) throws {
    let url = try #require(URL(string: value))
    #expect(!BrainLaunch.linkAllowed(url))
}
