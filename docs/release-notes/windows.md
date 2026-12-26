Airborne for Windows: the full app, with Keshav, the blue on-screen cursor.

**Install:** download the `.msi`, run it, and open Airborne from the Start menu. It is not signed, so Windows warns about an unknown publisher; compare the file with `SHA256SUMS.txt` (`Get-FileHash`). Remove it in Windows Settings > Apps.

**In this version**
- Opens apps, folders and web links, and works across several apps in one Background task.
- Live mode: talk back and forth without holding keys (preview, free Gemini key). It keeps listening while it speaks: talk over it and it stops and follows you, say "stop" and the work stops.
- Speech to text on this PC, with Windows' own recognizer: the recording is never sent. Windows needs speech recognition for your language.
- Enter confirms and Esc cancels a step while Airborne's panel is in front.
- Other agents can give it tasks over MCP, when you allow it: see [docs/MCP.md](https://github.com/DevanshPatel5388/Airborne/blob/windows-v0.3.0/docs/MCP.md).
- Notes for one app, pointer tolerance, a switch for Guide's drawings, and a report to copy for bug reports.

**What leaves your PC:** pictures of the screen (and your voice, when you turn it on) go to the AI provider you pick, only while a task or Live runs. Passwords, card numbers, codes and bank windows it recognizes are blacked out first. Nothing goes to anyone else, and there are no update checks: new versions appear on this page.
