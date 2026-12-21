/// Local brain link. The macOS shell talks only to 127.0.0.1.
enum BrainLink {
    /// Loopback host.
    static let host = AirborneProtocol.host
    /// Protocol version sent in hello.
    static let version = AirborneProtocol.version

    /// Hello payload for the local session token.
    static func hello(token: String) -> [String: Any] {
        [
            "token": token,
            "role": "shell",
            "protocol_version": version,
            "os": "macos",
        ]
    }
}
