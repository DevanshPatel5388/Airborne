"""Which providers and deciders a caller may pick (public #957).

An MCP caller can name a provider or a decider for a task (`airborne_run_task`),
and the session client names the Live provider (`live.start`). Both choose
where screen frames and the microphone go, so the brain checks them against
the user's own configuration instead of taking the caller's word:

- the spec the brain itself runs with (`provider`, `decider`,
  `live_provider`), from the user's config, the environment or the launch
  flags;
- the specs the user lists in `allowed_providers` / `allowed_deciders`
  (user config or environment only: a cloned repo's config cannot add any,
  config.CWD_CONFIG_UNTRUSTED). An entry without a model (`openrouter`)
  allows any model of that vendor, and `*` allows any spec (the user opts
  out of the check);
- local ones that send nothing off this computer: the scripted `fake`
  provider, and self-hosted servers (Ollama, LM Studio, vLLM,
  OpenAI-compatible, Nemotron) whose configured address is loopback.

A decider is also the safety check, so "sends nothing" is not enough for it:
a caller may not pick a weaker one than the user runs. The offline keyword
check (`local`) is allowed only when the user's own decider is that check or
the user listed it, and the test stub `fake`, which scores everything as no
risk, only when the user configured or listed it.

Anything else is refused with a ValueError that says what is allowed. It is
never replaced by another backend.
"""

from __future__ import annotations

from urllib.parse import urlsplit

from ..config import Config, _is_loopback, split_spec

# Deciders that never call out: the offline keyword check and the test fake.
OFFLINE_DECIDERS = frozenset({"local", "heuristic", "none", "fake"})
# Providers that replay a script and send nothing anywhere.
OFFLINE_PROVIDERS = frozenset({"fake"})
# Vendors that talk to a server the user runs: local only when its configured
# address is loopback (Config.base_url, which the user config sets).
SELF_HOSTED = frozenset({"openai-compatible", "ollama", "lmstudio", "vllm", "nemotron"})


def _loopback_server(cfg: Config, vendor: str) -> bool:
    try:
        url = cfg.base_url(vendor)
    except ValueError:
        return False
    if not url and vendor == "nemotron":
        url = "http://127.0.0.1:8000/v1"  # decide/nemotron.py's default
    return _is_loopback(urlsplit(url).hostname)


def is_local(kind: str, spec: str, cfg: Config) -> bool:
    """True when `spec` keeps everything on this computer."""
    vendor, rest = split_spec(spec)
    if kind == "decider":
        if vendor in OFFLINE_DECIDERS:
            return True
        if vendor == "structured":  # structured:<provider spec>
            return bool(rest) and is_local("provider", rest, cfg)
        return vendor in SELF_HOSTED and _loopback_server(cfg, vendor)
    if vendor in OFFLINE_PROVIDERS:
        return True
    return vendor in SELF_HOSTED and _loopback_server(cfg, vendor)


# Speech-to-text that sends no audio anywhere: the scripted fake, and "off"
# (push to talk refused, audio/stt.py SpeechOff).
OFFLINE_STT = frozenset({"fake", "off"})


def stt_is_local(spec: str, cfg: Config) -> bool:
    """True when speech-to-text `spec` keeps the voice on this computer."""
    from ..audio import local_speech
    from ..audio.stt import LOCAL_VENDOR

    vendor, _ = split_spec(spec)
    if vendor in OFFLINE_STT or vendor == LOCAL_VENDOR or local_speech.is_local(spec):
        # whisper-local only ever talks to a loopback server (stt.loopback_url).
        return True
    return vendor == "openai-compatible" and _loopback_server(cfg, vendor)


def keep_local(cfg: Config) -> list[str]:
    """A planner on this computer keeps every job on it (public #1220).

    With Ollama, LM Studio, vLLM or another loopback server as the planner,
    the default safety checker (an OpenAI model) and the default speech-to-text
    (OpenAI) are not used just because a key for them is in the environment.
    The safety check falls back to the offline 'local' checker, and push to
    talk is off until a speech model on this computer is picked. A job the user
    named (config file, AIRBORNE_* variable or flag, `cfg.named`) keeps
    what they named. Changes `cfg`; returns what it changed, in plain words.
    """
    if not is_local("provider", cfg.provider, cfg):
        return []
    return keep_unnamed_local(
        cfg, f"your model {cfg.provider} runs on this computer", "Settings > Voice, or --stt parakeet:v3"
    )


