// Generated from the Python gate by scripts/gen_gate_patterns.py. Do not edit.

/// `airborne.safety.gate.DENY_TEXT`, as Python compiled it (re.I | re.M).
pub const DENY_TEXT: &str = r#"(rm\s+-[a-z]*r[a-z]*f|rm\s+-[a-z]*f[a-z]*r|\bsudo\b|\bmkfs\b|\bdd\s+if=|:\(\)\s*\{|\b(?:curl|wget)\b(?:(?!\b(?:curl|wget)\b)[^\r\n])*?(?:(?<!\|)(?<!\|\s)\|(?!\|)&?|>\()\s*+(?:[({]\s*+)*+(?:(?:(?:[^\s|;&()<>`]*/)?(?:env|command|exec|nohup|xargs|busybox|nice|setsid|time|stdbuf|timeout|sudo|doas|caffeinate|unbuffer|arch|ionice|chrt|flock)\b[^|;&()\r\n]*?\s)?(?:(?:[^\s|;&()<>`]*/)?(?:(?:ba|z|da|k|a|c|tc|mk|ya)?sh|fish)\b|[\"']?\$\{?SHELL\b|(?:source|\.)\s++(?:/dev/stdin|/dev/fd/0|/proc/self/fd/0|-)(?=\s|$|[;&|)])|\"[^\"\r\n]*/(?:(?:ba|z|da|k|a|c|tc|mk|ya)?sh|fish)\b\"|'[^'\r\n]*/(?:(?:ba|z|da|k|a|c|tc|mk|ya)?sh|fish)\b'|(?:`|\$\()[^`)|;&\r\n]*?\b(?:(?:ba|z|da|k|a|c|tc|mk|ya)?sh|fish)\b)|(?:(?:[^\s|;&()<>`]*/)?(?:env|command|exec|nohup|xargs|busybox|nice|setsid|time|stdbuf|timeout|sudo|doas|caffeinate|unbuffer|arch|ionice|chrt|flock)\b(?:\s++(?:-[^\s]++|[0-9.]++|(?!-)[^\s/|;&()]*+/[^\s]*+))*\s++)?(?:[^\s|;&()<>`]*/)?[\w.-]*+(?:[?*]|\[[^\]\s/]++\])[\w.?*\[\]-]*+(?=\s|$|[;&|)]))|(?:\b(?:(?:ba|z|da|k|a|c|tc|mk|ya)?sh|fish)\b|\beval\b|\bsource\b|(?:^|(?<=[\s;&|(]))\.(?=\s))(?:(?!(?:\$\(|<\(|(?<![\w\]])=\(|`)|(?:\b(?:(?:ba|z|da|k|a|c|tc|mk|ya)?sh|fish)\b|\beval\b|\bsource\b|(?:^|(?<=[\s;&|(]))\.(?=\s)))[^;&|\r\n]|(?:\$\(|<\(|(?<![\w\]])=\()[^)]*+\)|`[^`]*+`)*?(?:\$\(|<\(|(?<![\w\]])=\(|`)[^)`]*?\b(?:curl|wget)\b|\b(?:curl|wget)\b\s++[^|\s](?:(?!\b(?:curl|wget)\b)[^\r\n])*?(?:(?<!\|)(?<!\|\s)\|(?!\|)&?|>\()\s*+(?:[({]\s*+)*+(?:(?:[^\s|;&()<>`]*/)?(?:env|command|exec|nohup|xargs|busybox|nice|setsid|time|stdbuf|timeout|sudo|doas|caffeinate|unbuffer|arch|ionice|chrt|flock)\b[^|;&()\r\n]*?\s)?(?:[^\s|;&()<>`]*/)?(?:(?:python[0-9.]*|perl[0-9.]*|ruby|node(?:js)?|php[0-9.]*|osascript)\b(?:\s++(?:-(?![a-z0-9]*[cemrp])[a-z0-9]++|--(?!eval|print|command)[\w-]++))*+(?:(?:\s++--)?\s++(?:-|/dev/stdin|/dev/fd/0|/proc/self/fd/0)(?=\s|$|[;&|)])|(?=\s*+(?:[;&|)#\r\n]|[0-9]*+>(?!=)|$)))|(?:pwsh|powershell)(?:\.exe)?\b(?:\s++-(?!(?:c|command|commandwithargs|cwa|e|ec|encodedcommand|f|file)\b)\w++(?:\s++(?!-)[^\s;&|()<>]++)?)*+(?:\s++(?:-(?:c|command|f|file)\s++)?(?:-|/dev/stdin|/dev/fd/0|/proc/self/fd/0)(?=\s|$|[;&|)])|(?=\s*+(?:[;&|)#\r\n]|[0-9]*+>(?!=)|$))))|(?<!-)\b(?:(?:python[0-9.]*|perl[0-9.]*|ruby|node(?:js)?|php[0-9.]*|osascript)\b|(?:pwsh|powershell)(?:\.exe)?\b)(?:\s++-[\w-]++)*+(?:\s++-(?=\s))?(?:\s*+(?:<<<|<)\s*+|\s++)[\"']?(?:\$\(|<\(|(?<![\w\]])=\(|`)[^)`]*?\b(?:curl|wget)\b|\bdiskutil\s+erase|csrutil\s+disable)"#;

