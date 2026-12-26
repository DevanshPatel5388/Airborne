# Security

Airborne can see your screen and, in `--live` mode, control your mouse and keyboard. Treat it like any tool with those powers.

## Reporting a vulnerability

Please report privately to the maintainers (open a private security advisory on the repository once it is public). Do not open a public issue for vulnerabilities. We aim to reply within 7 days.

## What the project guarantees

- **Disclosure first.** The app streams the whole screen to the model you pick by default and says so on one screen, accepted once, before any frame is sent; the menu bar shows what is sent and to whom while it runs. Private mode sends one app only. The command line injects nothing unless you pass `--live` and confirm at the prompt.
- **Kill switch.** Esc twice within 1 s stops the run and releases held keys. Real mouse or keyboard input pauses the agent. `--live` refuses to start if the listen-only input tap cannot be installed.
- **Confirmation for irreversible actions.** Sending a message or email, deleting, purchases and payments, and entering credentials ask first (the user can turn these off; quitting an app or closing a window or tab still asks). See the Safety section of the README.
- **Passwords stay out.** Password and secure text field values are never read or sent. On macOS the app also blacks out password fields in every frame before it is encoded. The focused password field is always covered, wherever it is: on the whole screen the focused application's focus is checked (so a prompt in another app's panel counts), in Private mode the shared app's. When the app cannot tell whether the focused element is a password field, cannot read its bounds, or does not have Accessibility access, it sends no frame. Other password fields of the front app (or the shared app) are hidden on a best-effort basis, from a scan refreshed at most every half second. Chrome and other Chromium browsers are asked to expose their page content to Accessibility. When a browser reports the page as the focused element, the app asks the page for its focused element and then for the element at the caret. No frame is sent when the page shows no content to Accessibility, when a read fails, or when neither answers and a check of that page has not yet found it free of password fields. While a session runs, these browsers build accessibility trees, which costs them some CPU and memory. This browser path has not yet been checked on a real Mac, so for now treat password fields in Chrome and other Chromium browsers as best effort. While frames are held for more than about 2 s, the app says why and the agent pauses instead of acting on an old screenshot; if the hold lasts, the run stops and names the cause. Fields an app does not report to Accessibility, custom controls, and the Python-only capture of `airborne run` are not covered.
- **Private data is hidden before it is sent.** Card numbers, SINs, IBANs, bank account numbers, labelled passwords and codes, and API keys become `[hidden: kind]` in every text on its way to a model, a log or the task list (`src/airborne/shield/`). A task that holds one is refused before any model sees it.
- **Windows screenshots are masked.** The Windows client blacks out password fields, private values it reads in the picture (with the text recognition built into Windows) and the visible part of bank, payment, tax, wallet and password manager windows, before the picture is encoded. A window that does not answer is blacked out; when recognition fails, no picture is sent. Input into a protected window is refused.
- **Only the services in use.** The brain connects to this computer and to the hosts of the services you set up. GitHub and model downloads open only for the request you make. Anything else is refused.
- **Free by default.** Paid models are refused unless your own config file says `free_only = false`. Airborne cannot see whether your Google project has billing turned on.
- **No remote telemetry.** Timing logs are local JSONL files under `runs/`. Nothing is sent anywhere except the model and decision providers you configure.
- **No keys on disk.** Keys are read from environment variables at call time. Config files only name the variable. Logs record variable names, never values. Provider error messages are reduced to the error text.
- **Pinned dependencies.** Exact versions in `pyproject.toml`.

## What you should know

- Hiding is best effort, not a promise. A picture can hold something the rules or the text recognition miss: handwriting, tiny or unusual fonts, an unlabelled password, a balance outside a protected window. Pause or close Airborne before you sign in or bank.
- Names, email addresses, phone numbers and messages are not hidden: tasks need them. They go to the provider you choose. Google may use what its free tier receives to improve its products.
- Your voice cannot be filtered before it is transcribed. Speech-to-text is off until you name a provider.
- The macOS and Linux clients do not have the Windows picture masking. macOS covers password fields only.
- Screenshots of your screen are sent to the model provider you choose, and to the decision provider for risk and verification checks. Use a local server (`ollama:`, `lmstudio:`) if that is not acceptable.
- `runs/*.jsonl` contains the prompts, typed text and model output. Keep it private.
- Exclude apps from capture with `--exclude-app <bundle id>` (for example a password manager).
- Command line: grant Screen Recording, Accessibility and Input Monitoring only to the terminal you run it from. Mac app: grant Screen Recording, Accessibility and Microphone to Airborne itself (Input Monitoring only if macOS asks), not to a terminal.
