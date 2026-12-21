# macOS setup

Needs macOS 14 or later and the Command Line Tools (`xcode-select --install`).
Xcode is not required.

```bash
python3 -m venv .venv
.venv/bin/pip install -e ".[dev]"
.venv/bin/airborne setup
cd shell-macos && make app
open build/Airborne.app
```

Grant Screen Recording, Accessibility, and Microphone to Airborne itself.