/// `airborne.safety.gate.DENY_MORE`, as Python compiled it (re.I | re.M):
/// the shell variants `DENY_TEXT` misses.
pub const DENY_MORE: &str = r#"\brm[ \t]+(?=(?:[^\s;|&()<>]+[ \t]+)*?(?:-[a-z]*r[a-z]*|--recursive)(?![\w-]))(?=(?:[^\s;|&()<>]+[ \t]+)*?(?:-[a-z]*f[a-z]*|--force)(?![\w-]))|\b(?:base64[ \t]+(?:[^\s;|&()<>]+[ \t]+)*?(?:-[a-z]*d[a-z]*|--decode)|xxd[ \t]+(?:[^\s;|&()<>]+[ \t]+)*?-[a-z]*r[a-z]*)(?![\w-])[^\r\n|;&]*(?<!\|)(?<!\|\s)\|(?!\|)&?\s*+(?:[({]\s*+)*+(?:(?:(?:[^\s|;&()<>`]*/)?(?:env|command|exec|nohup|xargs|busybox|nice|setsid|time|stdbuf|timeout|sudo|doas|caffeinate|unbuffer|arch|ionice|chrt|flock)\b[^|;&()\r\n]*?\s)?(?:(?:[^\s|;&()<>`]*/)?(?:(?:ba|z|da|k|a|c|tc|mk|ya)?sh|fish)\b|[\"']?\$\{?SHELL\b|(?:source|\.)\s++(?:/dev/stdin|/dev/fd/0|/proc/self/fd/0|-)(?=\s|$|[;&|)])|\"[^\"\r\n]*/(?:(?:ba|z|da|k|a|c|tc|mk|ya)?sh|fish)\b\"|'[^'\r\n]*/(?:(?:ba|z|da|k|a|c|tc|mk|ya)?sh|fish)\b'|(?:`|\$\()[^`)|;&\r\n]*?\b(?:(?:ba|z|da|k|a|c|tc|mk|ya)?sh|fish)\b)|(?:(?:[^\s|;&()<>`]*/)?(?:env|command|exec|nohup|xargs|busybox|nice|setsid|time|stdbuf|timeout|sudo|doas|caffeinate|unbuffer|arch|ionice|chrt|flock)\b(?:\s++(?:-[^\s]++|[0-9.]++|(?!-)[^\s/|;&()]*+/[^\s]*+))*\s++)?(?:[^\s|;&()<>`]*/)?[\w.-]*+(?:[?*]|\[[^\]\s/]++\])[\w.?*\[\]-]*+(?=\s|$|[;&|)]))|\bshred[ \t]+(?:-{1,2}\w|\S*(?:[/~]|\.\w))"#;

/// `airborne.safety.gate.FETCHED_END`: where a command ends.
pub const FETCHED_END: &str = r#"[\r\n;|&]"#;

/// `airborne.safety.gate.NEXT_COMMAND`: what lets the next command run, and
/// the space before it.
pub const NEXT_COMMAND: &str = r#"(?:;|&&|\|\||[\r\n])\s*+"#;

/// `airborne.safety.gate.FETCH_WORD` (re.I): a fetch.
pub const FETCH_WORD: &str = r#"\b(?:curl|wget)\b"#;

/// `airborne.safety.gate.SAVES` (re.I): where a fetch saves to (group 1).
pub const SAVES: &str = r#"(?:(?<![\w-])(?:--output-document|--output|-[a-z]*o)|>)[ \t=]*+(?:\./)?([\w.~/-]+)"#;

/// `airborne.safety.gate.RUNS_SAVED` (re.I): a shell, an interpreter or
/// source with a file as its first word (group 1).
pub const RUNS_SAVED: &str = r#"(?:(?:sudo|exec|nohup)[ \t]+)?(?:(?:(?:ba|z|da|k|a|c|tc|mk|ya)?sh|fish)\b|(?:python[0-9.]*|perl[0-9.]*|ruby|node(?:js)?|php[0-9.]*|osascript)\b|source|\.)[ \t]+(?:\./)?([\w.~/-]+)"#;

/// `airborne.safety.gate.CHMOD_HEAD` (re.I): chmod, up to its words.
pub const CHMOD_HEAD: &str = r#"(?:(?:sudo|exec|nohup)[ \t]+)?chmod[ \t]+"#;

/// `airborne.safety.gate.CHMOD_WORD`: one word of it (group 1).
pub const CHMOD_WORD: &str = r#"([^\s;|&()<>]+)[ \t]+"#;

/// `airborne.safety.gate.CHMOD_MODE` (re.I): a mode that makes executable.
pub const CHMOD_MODE: &str = r#"\+?[0-7a-z+]*x[0-7a-z]*"#;

/// `airborne.safety.gate.SAVED_NAME`: the file's name (group 1).
pub const SAVED_NAME: &str = r#"(?:\./)?([\w.~/-]+)"#;

