"""Regenerate the Rust gate's copy of the Python gate's patterns.

clients/brain/gate/src/pypatterns.rs holds the Python safety gate's regular
expressions as string constants, so the Rust port matches the same text.
Each constant's doc comment names the Python attribute it copies
(`airborne.safety.gate.NAME`). This script rewrites every constant whose
attribute exists from the Python gate, in the literal style the file already
uses, and leaves the others (kept copies of older patterns) alone.

    python scripts/gen_gate_patterns.py           rewrite the file
    python scripts/gen_gate_patterns.py --check   exit 1 if it is out of date

tests/test_gate_pattern_copy.py runs the check, so a change to a Python
pattern fails the suite until this is run.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TARGET = ROOT / "clients" / "brain" / "gate" / "src" / "pypatterns.rs"
DOC = re.compile(r"^/// `airborne\.safety\.gate\.(\w+)`")
CONST = re.compile(r"^pub const (\w+): &str = ")


def value(name: str) -> str | None:
    """The Python gate's `name` as pattern text, or None when it has none."""
    from airborne.safety import gate

    found = getattr(gate, name, None)
    if found is None:
        return None
    return found if isinstance(found, str) else found.pattern


def raw_literal(text: str) -> str:
    if '"#' in text:
        raise ValueError('a pattern holds "#, which a Rust r#"..."# literal cannot')
    return f'r#"{text}"#'


def escaped_literal(text: str) -> str:
    out = []
    for ch in text:
        if ch == "\\":
            out.append("\\\\")
        elif ch == '"':
            out.append('\\"')
        elif ch < " " or ch > "~":
            out.append(f"\\u{{{ord(ch):x}}}")
        else:
            out.append(ch)
    return '"' + "".join(out) + '"'


def end_of_literal(text: str, start: int) -> int:
    """Index just past the string literal that begins at `start`."""
    if text.startswith('r#"', start):
        return text.index('"#', start + 3) + 2
    i = start + 1
    while text[i] != '"':
        i += 2 if text[i] == "\\" else 1
    return i + 1


def regenerate(source: str) -> str:
    out, pos, name = [], 0, None
    lines = source.splitlines(keepends=True)
    offsets, at = [], 0
    for line in lines:
        offsets.append(at)
        at += len(line)
    for line, start in zip(lines, offsets):
        if start < pos:
            continue  # inside a literal already rewritten
        if m := DOC.match(line):
            name = m.group(1)
        elif (m := CONST.match(line)) and name:
            literal_at = start + m.end()
            end = end_of_literal(source, literal_at)
            new = value(name)
            if new is not None:
                style = raw_literal if source.startswith('r#"', literal_at) else escaped_literal
                out.append(source[pos:literal_at] + style(new))
                pos = end
            name = None
        elif not line.startswith("///"):
            name = None
    out.append(source[pos:])
    return "".join(out)


def main(argv: list[str]) -> int:
    sys.path.insert(0, str(ROOT / "src"))
    # Compared with \n line ends, written back with the file's own (a Windows
    # checkout has \r\n, also inside the multi-line patterns).
    on_disk = TARGET.read_bytes().decode("utf-8")
    newline = "\r\n" if "\r\n" in on_disk else "\n"
    current = on_disk.replace("\r\n", "\n")
    fresh = regenerate(current)
    if "--check" in argv:
        if fresh != current:
            print(
                f"{TARGET.relative_to(ROOT)} is out of date: run python scripts/gen_gate_patterns.py", file=sys.stderr
            )
            return 1
        return 0
    if fresh != current:
        TARGET.write_bytes(fresh.replace("\n", newline).encode("utf-8"))
        print(f"rewrote {TARGET.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
