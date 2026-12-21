# Laptop acceptance

Run these on Windows 11 after `.\scripts\setup.ps1`. Cursor cannot press real keys or see the real screen.

## 1. Start from the shortcut

1. Run `.\scripts\run.ps1` or the Start Menu shortcut.
2. Expected: the Airborne window, the tray icon, and Keshav appear. No separate `airborne serve` window is required.

## 2. Hotkeys

| Keys | Expected |
| --- | --- |
| Hold `Ctrl+Space`, speak, release | The transcript appears under the task box and the task starts. |
| `Ctrl+Alt+P` | The status pill shows Paused. Capture and audio stop. |
| `Ctrl+Alt+P` again | The pill returns to Idle. |
| `Ctrl+Alt+M` | Private mode turns on. Capture stays in the focused app. |
| Esc twice | The current task stops. |
| Enter in the task box | The typed task starts. |
| `Ctrl+,` | Settings opens. |

## 3. Five real tasks

Use Dry-run first, then Drive only after the Drive notice.

1. **Notepad text.** Open Notepad. Ask Airborne to type `hello from Keshav`. Expected: the plan shows the type step as Safe, and in Drive the text appears.
2. **File Explorer read-out.** Open a folder. Ask what files are there. Expected: Keshav reads names and does not delete anything.
3. **Browser search.** Search for a harmless query. If a cookie banner appears, Airborne asks before clicking it.
4. **File rename.** Ask to rename a test file. Expected: the step shows Needs approval. Allow once renames it. Deny leaves the file unchanged.
5. **Skill replay.** Say `remember this as save note` after a confirmed Notepad save. Replay the skill. Expected: the usage card does not add a planner request, and a missing Save button stops and asks.

## 4. Shutdown

Quit from the tray, press Esc twice is not enough by itself for process exit, and use Ctrl+C in the launching window on separate runs.

After each of Quit, window close, and Ctrl+C:

```powershell
Get-Process python* | Where-Object { $_.Path -like "*Airborne*" }
```

Expected: the command prints nothing. Keshav is gone. `airborne stop` from another window also leaves no Airborne process.

## 5. Confirm, Deny, and Protected

1. Start a task that clicks Pay or Unsubscribe. Expected: Allow once and Deny appear. Deny does not click.
2. Open a banking-style test page whose title contains Banking. Expected: the banner says `Protected: Airborne is paused for this window`.