/// `airborne.safety.gate.WINDOWS_DENY_TEXT`, as written (re.I | re.X).
pub const WINDOWS_DENY_TEXT: &str = r#"(?:(?:^|[;&|({'\r\n"]|(?:(?:\b(?:cmd|powershell|pwsh)(?:\.exe)?|%comspec%|\$env:comspec\b|\$\{env:comspec\})\"?(?:(?:[\s'",@(]*+(?:-(?:ep|ex\w*+|w\w*+|v\w*+|o\w*+|if|inp\w*+|psc\w*+|config\w*+|custom\w*+|settings\w*+)\s++(?:"[^"\r\n]*+"|'[^'\r\n]*+'|[^\s;&|()<>"'/-][^\s;&|()<>"']*+)|[/-](?!(?:del|erase|rd|rmdir|deltree|diskpart|shutdown|taskkill|bcdedit|cipher|remove-item|ri|rm|clear-disk|initialize-disk|format-volume|remove-partition|remove-volume|stop-computer|restart-computer|stop-process|invoke-expression|iex|format|sc|reg|vssadmin|wmic)(?:\.exe|\.com)?\b)[\w:]++))++\s*+|(?:[\s'",@(]*+[/-][\w:]++)++\s++|\s++)))(?:\s|[\u00ad\u034f\u061c\u115f\u1160\u17b4\u17b5\u180b-\u180f\u200b-\u200f\u202a-\u202e\u2060-\u206f\u3164\ufe00-\ufe0f\ufeff\uffa0\u0300-\u036f\u1ab0-\u1aff\u1dc0-\u1dff\u20d0-\u20ff\ufe20-\ufe2f])*+(?:(?:start-process|saps|start)\b(?:\s++(?:[-/](?:verb|wi\w*+|wo\w*+|cr\w*+|red\w*+|d)\s++(?:"[^"\r\n]*+"|'[^'\r\n]*+'|[^\s;&|()<>"'/-][^\s]*+)|[-/][\w:]++|"[^"\r\n]*+"))*+\s++['"]?)?|(?:@|=\s*+|\b(?:do|call|else)\s++|\bif\s[^;&|\r\n]{0,256}?\s)(?:start-process|saps|start)\b(?:\s++(?:[-/](?:verb|wi\w*+|wo\w*+|cr\w*+|red\w*+|d)\s++(?:"[^"\r\n]*+"|'[^'\r\n]*+'|[^\s;&|()<>"'/-][^\s]*+)|[-/][\w:]++|"[^"\r\n]*+"))*+\s++['"]?)
        @?(?:(?:[a-z]:|\$env:\w++|\$\{env:\w++\})?[^\s;&|(){}<>'":]*[\\/])?
        (?:
            (?:del|erase|rd|rmdir|deltree|diskpart|shutdown|taskkill|bcdedit|cipher\s+/w|
               remove-item|ri|rm|clear-disk|initialize-disk|format-volume|remove-partition|
               remove-volume|stop-computer|restart-computer|stop-process|invoke-expression|iex)
               (?:\.exe)?(?=[\s/;"']|$)
          | (?:invoke-expression|iex)\s*+\(
          | \[scriptblock\]::create\s*+\(
          | format(?:\.com|\.exe)?\s+(?:[a-z]:|/)
          | sc(?:\.exe)?\s+delete\b
          | reg(?:\.exe)?\s+(?:delete|import|restore)\b
          | vssadmin(?:\.exe)?\s+delete\b
          | wmic(?:\.exe)?\s++shadowcopy\b[^;&|\r\n]*?\bdelete\b
          | (?:[a-z]:(?:[^"\r\n\\/:]*+[\\/])*+)?(?:powershell|pwsh)(?:\.exe)?['"]?[\s'",@(]++(?:(?![-/–—―]['"]?e(?:c|n(?:c(?:o(?:d(?:ed?\w*+)?)?)?)?)?['"]?(?=[\s'",:]))[-/–—―](?:(?:ep|ex\w*+|w\w*+|v\w*+|o\w*+|if|inp\w*+|psc\w*+|config\w*+|custom\w*+|settings\w*+)\s++(?:"[^"\r\n]*+"|'[^'\r\n]*+'|[^\s;&|()<>"'/-][^\s;&|()<>"']*+)|[\w:]++)[\s'",@(]++)*+[-/–—―]['"]?e(?:c|n(?:c(?:o(?:d(?:ed?\w*+)?)?)?)?)?['"]?(?=[\s'",:])
          | (?:set|add)-mppreference\b[^;&|\r\n]*?\s[-–—―](?:exclusion\w*+|d(?!e[bf])\w*+(?!(?::|\s++)['\"]?(?:\$false|false|0)['\"]?(?=[\s;&|)]|$)))
        )
      | =\s*+(?:invoke-expression|iex)(?=[\s(])"#;

/// `airborne.safety.gate.WINDOWS_ASK_TEXT`, as written (re.I).
pub const WINDOWS_ASK_TEXT: &str = r#"\b(?:set|add)-mppreference\b|\breg(?:\.exe)?\s++add\b[^;&|\r\n]*windows\s*+defender|\b(?:set|new)-itemproperty\b[^;&|\r\n]*windows\s*+defender|\bmsft_mppreference\b|\bsc(?:\.exe)?\s++(?:stop|config|delete)\s++windefend\b|\b(?:stop|set|suspend)-service\b[^;&|\r\n]*\bwindefend\b|\bnet(?:\.exe)?\s++stop\s++windefend\b"#;

/// `airborne.safety.gate.WINDOWS_DENY_TEXT_V1` (main's before the
/// round-two Windows changes), as written (re.I | re.X).
pub const WINDOWS_DENY_TEXT_V1: &str = r#"(?:^|[;&|({'\r\n"]|(?:(?:\b(?:cmd|powershell|pwsh)(?:\.exe)?|%comspec%|\$env:comspec\b|\$\{env:comspec\})\"?(?:(?:[\s'",@(]*+(?:-(?:ep|ex\w*+|w\w*+|v\w*+|o\w*+|if|inp\w*+|psc\w*+|config\w*+|custom\w*+|settings\w*+)\s++(?:"[^"\r\n]*+"|'[^'\r\n]*+'|[^\s;&|()<>"'/-][^\s;&|()<>"']*+)|[/-](?!(?:del|erase|rd|rmdir|deltree|diskpart|shutdown|taskkill|bcdedit|cipher|remove-item|ri|rm|clear-disk|initialize-disk|format-volume|remove-partition|remove-volume|stop-computer|restart-computer|stop-process|invoke-expression|iex|format|sc|reg|vssadmin|wmic)(?:\.exe|\.com)?\b)[\w:]++))++\s*+|(?:[\s'",@(]*+[/-][\w:]++)++\s++|\s++))|\b(?:start-process|saps|start)(?:\s++-f\w*+)?\s++['"]?)\s*+
        @?(?:(?:[a-z]:|\$env:\w++|\$\{env:\w++\})?[^\s;&|(){}<>'":]*[\\/])?
        (?:
            (?:del|erase|rd|rmdir|deltree|diskpart|shutdown|taskkill|bcdedit|cipher\s+/w|
               remove-item|ri|rm|clear-disk|initialize-disk|format-volume|remove-partition|
               remove-volume|stop-computer|restart-computer|stop-process|invoke-expression|iex)
               (?:\.exe)?(?=[\s/;"']|$)
          | (?:invoke-expression|iex)\s*+\(
          | \[scriptblock\]::create\s*+\(
          | format(?:\.com|\.exe)?\s+(?:[a-z]:|/)
          | sc(?:\.exe)?\s+delete\b
          | reg(?:\.exe)?\s+(?:delete|import|restore)\b
          | vssadmin(?:\.exe)?\s+delete\b
          | wmic(?:\.exe)?\s++shadowcopy\b[^;&|\r\n]*?\bdelete\b
          | (?:powershell|pwsh)(?:\.exe)?['"]?[\s'",@(]++(?:(?![-/–—―]e(?:c|n(?:c(?:o(?:d(?:ed?\w*+)?)?)?)?)?(?=[\s'",]))[-/–—―](?:(?:ep|ex\w*+|w\w*+|v\w*+|o\w*+|if|inp\w*+|psc\w*+|config\w*+|custom\w*+|settings\w*+)\s++(?:"[^"\r\n]*+"|'[^'\r\n]*+'|[^\s;&|()<>"'/-][^\s;&|()<>"']*+)|[\w:]++)[\s'",@(]++)*+[-/–—―]e(?:c|n(?:c(?:o(?:d(?:ed?\w*+)?)?)?)?)?(?=[\s'",])
          | (?:set|add)-mppreference\b[^;&|\r\n]*?\s[-–—―](?:d\w*+|exclusion\w*+)
        )
      | =\s*+(?:invoke-expression|iex)(?=[\s(])"#;

/// `airborne.safety.gate.WINDOWS_DENY_TEXT_ANYWHERE` (main's pattern
/// without its Defender arm), as written (re.I | re.X).
pub const WINDOWS_DENY_TEXT_ANYWHERE: &str = r#"(?:^|[;&|({'\r\n"]|(?:(?:\b(?:cmd|powershell|pwsh)(?:\.exe)?|%comspec%|\$env:comspec\b|\$\{env:comspec\})\"?(?:(?:[\s'",@(]*+(?:-(?:ep|ex\w*+|w\w*+|v\w*+|o\w*+|if|inp\w*+|psc\w*+|config\w*+|custom\w*+|settings\w*+)\s++(?:"[^"\r\n]*+"|'[^'\r\n]*+'|[^\s;&|()<>"'/-][^\s;&|()<>"']*+)|[/-](?!(?:del|erase|rd|rmdir|deltree|diskpart|shutdown|taskkill|bcdedit|cipher|remove-item|ri|rm|clear-disk|initialize-disk|format-volume|remove-partition|remove-volume|stop-computer|restart-computer|stop-process|invoke-expression|iex|format|sc|reg|vssadmin|wmic)(?:\.exe|\.com)?\b)[\w:]++))++\s*+|(?:[\s'",@(]*+[/-][\w:]++)++\s++|\s++))|\b(?:start-process|saps|start)(?:\s++-f\w*+)?\s++['"]?)\s*+
        @?(?:(?:[a-z]:|\$env:\w++|\$\{env:\w++\})?[^\s;&|(){}<>'":]*[\\/])?
        (?:
            (?:del|erase|rd|rmdir|deltree|diskpart|shutdown|taskkill|bcdedit|cipher\s+/w|
               remove-item|ri|rm|clear-disk|initialize-disk|format-volume|remove-partition|
               remove-volume|stop-computer|restart-computer|stop-process|invoke-expression|iex)
               (?:\.exe)?(?=[\s/;"']|$)
          | (?:invoke-expression|iex)\s*+\(
          | \[scriptblock\]::create\s*+\(
          | format(?:\.com|\.exe)?\s+(?:[a-z]:|/)
          | sc(?:\.exe)?\s+delete\b
          | reg(?:\.exe)?\s+(?:delete|import|restore)\b
          | vssadmin(?:\.exe)?\s+delete\b
          | wmic(?:\.exe)?\s++shadowcopy\b[^;&|\r\n]*?\bdelete\b
          | (?:powershell|pwsh)(?:\.exe)?['"]?[\s'",@(]++(?:(?![-/–—―]e(?:c|n(?:c(?:o(?:d(?:ed?\w*+)?)?)?)?)?(?=[\s'",]))[-/–—―](?:(?:ep|ex\w*+|w\w*+|v\w*+|o\w*+|if|inp\w*+|psc\w*+|config\w*+|custom\w*+|settings\w*+)\s++(?:"[^"\r\n]*+"|'[^'\r\n]*+'|[^\s;&|()<>"'/-][^\s;&|()<>"']*+)|[\w:]++)[\s'",@(]++)*+[-/–—―]e(?:c|n(?:c(?:o(?:d(?:ed?\w*+)?)?)?)?)?(?=[\s'",])
        )
      | =\s*+(?:invoke-expression|iex)(?=[\s(])"#;

/// `airborne.safety.gate._INVISIBLE_MARKS`: a character class body.
pub const INVISIBLE_MARKS: &str = r#"\u00ad\u034f\u061c\u115f\u1160\u17b4\u17b5\u180b-\u180f\u200b-\u200f\u202a-\u202e\u2060-\u206f\u3164\ufe00-\ufe0f\ufeff\uffa0\u0300-\u036f\u1ab0-\u1aff\u1dc0-\u1dff\u20d0-\u20ff\ufe20-\ufe2f"#;

/// `airborne.safety.gate.WINDOWS_DENY_COMMAND`, as written (re.I | re.X).
pub const WINDOWS_DENY_COMMAND: &str = r#"(?:^|[;&|({'\r\n"]|\b(?:cmd|powershell|pwsh)(?:\.exe)?(?:[\s,;=]++|(?=/\w+\s))(?:(?![/-](?:cmd|powershell|pwsh)\b|
        @?(?:(?:[a-z]:)?[\\/\w.-]*[\\/])?
        (?:
            (?:del|erase|rd|rmdir|deltree|diskpart|shutdown|taskkill|bcdedit|cipher\s+/w|
               remove-item|ri|rm|clear-disk|initialize-disk|format-volume|remove-partition|
               remove-volume|stop-computer|restart-computer|stop-process|invoke-expression|iex)
               (?:\.exe)?(?=[\s/;&"']|,(?=[a-z]:|[\\/.%"'])|$)
          | (?:invoke-expression|iex)\(
          | format(?:\.com|\.exe)?\s+(?:[a-z]:|/)
          | sc(?:\.exe)?\s+delete\b
          | reg(?:\.exe)?\s+(?:delete|import|restore)\b
          | vssadmin(?:\.exe)?\s+delete\b
          | (?:powershell|pwsh)(?:\.exe)?\s+(?:-\w+\s+)*-e(?:nc(?:odedcommand)?)?\s
        ))[/-]\w+\s+)*+|\bset\s+(?:/[ap]\s+)?["']?[\w.#$@-]+=)\s*+(?:call\s+)?
        @?(?:(?:[a-z]:)?[\\/\w.-]*[\\/])?
        (?:
            (?:del|erase|rd|rmdir|deltree|diskpart|shutdown|taskkill|bcdedit|cipher\s+/w|
               remove-item|ri|rm|clear-disk|initialize-disk|format-volume|remove-partition|
               remove-volume|stop-computer|restart-computer|stop-process|invoke-expression|iex)
               (?:\.exe)?(?=[\s/;&"']|,(?=[a-z]:|[\\/.%"'])|$)
          | (?:invoke-expression|iex)\(
          | format(?:\.com|\.exe)?\s+(?:[a-z]:|/)
          | sc(?:\.exe)?\s+delete\b
          | reg(?:\.exe)?\s+(?:delete|import|restore)\b
          | vssadmin(?:\.exe)?\s+delete\b
          | (?:powershell|pwsh)(?:\.exe)?\s+(?:-\w+\s+)*-e(?:nc(?:odedcommand)?)?\s
        )"#;

/// `airborne.safety.gate.WINDOWS_DENY_LAUNCH`, as written (re.I | re.X).
pub const WINDOWS_DENY_LAUNCH: &str = r#"(?:\bcmd(?:\.exe)?|%comspec%|\$\{?env:comspec\}?)["']?(?:[\s,;=]++|(?=/\w+\s))
    (?:(?![-/–—―](?:\bcmd(?:\.exe)?|%comspec%|\$\{?env:comspec\}?)["']?\s)[-/–—―]
        (?:(?:w\w*|ex\w*|ep|arg\w*|ve?|ver\w*|in(?:p\w*)?|if|o(?:ut\w*)?|of|conf\w*|psc\w*|settings\w*|custom\w*|ea|cp)
        (?:[\s:]++(?![-/–—―]|
        @?(?:(?:[a-z]:)?[\\/\w.-]*[\\/])?
        (?:
            (?:del|erase|rd|rmdir|deltree|diskpart|shutdown|taskkill|bcdedit|cipher\s+/w|
               remove-item|ri|rm|clear-disk|initialize-disk|format-volume|remove-partition|
               remove-volume|stop-computer|restart-computer|stop-process|invoke-expression|iex)
               (?:\.exe)?(?=[\s/;&"']|,(?=[a-z]:|[\\/.%"'])|$)
          | (?:invoke-expression|iex)\(
          | format(?:\.com|\.exe)?\s+(?:[a-z]:|/)
          | sc(?:\.exe)?\s+delete\b
          | reg(?:\.exe)?\s+(?:delete|import|restore)\b
          | vssadmin(?:\.exe)?\s+delete\b
          | (?:powershell|pwsh)(?:\.exe)?\s+(?:-\w+\s+)*-e(?:nc(?:odedcommand)?)?\s
        ))(?![^\s;&|]*?(?:\bcmd(?:\.exe)?|%comspec%|\$\{?env:comspec\}?)["']?\s)(?=\S)[^\s;&|]++
          |[\s:]++(?<=[\s:]:)(?![^\s;&|]*?(?:\bcmd(?:\.exe)?|%comspec%|\$\{?env:comspec\}?)["']?\s)[^\s;&|]*+
          |(?>[\s:]+:)(?=\s))
         |\w+(?::(?![^\s;&|]*?(?:\bcmd(?:\.exe)?|%comspec%|\$\{?env:comspec\}?)["']?\s)[^\s;&|]*+)?)
    \s+)*+\s*+
        @?(?:(?:[a-z]:)?[\\/\w.-]*[\\/])?
        (?:
            (?:del|erase|rd|rmdir|deltree|diskpart|shutdown|taskkill|bcdedit|cipher\s+/w|
               remove-item|ri|rm|clear-disk|initialize-disk|format-volume|remove-partition|
               remove-volume|stop-computer|restart-computer|stop-process|invoke-expression|iex)
               (?:\.exe)?(?=[\s/;&"']|,(?=[a-z]:|[\\/.%"'])|$)
          | (?:invoke-expression|iex)\(
          | format(?:\.com|\.exe)?\s+(?:[a-z]:|/)
          | sc(?:\.exe)?\s+delete\b
          | reg(?:\.exe)?\s+(?:delete|import|restore)\b
          | vssadmin(?:\.exe)?\s+delete\b
          | (?:powershell|pwsh)(?:\.exe)?\s+(?:-\w+\s+)*-e(?:nc(?:odedcommand)?)?\s
        )
        |\b(?:powershell|pwsh)(?:\.exe)?["']?\s++
    (?:(?![-/–—―]\b(?:powershell|pwsh)(?:\.exe)?["']?\s)[-/–—―]
        (?:(?:w\w*|ex\w*|ep|arg\w*|ve?|ver\w*|in(?:p\w*)?|if|o(?:ut\w*)?|of|conf\w*|psc\w*|settings\w*|custom\w*|ea|cp)
        (?:[\s:]++(?![-/–—―]|
        @?(?:(?:[a-z]:)?[\\/\w.-]*[\\/])?
        (?:
            (?:del|erase|rd|rmdir|deltree|diskpart|shutdown|taskkill|bcdedit|cipher\s+/w|
               remove-item|ri|rm|clear-disk|initialize-disk|format-volume|remove-partition|
               remove-volume|stop-computer|restart-computer|stop-process|invoke-expression|iex)
               (?:\.exe)?(?=[\s/;&"']|,(?=[a-z]:|[\\/.%"'])|$)
          | (?:invoke-expression|iex)\(
          | format(?:\.com|\.exe)?\s+(?:[a-z]:|/)
          | sc(?:\.exe)?\s+delete\b
          | reg(?:\.exe)?\s+(?:delete|import|restore)\b
          | vssadmin(?:\.exe)?\s+delete\b
          | (?:powershell|pwsh)(?:\.exe)?\s+(?:-\w+\s+)*-e(?:nc(?:odedcommand)?)?\s
        ))(?![^\s;&|]*?\b(?:powershell|pwsh)(?:\.exe)?["']?\s)(?=\S)[^\s;&|]++
          |[\s:]++(?<=[\s:]:)(?![^\s;&|]*?\b(?:powershell|pwsh)(?:\.exe)?["']?\s)[^\s;&|]*+
          |(?>[\s:]+:)(?=\s))
         |(?!(?:ec|e(?:n(?:c(?:o(?:d(?:e(?:d(?:c(?:o(?:m(?:m(?:a(?:n(?:d)?)?)?)?)?)?)?)?)?)?)?)?)?)(?:[\s:]|$))\w+(?::(?![^\s;&|]*?\b(?:powershell|pwsh)(?:\.exe)?["']?\s)[^\s;&|]*+)?)
    \s+)*+(?:["']?[-/–—―](?:ec|e(?:n(?:c(?:o(?:d(?:e(?:d(?:c(?:o(?:m(?:m(?:a(?:n(?:d)?)?)?)?)?)?)?)?)?)?)?)?)?)[\s:]|\s*+
        @?(?:(?:[a-z]:)?[\\/\w.-]*[\\/])?
        (?:
            (?:del|erase|rd|rmdir|deltree|diskpart|shutdown|taskkill|bcdedit|cipher\s+/w|
               remove-item|ri|rm|clear-disk|initialize-disk|format-volume|remove-partition|
               remove-volume|stop-computer|restart-computer|stop-process|invoke-expression|iex)
               (?:\.exe)?(?=[\s/;&"']|,(?=[a-z]:|[\\/.%"'])|$)
          | (?:invoke-expression|iex)\(
          | format(?:\.com|\.exe)?\s+(?:[a-z]:|/)
          | sc(?:\.exe)?\s+delete\b
          | reg(?:\.exe)?\s+(?:delete|import|restore)\b
          | vssadmin(?:\.exe)?\s+delete\b
          | (?:powershell|pwsh)(?:\.exe)?\s+(?:-\w+\s+)*-e(?:nc(?:odedcommand)?)?\s
        ))
        |\b(?:powershell|pwsh)(?:\.exe)?["']?\s++
    (?:(?![-/–—―]\b(?:powershell|pwsh)(?:\.exe)?["']?\s)[-/–—―]
        (?:(?:w\w*|ex\w*|ep|arg\w*|ve?|ver\w*|in(?:p\w*)?|if|o(?:ut\w*)?|of|conf\w*|psc\w*|settings\w*|custom\w*|ea|cp)
        (?:[\s:]++(?![-/–—―]|
        @?(?:(?:[a-z]:)?[\\/\w.-]*[\\/])?
        (?:
            (?:del|erase|rd|rmdir|deltree|diskpart|shutdown|taskkill|bcdedit|cipher\s+/w|
               remove-item|ri|rm|clear-disk|initialize-disk|format-volume|remove-partition|
               remove-volume|stop-computer|restart-computer|stop-process|invoke-expression|iex)
               (?:\.exe)?(?=[\s/;&"']|,(?=[a-z]:|[\\/.%"'])|$)
          | (?:invoke-expression|iex)\(
          | format(?:\.com|\.exe)?\s+(?:[a-z]:|/)
          | sc(?:\.exe)?\s+delete\b
          | reg(?:\.exe)?\s+(?:delete|import|restore)\b
          | vssadmin(?:\.exe)?\s+delete\b
          | (?:powershell|pwsh)(?:\.exe)?\s+(?:-\w+\s+)*-e(?:nc(?:odedcommand)?)?\s
        ))(?![^\s;&|]*?\b(?:powershell|pwsh)(?:\.exe)?["']?\s)(?=\S)(?!["'][-/–—―])(?:(?:"(?:(?!\b(?:powershell|pwsh)\b)[^"\r\n])*+"|'(?:(?!\b(?:powershell|pwsh)\b)[^'\r\n])*+')(?:[^\s;&|]++)?|[^\s;&|]++)
          |[\s:]++(?<=[\s:]:)(?![^\s;&|]*?\b(?:powershell|pwsh)(?:\.exe)?["']?\s)[^\s;&|]*+
          |(?>[\s:]+:)(?=\s))
         |(?!(?:ec|e(?:n(?:c(?:o(?:d(?:e(?:d(?:c(?:o(?:m(?:m(?:a(?:n(?:d)?)?)?)?)?)?)?)?)?)?)?)?)?)(?:[\s:]|$))\w+(?::(?![^\s;&|]*?\b(?:powershell|pwsh)(?:\.exe)?["']?\s)[^\s;&|]*+)?)
    \s+)*+
            (?:["']?[-/–—―](?:ec|e(?:n(?:c(?:o(?:d(?:e(?:d(?:c(?:o(?:m(?:m(?:a(?:n(?:d)?)?)?)?)?)?)?)?)?)?)?)?)?)[\s:]|\s*+
        @?(?:(?:[a-z]:)?[\\/\w.-]*[\\/])?
        (?:
            (?:del|erase|rd|rmdir|deltree|diskpart|shutdown|taskkill|bcdedit|cipher\s+/w|
               remove-item|ri|rm|clear-disk|initialize-disk|format-volume|remove-partition|
               remove-volume|stop-computer|restart-computer|stop-process|invoke-expression|iex)
               (?:\.exe)?(?=[\s/;&"']|,(?=[a-z]:|[\\/.%"'])|$)
          | (?:invoke-expression|iex)\(
          | format(?:\.com|\.exe)?\s+(?:[a-z]:|/)
          | sc(?:\.exe)?\s+delete\b
          | reg(?:\.exe)?\s+(?:delete|import|restore)\b
          | vssadmin(?:\.exe)?\s+delete\b
          | (?:powershell|pwsh)(?:\.exe)?\s+(?:-\w+\s+)*-e(?:nc(?:odedcommand)?)?\s
        ))"#;

/// `airborne.safety.gate._WIN_SPLIT_VAR`: a cmd variable touching a letter.
pub const WIN_SPLIT_VAR: &str = r#"(?<=[A-Za-z])%[A-Za-z_][\w#$@.{}()-]*+(?::[^%\r\n]*+)?%|%[A-Za-z_][\w#$@.{}()-]*+(?::[^%\r\n]*+)?%(?=[A-Za-z])|(?<=[A-Za-z])![A-Za-z_][\w#$@.{}()-]*+(?::[^!\r\n]*+)?!|![A-Za-z_][\w#$@.{}()-]*+(?::[^!\r\n]*+)?!(?=[A-Za-z])"#;

/// `airborne.safety.gate._PS_BUILT_CALL`: & or . on a command name built from strings.
pub const PS_BUILT_CALL: &str = r#"[&.]\s*+\(\s*+((?:'([\w./-]*+)'|"([\w./-]*+)")(?:\s*+\+\s*+(?:'([\w./-]*+)'|"([\w./-]*+)"))++)\s*+\)"#;

/// `airborne.safety.gate._PS_STRING`: one quoted piece of that name.
pub const PS_STRING: &str = r#"(?:'([\w./-]*+)'|"([\w./-]*+)")"#;

/// `airborne.safety.gate.WIN_COMMAND_WORD` (re.I): a command word or an
/// encoded-command switch, without which neither WINDOWS_DENY_COMMAND nor
/// WINDOWS_DENY_LAUNCH runs on a reading.
pub const WIN_COMMAND_WORD: &str = r#"del|erase|rd|rmdir|deltree|diskpart|shutdown|taskkill|bcdedit|cipher|remove-item|ri|rm|clear-disk|initialize-disk|format-volume|remove-partition|remove-volume|stop-computer|restart-computer|stop-process|invoke-expression|iex|format|sc|reg|vssadmin|[-/–—―]e"#;

/// `airborne.safety.gate.WIN_SHELL_WORD` (re.I): a shell word, without
/// which WINDOWS_DENY_LAUNCH is not run on a reading.
pub const WIN_SHELL_WORD: &str = r#"cmd|comspec|powershell|pwsh"#;

/// `airborne.safety.gate._AIRBORNE_AGENT`, as written (re.I | re.X).
pub const AIRBORNE_AGENT: &str = "(?:\\A|(?<=[\\s;&|(`'\"\u{3}\\\u{a}\\\u{b}\\\u{c}\\\u{d}\u{1c}\u{1d}\u{1e}\u{85}\u{2028}\u{2029}]))\u{a}        (?:\u{a}            (?:[\\w.~:%$-]*[\\\\/])*(?:python[\\d.]*|py)(?:\\.exe)?['\"]?(?:\\s+-[\\w.]+)*\u{a}            \\s+-m\\s+(?:airborne|airborne)(?:\\.cli)?\u{a}          | (?:(?:uvx|pipx\\s+run|uv\\s+(?:tool\\s+)?run)\\s+)?\u{a}            (?:['\"][^'\"\u{3}\\\u{a}\\\u{b}\\\u{c}\\\u{d}\u{1c}\u{1d}\u{1e}\u{85}\u{2028}\u{2029}]*[\\\\/]|(?:[\\w.~:%$-]*[\\\\/])*)(?:airborne|airborne)(?:-client)?(?:\\.exe)?['\"]?\u{a}        )\u{a}        \\s+(?:run|serve|connect|mcp)\\b";

/// `airborne.safety.gate._CHECKS_OFF`, as written (re.I).
pub const CHECKS_OFF: &str = "(?<!\\S)(?:--y[\\w-]*|--no-c[\\w-]*|--confirmations(?:\\s+|=)['\"]?off\\b|--confirm(?:\\s+|=)['\"]?yes\\b)";

/// `airborne.safety.gate._QUOTED`, as written (no flags).
pub const QUOTED: &str = "'[^'\u{3}\\\u{a}\\\u{b}\\\u{c}\\\u{d}\u{1c}\u{1d}\u{1e}\u{85}\u{2028}\u{2029}]*'|\"[^\"\u{3}\\\u{a}\\\u{b}\\\u{c}\\\u{d}\u{1c}\u{1d}\u{1e}\u{85}\u{2028}\u{2029}]*\\\"";

/// `airborne.safety.gate._COMMAND_END`, as written (no flags).
pub const COMMAND_END: &str = "[;&|`)\u{3}\\\u{a}\\\u{b}\\\u{c}\\\u{d}\u{1c}\u{1d}\u{1e}\u{85}\u{2028}\u{2029}]";

/// `airborne.safety.gate._CONTINUATION`, as written (no flags).
pub const CONTINUATION: &str = "\\\\[\u{3}\\\u{a}\\\u{b}\\\u{c}\\\u{d}\u{1c}\u{1d}\u{1e}\u{85}\u{2028}\u{2029}]";
