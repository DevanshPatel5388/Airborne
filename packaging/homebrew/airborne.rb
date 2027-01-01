# Homebrew cask template, filled at release: the Release workflow sets `version`
# and `sha256` (the SHA-256 of Airborne-macOS.dmg as listed in SHA256SUMS) and
# attaches the filled airborne.rb to the release. The zero placeholder below
# never matches a real download, so an unfilled cask fails closed.
cask "airborne" do
  version "0.0.0"
  sha256 "0000000000000000000000000000000000000000000000000000000000000000"

  url "https://github.com/DevanshPatel5388/Airborne/releases/download/v#{version}/Airborne-macOS.dmg",
      verified: "github.com/DevanshPatel5388/Airborne/"
  name "Airborne"
  desc "Open-source voice and screen agent that clicks and types in your apps"
  homepage "https://github.com/DevanshPatel5388/Airborne"

  livecheck do
    url :url
    strategy :github_latest
  end

  depends_on arch: :arm64
  depends_on macos: ">= :sonoma"

  app "Airborne.app"

  zap trash: [
    "~/.config/airborne",
    "~/.airborne",
    "~/Library/Application Support/Airborne",
    "~/Library/Logs/Airborne",
    "~/Library/Preferences/ai.airborne.app.plist",
  ]

  caveats <<~EOS
    Airborne is not notarized yet. The first time you open it, macOS blocks it:
    open System Settings > Privacy & Security and click Open Anyway.
  EOS
end
