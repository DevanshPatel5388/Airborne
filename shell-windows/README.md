# Windows shell

Python tray app with push-to-talk, frame-diff capture, Keshav overlay,
executor, Esc-twice kill switch, modes, and the pause hotkey.

```powershell
.\scripts\setup.ps1
.\.venv\Scripts\python.exe -m airborne_shell.app
```

Pause (`Ctrl+Alt+P`) is handled in this process so it still works if the brain
hangs. Dry-run is the default mode. On Windows the shell reads the foreground
window, walks UI Automation without password values, crops and downscales
frames, and asks for consent before the first capture.