def keep_unnamed_local(cfg: Config, why: str, voice_hint: str = "--stt parakeet:v3") -> list[str]:
    """The safety check and speech-to-text the user did not name stay on this
    computer: the offline 'local' checker, and push to talk off. Used by
    keep_local, and by `serve --only-named-hosted` (the Windows client's
    bundled brain, which inherits the shell's keys: a key in the environment
    alone never sends anything to that company). `why` starts each note.
    Changes `cfg`; returns what it changed, in plain words.
    """
    notes = []
    if "decider" not in cfg.named and not is_local("decider", cfg.decider, cfg):
        notes.append(
            f"{why}, so the safety check uses the offline 'local' "
            f"checker instead of {cfg.decider} (set decider to choose a hosted one)"
        )
        cfg.decider = "local"
    if "stt" not in cfg.named and not stt_is_local(cfg.stt, cfg):
        notes.append(
            f"{why}, so push to talk does not send your voice to "
            f"{cfg.stt}: pick a speech model on this computer ({voice_hint}), "
            "or set stt to choose a hosted one"
        )
        cfg.stt = "off"
    return notes


def remote_hosts(cfg: Config) -> list[str]:
    """Hosts off this computer that the brain's self-hosted model servers
    (planner, safety check, speech-to-text) are configured at, for
    `session.created.remote_hosts`: lowercase host names, at most 8. A
    client cannot know them (the addresses are in the brain's config), and
    without them it says a model on a remote gateway stays on this computer."""
    hosts: list[str] = []
    for spec in (cfg.provider, cfg.decider, cfg.stt):
        vendor, rest = split_spec(spec if isinstance(spec, str) else "")
        if vendor == "structured":  # structured:<provider spec>
            vendor = split_spec(rest)[0]
        if vendor not in SELF_HOSTED:
            continue
        url = cfg.base_url_unchecked(vendor)
        try:
            host = (urlsplit(url).hostname or "").lower().rstrip(".")
        except ValueError:
            host = ""
        if host and not _is_loopback(host) and host not in hosts and len(host) <= 253:
            hosts.append(host)
    return hosts[:8]


def _same(spec: str, allowed: str) -> bool:
    if allowed.strip() == "*":
        return True
    vendor, rest = split_spec(spec)
    a_vendor, a_rest = split_spec(allowed)
    if not a_vendor or vendor != a_vendor:
        return False
    return not a_rest or rest == a_rest


def configured(kind: str, cfg: Config) -> list[str]:
    """The specs the user chose for `kind`: provider, decider or live provider."""
    if kind == "decider":
        return [cfg.decider, *cfg.allowed_deciders]
    if kind == "live provider":
        return [cfg.live_provider, *cfg.allowed_providers]
    return [cfg.provider, *cfg.allowed_providers]


# The offline keyword check under its three names: the same strength.
KEYWORD_DECIDERS = OFFLINE_DECIDERS - {"fake"}


def weakens(spec: str, cfg: Config) -> bool:
    """True when decider `spec` checks less than the one the user runs: the
    test stub (also behind `structured:fake:...`), or the offline keyword
    check in place of a decider that is not it."""
    vendor, rest = split_spec(spec)
    if vendor == "fake" or (vendor == "structured" and split_spec(rest)[0] in OFFLINE_PROVIDERS):
        return True
    return vendor in KEYWORD_DECIDERS and split_spec(cfg.decider)[0] not in KEYWORD_DECIDERS


def check(kind: str, spec: object, cfg: Config) -> str:
    """`spec` if the user configured it or it is local, else ValueError. A
    local decider that would weaken the safety check is not enough: the user
    must have configured or listed it (`weakens`)."""
    if not isinstance(spec, str) or not spec.strip() or len(spec) > 256:
        raise ValueError(f"invalid {kind}")
    spec = spec.strip()
    allowed = [s for s in configured(kind, cfg) if isinstance(s, str) and s.strip()]
    if any(_same(spec, a) for a in allowed):
        return spec
    if kind == "decider" and weakens(spec, cfg):
        raise ValueError(
            f"decider {spec!r} is not allowed: it would weaken the safety check you run ({cfg.decider!r}). "
            "A caller can choose only a decider you configured or listed in allowed_deciders"
        )
    if is_local(kind, spec, cfg):
        return spec
    setting = "allowed_deciders" if kind == "decider" else "allowed_providers"
    raise ValueError(
        f"{kind} {spec!r} is not allowed: a caller can choose only {', '.join(repr(a) for a in allowed)}"
        f" (add others to {setting} in your config) or one that stays on this computer"
    )
