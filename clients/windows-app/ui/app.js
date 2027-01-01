'use strict';
// One page for every window: <body data-page>. The app sends its state, the
// page draws it and sends back what was clicked. No network, no storage.
const page = document.body.dataset.page, root = document.getElementById('root');
const host = window.chrome && window.chrome.webview;
const send = m => host ? host.postMessage(m) : (window.sent = window.sent || []).push(m);
const esc = s => String(s ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);
const on = (m, extra = '') => `data-m="${esc(JSON.stringify(m))}" ${extra}`;
let S = null, tick = 0;
const L = { pane: 'general', task: null, find: '', rec: null, key: false, stage: 'idle', confirmClear: false, seenAt: 0 };

const I = (d, n = 14, w = 1.5) => `<svg width="${n}" height="${n}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${d}</svg>`;
const ico = {
  gear: '<circle cx="8" cy="8" r="2.2"/><path d="M8 1.6v1.7M8 12.7v1.7M1.6 8h1.7M12.7 8h1.7M3.5 3.5l1.2 1.2M11.3 11.3l1.2 1.2M12.5 3.5l-1.2 1.2M4.7 11.3l-1.2 1.2"/>',
  mic: '<rect x="5.8" y="1.6" width="4.4" height="7.6" rx="2.2" fill="currentColor"/><path d="M3.4 7.6a4.6 4.6 0 0 0 9.2 0M8 12.2v2.2"/>',
  check: '<path d="M3.6 8.4l3 3 5.8-6.4"/>', cross: '<path d="M4.4 4.4l7.2 7.2M11.6 4.4l-7.2 7.2"/>',
  warn: '<path d="M8 2.2L14.4 13.4H1.6z" fill="currentColor"/><path d="M8 6.4v3M8 11.4v.1" stroke="#fff"/>',
  chip: '<rect x="4" y="4" width="8" height="8" rx="1.6"/><path d="M6.3 1.6v2.2M9.7 1.6v2.2M6.3 12.2v2.2M9.7 12.2v2.2M1.6 6.3h2.2M1.6 9.7h2.2M12.2 6.3h2.2M12.2 9.7h2.2"/>',
  shield: '<path d="M8 1.6l5.2 1.9v4c0 3.4-2.2 5.7-5.2 6.9-3-1.2-5.2-3.5-5.2-6.9v-4z" fill="currentColor"/>',
  key: '<rect x="1.6" y="4" width="12.8" height="8.4" rx="1.6"/><path d="M4.4 6.8h.1M7 6.8h.1M9.6 6.8h.1M11.8 6.8h.1M5 9.8h6"/>',
  lock: '<rect x="3.4" y="7" width="9.2" height="6.8" rx="1.6" fill="currentColor"/><path d="M5.4 7V5a2.6 2.6 0 0 1 5.2 0v2"/>',
  info: '<path d="M8 7.2v4.6M8 4.4v.1"/>', screen: '<rect x="1.8" y="2.8" width="12.4" height="8.6" rx="1.4"/><path d="M5.6 14h4.8"/>',
  plug: '<path d="M5.6 1.8v3.4M10.4 1.8v3.4M3.8 5.2h8.4v2.4a4.2 4.2 0 0 1-8.4 0zM8 11.8v2.6"/>',
  hand: '<path d="M4 2.4l8.6 5-3.8 1-1.6 3.8z" fill="currentColor"/>',
};
const drop = n => `<svg width="${n}" height="${n}" viewBox="0 0 28 28" aria-hidden="true"><defs><linearGradient id="dg" x1="0" y1="0" x2="1" y2="1"><stop stop-color="#7FE3FF"/><stop offset=".48" stop-color="#2F6BFF"/><stop offset="1" stop-color="#1A3CC0"/></linearGradient></defs><path d="M3 3L18.43 7.34A9 9 0 1 1 7.34 18.43Z" fill="url(#dg)" stroke="#fff" stroke-width="1.6" stroke-linejoin="round"/><ellipse cx="12.5" cy="12.5" rx="4.5" ry="3" transform="rotate(-45 12.5 12.5)" fill="#fff" opacity=".35"/></svg>`;
const glyph = s => `<span class="gl ${s}">${s === 'done' ? I(ico.check, 10, 2) : s === 'failed' ? I(ico.cross, 9, 2) : ''}</span>`;
const total = s => s.see + s.send + s.think + s.act + s.app + s.check;
const secs = ms => (ms / 1000).toFixed(1) + ' s';
const clock = ms => { const s = Math.max(0, Math.floor(ms / 1000)); return Math.floor(s / 60) + ':' + String(s % 60).padStart(2, '0'); };
const took = t => { const ms = (t.ended || t.started) - t.started; return ms < 60000 ? secs(ms) : Math.floor(ms / 60000) + ' m ' + Math.round(ms % 60000 / 1000) + ' s'; };
const ago = ms => { const s = (Date.now() - ms) / 1000; return s < 3600 ? Math.max(1, Math.floor(s / 60)) + ' m' : s < 86400 ? Math.floor(s / 3600) + ' h' : new Date(ms).toLocaleDateString('en', { weekday: 'short' }); };

const MODES = [['dry-run', 'Dry-run', 'Shows what it would do. Nothing is clicked.'], ['background', 'Background', 'Acts in your apps while you keep working. Your pointer stays put.'],
  ['drive', 'Drive', 'Uses your real mouse and keyboard. Move to take over.'], ['guide', 'Guide', 'Explains, points and draws. You do the clicking; it never acts.']];
const segs = (name, list, value) => `<div class="seg" role="radiogroup">${list.map(([v, t, , off]) => `<button role="radio" aria-checked="${v === value}" class="${v === value ? 'on' : ''}" ${off ? 'disabled title="Allow Drive mode in Settings > Safety first"' : ''} ${on({ do: 'set', name, value: v })}>${t}</button>`).join('')}</div>`;
const modes = () => segs('mode', MODES.map(m => [...m, m[0] === 'drive' && !S.settings.drive_consent]), S.settings.mode);
const sw = (name, label) => `<button class="sw" role="switch" aria-label="${esc(label)}" aria-checked="${!!S.settings[name]}" ${on({ do: 'set', name, value: !S.settings[name] })}></button>`;
const pick = (attrs, list, value) => `<select class="in" ${attrs}>${list.map(([v, t]) => `<option value="${esc(v)}" ${v === value ? 'selected' : ''}>${esc(t)}</option>`).join('')}</select>`;
const setPick = (name, list, label) => pick(`data-set="${name}" aria-label="${esc(label)}"`, list, S.settings[name]);
const line = (title, sub, right) => `<div><div class="grow"><div>${title}</div>${sub ? `<div class="small">${sub}</div>` : ''}</div>${right || ''}</div>`;
const group = (title, ...rows) => `${title ? `<h2>${title}</h2>` : ''}<div class="group">${rows.filter(Boolean).join('')}</div>`;
const SPEECH = [['off', 'Off'], ['windows', 'This PC'], ['gemini', 'Gemini (free)']];
const speechSub = () => ({ off: 'Off: nothing records. You can type every request.', windows: 'Windows turns your voice into text on this PC; the recording is never sent. Gemini understands more.' })[S.settings.speech] || 'Your recording goes to Google with your free Gemini key, only while you hold the talk keys.';
const noSpeech = () => S.settings.speech === 'windows' && !S.hears ? line('Not on this PC yet', 'Windows has no speech recognition for this language here. Add it under Language options, or use Gemini.', `<button class="btn" ${on({ do: 'url', which: 'speech' })}>Open Windows settings</button>`) : '';
const LANGS = [['', 'Automatic'], ['en', 'English'], ['fr', 'French'], ['hi', 'Hindi'], ['gu', 'Gujarati'], ['pa', 'Punjabi'], ['es', 'Spanish'], ['de', 'German'], ['pt', 'Portuguese'], ['it', 'Italian'], ['ar', 'Arabic'], ['zh', 'Chinese'], ['ja', 'Japanese'], ['ko', 'Korean']];
const apps = () => { const a = S.apps.slice(), p = S.settings.private_app; if (p && !a.includes(p)) a.unshift(p); return [['', 'Pick an app'], ...a.map(x => [x, x])]; };

// ------------------------------------------------------------------ panel
function panel() {
  const t = S.tasks[0], live = S.active && t && t.state !== 'done' && t.state !== 'stopped';
  const recent = S.tasks.filter(x => x.state === 'done' || x.state === 'stopped').slice(0, 3);
  const mode = MODES.find(m => m[0] === S.settings.mode) || MODES[0];
  const demo = S.settings.provider === 'Demo' && S.settings.mode !== 'guide';
  const talks = S.settings.speech !== 'off';
  const offer = !S.settings.onboarded || S.new_recipients.length ? null : S.needs_key ? [`${S.settings.provider} needs a key before it can work.`, 'Add the key'] : S.settings.provider === 'Demo' ? ['The Demo model only shows a scripted dry run. Pick a real one to get work done.', 'Pick a model'] : null;
  return `<main class="panel ${S.active || S.listening ? 'live' : ''}" id="fit" data-tone="${S.tone}">
  <div class="pad row" style="padding-top:12px;padding-bottom:10px">${drop(18)}<h1>Airborne</h1><span class="grow"></span><span class="dot ${S.tone}"></span><span class="cap">${esc(S.status)}</span><button class="gear" aria-label="Settings" ${on({ do: 'open', window: 'settings' })}>${I(ico.gear, 15, 1.3)}</button></div>
  ${S.problem ? `<div class="pad row top" style="padding-bottom:10px"><span style="color:var(--bad)">${I(ico.warn, 13)}</span><div class="small grow sel" style="max-height:96px;overflow:auto;overflow-wrap:anywhere">${esc(S.problem)}</div><button class="link" ${on({ do: 'retry' })}>Retry</button></div>` : ''}
  ${S.new_recipients.length || !S.consented ? `<div class="pad" style="padding-bottom:10px"><div class="box warn"><div class="small" style="color:var(--ink);margin-bottom:8px">${esc(S.disclosure)}</div><button class="btn main" ${on({ do: 'accept' })}>I understand</button></div></div>`
    : !S.problem ? `<div class="pad row" style="padding-bottom:10px"><span class="dot ${S.active ? 'busy' : ''}"></span><span class="small">${esc(S.sending)}</span></div>` : ''}
  ${offer ? `<div class="pad" style="padding-bottom:10px"><div class="box warn row"><div class="small grow" style="color:var(--ink)">${esc(offer[0])}</div><button class="btn main" ${on({ do: 'open', window: 'settings' }, 'data-pane="models"')}>${offer[1]}</button></div></div>` : ''}
  <div class="pad"><form class="ask" data-ask><button type="button" class="mic ${S.listening ? 'on' : ''}" aria-label="${S.listening ? 'Stop listening' : 'Talk'}" title="${talks ? 'Talk: hold ' + esc(S.keys.talk) : 'Voice is off. Turn it on in Settings > Voice'}" ${on({ do: 'talk' })}>${I(ico.mic, 13)}</button><input id="ask" maxlength="4000" autocomplete="off" spellcheck="false" aria-label="Ask Airborne to do something" placeholder="${S.listening ? 'Listening…' : 'Ask Airborne to do something'}"></form></div>
  <div class="pad row" style="gap:6px;padding-top:6px">${S.live ? '<span class="cap">Live: just talk</span>' : talks ? `<span class="cap">Hold</span><span class="key">${esc(S.keys.talk)}</span><span class="cap" style="white-space:nowrap">to talk</span>` : `<button class="link" style="font-size:11px" ${on({ do: 'open', window: 'settings' }, 'data-pane="voice"')}>Turn on voice</button>`}<span class="grow"></span>${S.settings.live ? `<button class="btn golive ${S.live ? 'on' : ''}" aria-pressed="${S.live}" title="${S.live ? 'Close the microphone' : 'Talk freely: the microphone stays open and goes to Google until you turn it off'}" ${on({ do: 'live' })}><i></i>${S.live ? 'End live' : 'Go live'}</button>` : '<span class="cap dim cut" title="Instant commands need no model">Instant: “scroll down”</span>'}</div>
  ${S.live ? `<div class="pad small" style="padding-top:6px;color:var(--ink)">Your microphone is open and goes to Google.${S.clear ? ' You can talk over it.' : ''}</div>` : ''}
  ${S.note || S.shortcut_note ? `<div class="pad row top" style="padding-top:6px;gap:6px"><span style="color:var(--hold)">${I(ico.warn, 12)}</span><span class="cap grow">${esc(S.note || S.shortcut_note)}</span>${S.paused ? `<button class="link" ${on({ do: 'pause' })}>Resume</button>` : ''}</div>` : ''}
  <div class="pad" style="padding-top:10px;padding-bottom:12px">${modes()}<div class="small" style="margin-top:7px">${demo ? 'The Demo model always runs as a dry run (or Guide): it plans and clicks nothing.' : mode[2]}</div></div>
  <div class="activity">
  ${S.trouble || S.answer ? `<div class="block"><div class="box"><div class="head"><span>${S.trouble ? 'What happened' : 'Answer'}</span><button class="link" ${on({ do: 'dismiss' })}>Dismiss</button></div><div class="sel" style="max-height:106px;overflow:auto;overflow-wrap:anywhere;margin-bottom:8px">${esc(S.trouble || S.answer)}</div><div class="row"><button class="btn" ${on({ do: 'copy', text: S.trouble || S.answer })}>Copy</button>${!S.trouble && /background|drive/.test(S.settings.mode) ? `<button class="btn" title="Types the answer into the field you were in, through the safety checks." ${on({ do: 'insert' })}>Insert</button>` : ''}</div></div></div>` : ''}
  ${live || S.active ? `<div class="block"><div class="head"><span>Now</span></div><div class="box"><div class="row"><div class="grow cut" style="font-weight:600">${esc(live ? t.title : S.listening ? 'Listening' : 'Starting')}</div>${live ? `<span class="mono" style="color:var(--ink2)">${clock(Date.now() - t.started)}</span>` : ''}<button class="stopb" ${on({ do: 'stop' })}><i></i>Stop</button></div>
    ${live && t.steps.length ? `<div class="steps">${t.steps.map(s => `<div class="step ${s.status}">${glyph(s.status)}<span class="grow cut t">${esc(s.text)}</span>${s.status === 'waiting' && S.confirm ? `<span class="mono" style="color:var(--holdText)">in ${S.confirm.left} s</span>` : total(s) ? `<span class="mono dim">${secs(total(s))}</span>` : ''}</div>`).join('')}</div>` : ''}
    ${S.confirm ? `<div class="conf"><div class="grow small" style="color:var(--ink)">${esc(S.confirm.summary)}?</div><button class="btn" title="Esc" ${on({ do: 'answer', yes: false })}>Cancel</button><button class="btn main" title="Enter" ${on({ do: 'answer', yes: true })}>Now</button></div>` : ''}</div></div>` : ''}
  <div class="block recent"><div class="head" style="margin-bottom:4px"><span>Recent</span><button class="link" ${on({ do: 'open', window: 'history' })}>See all</button></div>
    ${recent.length ? recent.map(r => `<div class="row">${glyph(r.state === 'done' ? 'done' : 'failed')}<span class="grow cut">${esc(r.title)}</span><span class="mono dim">${took(r)}</span><span class="cap dim" style="width:32px;text-align:right">${ago(r.started)}</span></div>`).join('') : '<div class="small" style="line-height:26px">Nothing yet. Ask for something above.</div>'}</div></div>
  <div class="foot"><button class="link" ${on({ do: 'open', window: 'history' })}>History</button><button class="link" ${on({ do: 'open', window: 'settings' })}>Settings</button><button class="link" ${on({ do: 'pause' })}>${S.paused ? 'Resume' : 'Pause'}</button><span class="grow"></span><button class="link" ${on({ do: 'quit' })}>Quit</button></div></main>`;
}

// --------------------------------------------------------------- settings
const PANES = [['general', 'General', ico.gear, 'linear-gradient(145deg,#A5AFC4,#6E7A93)'], ['voice', 'Voice', ico.mic, 'linear-gradient(145deg,#6C9BFF,#1D4FD8)'], ['models', 'Models', ico.chip, 'linear-gradient(145deg,#5BD6F8,#0F86C9)'], ['safety', 'Safety', ico.shield, 'linear-gradient(145deg,#FFC94D,#D98A00)'], ['shortcuts', 'Shortcuts', ico.key, 'linear-gradient(145deg,#A5AFC4,#6E7A93)'], ['privacy', 'Privacy', ico.lock, 'linear-gradient(145deg,#4BD79C,#128A58)'], ['agents', 'Agents', ico.plug, 'linear-gradient(145deg,#8E8BFF,#4A3FD1)'], ['about', 'About', ico.info, 'linear-gradient(145deg,#A5AFC4,#6E7A93)']];
const rec = (name, clear) => `${clear && S.settings[name] ? `<button class="link" ${on({ do: 'set', name, value: null })}>Clear</button>` : ''}<button class="btn rec ${L.rec === name ? 'on' : ''}" data-rec="${name}">${L.rec === name ? 'Press the keys…' : esc(S.keys[name] || 'Record')}</button>`;
const keyField = p => p.saved && !L.key
  ? `<span class="tag">${I(ico.check, 12, 2)}Saved in Windows Credential Manager</span><button class="btn" data-local="key">Replace</button><button class="link" ${on({ do: 'delete_key', provider: p.name })}>Remove</button>`
  : `<form class="row grow" data-key="${esc(p.name)}"><input class="in grow" type="password" id="key" autocomplete="off" spellcheck="false" aria-label="${esc(p.name)} key" placeholder="Paste your ${esc(p.name)} key"><button class="btn main">Check and save</button></form>`;
const modelRows = () => { const p = S.providers.find(x => x.name === S.settings.provider); return [
  line('Provider and model', p.name === 'Gemini' ? 'Free plan' : esc(p.hint), pick('data-provider aria-label="Provider"', S.providers.map(x => [x.name, x.name]), p.name) + (p.name === 'Demo' ? '' : `<input class="in mono" style="width:190px" data-text="model" aria-label="Model" spellcheck="false" placeholder="${p.name === 'OpenRouter' ? 'name ending in :free' : 'model'}" value="${esc(S.settings.model)}">`)),
  p.key ? `<div style="flex-wrap:wrap">${keyField(p)}${S.key_note ? `<div class="small" style="width:100%">${esc(S.key_note)}</div>` : ''}<button class="link" ${on({ do: 'url', which: p.name.toLowerCase() })}>Get a free key</button></div>` : '']; };
const panes = {
  general: () => group('Behaviour', line('Input mode', '', `<div style="width:320px">${modes()}</div>`), line('Show Keshav', 'The blue companion next to your pointer.', sw('show_buddy', 'Show Keshav')), line('Follow my cursor when idle', '', sw('follow_cursor', 'Follow my cursor when idle')),
    line('Show drawings', 'Circles, arrows and labels that Guide draws on your screen.', sw('drawings', 'Show drawings')),
    line('Pointer speed', '', segs('pointer_speed', [['slow', 'Slow'], ['normal', 'Normal'], ['fast', 'Fast']], S.settings.pointer_speed)))
    + group('Look', line('Glass windows', S.glass || !S.settings.glass ? 'Your desktop shows softly through Airborne.' : 'Turned off by Windows: see Settings > Personalization > Colors > Transparency effects.', sw('glass', 'Glass windows')))
    + group('Startup', line('Open Airborne at login', 'It waits in the tray by the clock and shares nothing until you ask.', sw('start_at_login', 'Open Airborne at login')))
    + group('Setup', line('Onboarding', 'Your settings and consent stay.', `<button class="btn" ${on({ do: 'open', window: 'setup' })}>Run onboarding again</button>`)),
  voice: () => group('Speech to text', line('Turn my speech into text', speechSub(), segs('speech', SPEECH, S.settings.speech)), noSpeech(),
      S.settings.speech === 'gemini' && !S.providers[0].saved ? line('Needs a Gemini key', 'Add it in Models, under Gemini.', '') : '',
      line('Language', 'The language you speak.', setPick('language', LANGS, 'Language')))
    + group('Live', line('Live mode', S.settings.live ? 'Press Go live in the panel and just talk. The microphone stays open and goes to Google, with your free Gemini key, until you end it.' : 'Off. Turn it on to talk back and forth without holding keys.', sw('live', 'Live mode')), S.settings.live ? line('Talk over it', S.settings.talk_over ? 'It keeps listening while it speaks: talk and it stops and follows you, say “stop” and the work stops too. Its own voice is taken out of the microphone.' : 'It takes turns: while it speaks it does not listen.', sw('talk_over', 'Talk over it')) : '', S.settings.live && !S.settings.speak_replies ? line('It answers in writing', 'Turn on Speak replies below to hear it.', '') : '')
    + group('Microphone', line('Microphone', S.settings.live ? 'It opens while you hold the talk keys, or while Live is on.' : 'It opens only while you hold the talk keys.', setPick('microphone', [['', 'System default'], ...S.mics.map(m => [m, m])], 'Microphone')),
      line('Windows permission', S.mic_access === 'denied' ? 'Windows blocks the microphone for desktop apps.' : S.mic_access === 'none' ? 'No microphone found.' : 'Allowed', `<button class="btn" ${on({ do: 'url', which: 'mic' })}>Open Windows settings</button>`),
      line('Test', 'Listens for four seconds. Nothing is kept or sent.', `<div class="lvl"><i style="width:${Math.round(S.mic_level * 100)}%"></i></div><button class="btn" ${on({ do: 'try_mic' })}>Test</button>`))
    + group('Spoken replies', line('Speak replies', 'Answers are always written on screen; this reads them out loud too. Spoken on this PC, nothing is sent.', sw('speak_replies', 'Speak replies')), line('Rate', '', `<span class="cap dim">Slow</span><input type="range" min="0" max="1" step="0.1" data-num="speak_rate" aria-label="Speech rate" value="${S.settings.speak_rate}"><span class="cap dim">Fast</span>`)),
  models: () => group('Brain', line('Brain', 'The part that plans. It runs on this PC.', `<span class="dot ${S.tone}"></span><span class="cap">${esc(S.status)}</span><button class="btn" ${on({ do: 'retry' })}>Restart</button>`), S.problem ? `<div class="small sel" style="overflow-wrap:anywhere">${esc(S.problem)}</div>` : '')
    + group('Model', ...modelRows()) + `<p class="small" style="margin:10px 2px">Only free models run here; paid ones are refused. Your key stays in Windows Credential Manager and is handed only to the brain on this PC, never to a file or a log.</p>`,
  safety: () => group('Always on', line('Ask before sending, deleting, paying or changing accounts', 'No answer in time means no.', `<span class="tag">${I(ico.check, 12, 2)}On</span>`), line('Black out private data', 'Passwords, card numbers, codes and keys it recognizes are removed from the picture first. Still, pause before you type something private.', `<span class="tag">${I(ico.check, 12, 2)}On</span>`), line('Leave bank, payment and password apps alone', 'It cannot see or touch them.', `<span class="tag">${I(ico.check, 12, 2)}On</span>`), line('Stop', '', '<span class="key mid">Esc</span><span class="key mid">Esc</span>'))
    + group('Drive', line('Allow Drive mode', 'Drive uses your real mouse and keyboard. Press Esc twice to stop.', sw('drive_consent', 'Allow Drive mode')),
      line('Taking over', { sensitive: 'The smallest pointer move stops a task.', assistive: 'For head pointers, gamepads and other pointers that drift: only a deliberate move stops a task.' }[S.settings.pointer_tolerance] || 'A short pointer move stops a task.', segs('pointer_tolerance', [['sensitive', 'Sensitive'], ['standard', 'Standard'], ['assistive', 'Assistive']], S.settings.pointer_tolerance))),
  shortcuts: () => group('Keys', line('Push to talk (hold)', '', rec('talk')), line('Open the command box', '', rec('open', 1)), line('Pause and resume', 'While paused, nothing is captured or sent.', rec('pause', 1)), line('Stop everything', 'Always on.', '<span class="key mid">Esc</span><span class="key mid">Esc</span>'), line('Confirm or cancel a step', 'While Airborne\'s panel is in front.', '<span class="key mid">Enter</span><span class="key mid">Esc</span>'), line('Also stop with', '', rec('stop', 1)))
    + (S.shortcut_note ? `<p class="small" style="margin:10px 2px;color:var(--bad)">${esc(S.shortcut_note)}</p>` : '') + '<p class="small" style="margin:10px 2px">Shortcuts Windows or your apps already use are refused.</p>',
  privacy: () => group('What leaves your PC', line('Share', '', pick('data-private aria-label="Share"', [['0', 'Whole screen'], ['1', 'Private mode: one app']], S.settings.private ? '1' : '0')), S.settings.private ? line('App to share', 'Only its windows are sent; everything else is black.', setPick('private_app', apps(), 'App to share')) : '', `<div class="small">${esc(S.disclosure)}</div>`)
    + group('What the model sees', line('Let the model see Airborne', 'Off: Keshav and these windows are hidden from the picture.', sw('let_model_see', 'Let the model see Airborne')))
    + group('Notes for one app', ...Object.entries(S.notes).map(([app, lines]) => `<div class="top"><b style="width:90px" class="cut">${esc(app)}</b><span class="grow small sel" style="overflow-wrap:anywhere;color:var(--ink)">${lines.map(esc).join('<br>')}</span><button class="link" ${on({ do: 'note_remove', app })}>Remove</button></div>`),
      `<div><form class="row grow" data-note>${pick('id="noteapp" aria-label="App for the note"', S.apps.length ? S.apps.map(a => [a, a]) : [['', 'Open the app first']], S.apps.includes(L.noteapp) ? L.noteapp : S.apps[0] || '')}<input class="in grow" id="note" maxlength="200" autocomplete="off" aria-label="Note" placeholder="Sign emails with “Best, Sam”"><button class="btn">Add</button></form></div>`,
      `<div class="small">${S.notes_error ? `<span style="color:var(--bad)">${esc(S.notes_error)}</span>` : `Followed only while Airborne works in that app, and sent with those requests${S.recipients.length ? ' to ' + esc(S.recipients.join(' and ')) : ''}. Never put a password here.`}</div>`)
    + group('Memory', line('Remember my recent tasks and preferences', 'Kept on this PC. A short summary goes with each request.', sw('memory', 'Remember my recent tasks')), ...[...S.memory.preferences.map(x => ['Preference', x]), ...S.memory.tasks.map(x => ['Task', x])].map(([k, x]) => `<div><span class="cap" style="width:70px">${k}</span><span class="grow cut">${esc(x)}</span></div>`), S.memory.tasks.length + S.memory.preferences.length ? line('', '', `<button class="btn" ${on({ do: 'clear_memory' })}>Clear memory</button>`) : ''),
  agents: () => group('Let other agents use Airborne', line('Let other agents give Airborne tasks', 'Programs on this PC that speak MCP, like Claude Code, Cursor or your own, can start, follow and stop tasks here.', sw('agents', 'Let other agents give Airborne tasks')),
      `<div class="small">They get what a task reports, never your screen or keys. Your mode, model and Private mode apply, and risky steps still ask you.</div>`)
    + (S.settings.agents ? group('Connect one', line('Settings for the other agent', 'Paste this into its MCP settings file. Keep Airborne open.', `<button class="btn" data-copy="mcp">Copy</button>`), `<div><pre class="mono sel code">${esc(S.mcp)}</pre></div>`) : ''),
  about: () => group('', `<div>${drop(40)}<div class="grow"><div style="font-size:15px;font-weight:600">Airborne</div><div class="small">Version ${esc(S.version)}. Open source, free models only.</div></div><button class="btn" ${on({ do: 'url', which: 'source' })}>Source code</button></div>`)
    + group('Data', line('No tracking', 'No accounts, analytics, crash reports or update checks. The only outside connection is the model you picked.', ''))
    + group('Help', line('Copy a report', 'For a bug report: version, settings and the last error. No keys, no request text, nothing seen on screen.', '<button class="btn" data-copy="report">Copy</button>')),
};
const settings = () => `<div class="split"><nav class="side">${PANES.map(([k, t, i, c]) => `<button class="it ${L.pane === k ? 'on' : ''}" data-local="pane:${k}"><span class="ic" style="background:${c}">${I(i, 12, 1.6)}</span>${t}</button>`).join('')}</nav><main class="pane"><h1>${PANES.find(p => p[0] === L.pane)[1]}</h1>${panes[L.pane]()}</main></div>`;

// ---------------------------------------------------------------- history
const KINDS = [['see', 'See'], ['send', 'Send'], ['think', 'Think'], ['act', 'Act'], ['app', 'App'], ['check', 'Check']];
function history() {
  const list = S.tasks.filter(t => t.title && t.title.toLowerCase().includes(L.find.toLowerCase()));
  const day = ms => { const d = Math.floor((new Date().setHours(0, 0, 0, 0) - new Date(ms).setHours(0, 0, 0, 0)) / 864e5); return d <= 0 ? 'Today' : d === 1 ? 'Yesterday' : 'Earlier'; };
  const t = list.find(x => x.id === L.task) || list[0];
  let last = '';
  const max = t ? Math.max(1, ...t.steps.map(total)) : 1;
  return `<div class="split hist"><nav class="side"><input class="in" style="width:100%" placeholder="Search" aria-label="Search history" id="find" value="${esc(L.find)}">${list.map(x => { const d = day(x.started), h = d === last ? '' : `<h3>${d}</h3>`; last = d; return `${h}<button class="it ${t === x ? 'on' : ''}" data-local="task:${esc(x.id)}"><div class="cut" style="font-weight:600">${esc(x.title)}</div><div class="small">${new Date(x.started).toLocaleTimeString('en', { hour: 'numeric', minute: '2-digit' })} · ${x.state === 'done' ? took(x) : x.state === 'active' ? 'running' : 'stopped'}</div></button>`; }).join('')}</nav>
  <main class="pane">${t ? `<div class="row"><h1 class="grow cut" style="margin:0">${esc(t.title)}</h1><button class="btn" ${on({ do: 'replay', id: t.id })} ${S.active ? 'disabled' : ''}>Replay in Dry-run</button><button class="btn" data-log="${esc(t.id)}">Copy log</button></div>
    <div class="small" style="margin:4px 0 14px">${new Date(t.started).toLocaleString('en', { dateStyle: 'medium', timeStyle: 'short' })} · ${(MODES.find(m => m[0] === t.mode) || MODES[0])[1]} · ${t.steps.length} action${t.steps.length === 1 ? '' : 's'} · ${took(t)}</div>
    ${t.notes.length ? `<div class="box sel" style="margin-bottom:14px;overflow-wrap:anywhere">${t.notes.map(esc).join('<br>')}</div>` : ''}
    ${t.steps.length ? `<div class="leg cap" style="margin-bottom:8px">${KINDS.map(([k, n]) => `<span><i class="${k}"></i>${n}</span>`).join('')}</div>${t.steps.map(s => `<div class="row" style="height:30px;border-top:1px solid var(--line)">${glyph(s.status === 'done' ? 'done' : s.status === 'failed' ? 'failed' : 'todo')}<span class="grow cut">${esc(s.text)}</span><div class="bars">${KINDS.map(([k, n]) => s[k] ? `<i class="${k}" title="${n} ${secs(s[k])}" style="width:${s[k] / max * 100}%"></i>` : '').join('')}</div><span class="mono dim" style="width:44px;text-align:right">${total(s) ? secs(total(s)) : ''}</span></div>`).join('')}` : ''}
    <div class="row" style="margin-top:18px"><button class="link" ${on({ do: 'delete_task', id: t.id })}>Delete this task</button><span class="grow"></span>${L.confirmClear ? `<span class="small">Delete all history?</span><button class="btn" data-local="keep">Keep</button><button class="btn" style="color:var(--bad)" ${on({ do: 'clear_history' })} data-also="keep">Delete all</button>` : '<button class="link" data-local="clear">Clear history</button>'}</div>`
    : `<div class="empty"><div>${drop(44).replace('<svg', '<svg style="margin:0 auto 10px"')}${L.find ? 'Nothing matches.' : 'Your tasks show up here.'}</div></div>`}</main></div>`;
}

// ------------------------------------------------------------------ setup
const STEPS = [['agent', 'Agent'], ['permissions', 'Permissions'], ['voice', 'Voice']];
const chip = (x, y, t, o) => `<span class="chip ${o ? 'on' : ''}" style="left:${x}px;top:${y}px">${esc(t)}</span>`;
const big = (x, y, n = 84) => `<span style="position:absolute;left:${x}px;top:${y}px;filter:drop-shadow(0 8px 14px rgba(29,79,216,.4))">${drop(n)}</span>`;
const PRACTICE = { idle: [560, 90, 'Ready'], hear: [560, 90, 'Heard you'], field: [335, 82, 'Clicked the field'], type: [335, 82, 'Typed "Jev"'], press: [462, 82, 'Pressed Search'], done: [462, 82, 'Done'] };
const setupSteps = {
  agent: () => { const n = S.settings.provider, p = S.providers.find(x => x.name === n), at = { Gemini: [560, 46], OpenRouter: [150, 60], Local: [330, 34], Demo: [300, 124] }, a = at[n];
    return { hero: S.providers.map(x => chip(...at[x.name], x.name, x.name === n)).join('') + big(a[0] - 8 < 640 ? a[0] - 4 : 630, Math.min(a[1] + 12, 88), 72), title: 'Pick your agent', sub: 'It plans every step. All of these are free.',
      body: `<div class="cards">${S.providers.map(x => `<button class="cardb ${x.name === n ? 'on' : ''}" ${on({ do: 'provider', value: x.name })}><b>${x.name}${x.name === 'Gemini' ? ' <span class="tag" style="display:inline">Recommended</span>' : ''}</b><span class="small">${{ Gemini: 'Free Google key. Best at reading screens.', OpenRouter: 'One free key, many models ending in :free.', Local: 'Your own Ollama server. Private, but heavy on a laptop.', Demo: 'A scripted first look. No key, no network.' }[x.name]}</span></button>`).join('')}</div>
      <div class="group" style="margin-top:14px">${n === 'Demo' ? line('Demo never acts', 'It shows a plan and where it would act. Pick a real model to get work done.') : modelRows().join('')}</div><p class="small" style="margin-top:10px;font-weight:600;color:var(--ink)">${S.recipients.length ? 'Data goes to ' + esc(S.recipients.join(' and ')) : S.guessed_server ? `Data goes to your ${esc(S.guessed_server)} server. As far as Airborne can tell, it runs on this PC` : 'Data stays on this PC'}</p>`,
      next: ['Continue', 'share'], ok: !S.needs_key && (n === 'Demo' || !!S.settings.model.trim()), why: 'Add the key first, or pick Demo' }; },
  share: () => ({ hero: `<div class="paper" style="left:110px;top:34px;width:170px;height:104px;padding:14px"><div class="row" style="gap:5px;margin-bottom:12px"><i class="dot" style="background:#ff7a70"></i><i class="dot" style="background:#ffc04d"></i><i class="dot" style="background:#5fd07f"></i></div><div style="height:6px;width:120px;background:#dfe4ee;border-radius:3px;margin-bottom:8px"></div><div style="height:12px;width:92px;background:#11141b;border-radius:3px;margin-bottom:8px"></div><div style="height:6px;width:70px;background:#dfe4ee;border-radius:3px"></div></div>${[0, 1, 2, 3, 4, 5].map(i => `<i style="position:absolute;left:${312 + i * 22}px;top:83px;width:6px;height:6px;border-radius:50%;background:#fff;opacity:.9"></i>`).join('')}${chip(530, 86, S.recipients.join(' and ') || (S.guessed_server ? `Your ${S.guessed_server} server` : 'This PC only'), 1)}`, title: 'What is sent, and to whom', sub: 'Nothing leaves your PC until you agree.',
      body: `<div class="quote sel">${esc(S.disclosure)}</div><div class="row" style="margin-top:16px;gap:14px"><b class="small">Share</b>${segs('private', [[false, 'Whole screen'], [true, 'Private mode: one app']], S.settings.private)}${S.settings.private ? setPick('private_app', apps(), 'App to share') : ''}</div><p class="small" style="margin-top:10px">Private mode sends only one app's windows. Everything else is black. You can change it later in Settings > Privacy.</p>`,
      next: ['I understand', 'permissions', { do: 'accept' }], back: 'agent', ok: !S.settings.private || !!S.settings.private_app, why: 'Pick the app to share' }),
  permissions: () => ({ hero: chip(210, 60, 'See') + chip(360, 104, 'Hear') + chip(510, 60, 'Act') + big(326, 14, 64), title: 'Let Airborne see, hear and act', sub: 'Windows lets desktop apps see and control the screen. Only the microphone has a switch.',
      body: [['hand', 'linear-gradient(145deg,#6C9BFF,#1D4FD8)', 'Control', 'Press buttons and type for you. Stops the moment you touch the mouse.', 1], ['screen', 'linear-gradient(145deg,#5BD6F8,#0F86C9)', 'Screen', 'See your screen, so it knows where to click. Only while a task runs.', 1], ['mic', 'linear-gradient(145deg,#4BD79C,#128A58)', 'Microphone', { denied: 'Blocked. Turn on “Let desktop apps access your microphone”.', none: 'No microphone found. You can type instead.' }[S.mic_access] || 'Hear you while you hold the talk keys.', !/denied|none/.test(S.mic_access)]].map(([i, c, t, d, ok]) => `<div class="perm"><span class="ic" style="width:40px;height:40px;border-radius:10px;background:${c}">${I(ico[i], 20)}</span><div class="grow"><b style="font-size:15px;font-weight:600">${t}</b><div class="small">${d}</div></div>${ok ? `<span class="tag">${I(ico.check, 13, 2)}Allowed</span>` : t === 'Microphone' ? `<button class="btn" ${on({ do: 'url', which: 'mic' })}>Open settings</button>` : ''}</div>`).join(''),
      next: ['Continue', 'voice'], back: 'share', ok: true }),
  voice: () => ({ hero: `<span class="paper" style="left:210px;top:56px;padding:12px 18px;font-weight:600;border-radius:20px">“Open my downloads folder”</span>` + big(470, 48), title: 'Talk to it', sub: 'Hold the keys, say it, let go. Answers appear written on screen.',
      body: `<div class="row" style="margin-bottom:16px">${S.keys.talk.split('+').map(k => `<span class="key big">${esc(k)}</span>`).join('')}<span class="small" style="margin-left:6px">Change it in Settings > Shortcuts.</span></div><div class="group">${line('Turn my speech into text', speechSub(), segs('speech', SPEECH, S.settings.speech))}${noSpeech()}${S.settings.speech !== 'off' ? line('Language', '', setPick('language', LANGS, 'Language')) + line('Test the microphone', 'Nothing is kept or sent.', `<div class="lvl"><i style="width:${Math.round(S.mic_level * 100)}%"></i></div><button class="btn" ${on({ do: 'try_mic' })}>Test</button>`) : ''}${line('Speak replies', 'Read out loud on this PC. Off by default.', sw('speak_replies', 'Speak replies'))}</div>${S.settings.speech === 'gemini' && !S.providers[0].saved ? '<p class="small" style="margin-top:10px;color:var(--bad)">Voice needs a Gemini key. Add it on the first page, or later in Settings > Models.</p>' : ''}${S.new_recipients.length ? `<div class="quote" style="margin-top:14px;font-size:13px">${esc(S.disclosure)}</div>` : ''}`,
      next: [S.new_recipients.length ? 'I understand' : 'Continue', 'practice', S.new_recipients.length ? { do: 'accept' } : null], back: 'permissions', ok: true }),
  practice: () => { const [x, y, cap] = PRACTICE[L.stage], typed = /type|press|done/.test(L.stage), at = S.keys.open;
    return { hero: `<div class="paper" style="left:150px;top:22px;width:380px;height:126px"><div class="row" style="padding:10px 12px;gap:5px;border-bottom:1px solid #e6e9f0"><i class="dot" style="background:#ff7a70"></i><i class="dot" style="background:#ffc04d"></i><i class="dot" style="background:#5fd07f"></i><b style="font-size:13px;font-weight:600;margin-left:6px">Practice: Directory</b></div><div class="row" style="padding:12px"><span style="width:230px;height:28px;border-radius:7px;box-shadow:inset 0 0 0 ${L.stage === 'field' || L.stage === 'type' ? '1.5px #2F6BFF' : '1px #d5dae4'};padding:5px 9px;color:${typed ? '#1c2333' : '#717a8c'}">${typed ? 'Jev' : 'Search people'}</span><span style="width:76px;height:28px;border-radius:7px;background:${L.stage === 'press' ? '#d8e4ff' : '#eef1f6'};display:grid;place-items:center;font-weight:600;font-size:13px">Search</span></div><div class="mono" style="padding:0 14px;color:#5a6377">${L.stage === 'done' ? 'Results for Jev: Jev Lindqvist' : 'No search yet'}</div></div><span class="fly" style="transform:translate(${x}px,${y}px)">${drop(30)}</span><span class="fly chip on" style="transform:translate(${x + 26}px,${y + 26}px);height:26px;font-size:12px;padding:0 10px;left:0;top:0">${cap}</span>`, title: 'Try it safely', sub: 'Optional. A practice app, right here; nothing on your PC is touched.',
      body: `<div class="row" style="margin-bottom:16px"><button class="btn main" data-local="practice" ${/idle|done/.test(L.stage) ? '' : 'disabled'}>${L.stage === 'done' ? 'Watch again' : 'Watch it search'}</button><span class="small">“Search the directory for Jev”</span></div>
      <div class="row" style="margin-bottom:14px;gap:14px"><b class="small">Mode</b>${segs('mode', [['dry-run', 'Dry-run: shows only'], ['background', 'Background: acts for you'], ['guide', 'Guide: points, you click']], S.settings.mode)}</div>
      <div class="group">${line('Press Esc twice to stop everything, any time.', '', '<span class="key mid">Esc</span><span class="key mid">Esc</span>')}${line('It asks first before sends, deletes, purchases and payments.', '', `<span style="color:var(--ok)">${I(ico.shield, 18)}</span>`)}${line(at ? 'Opens Airborne from any app.' : 'Open Airborne from its blue tray icon by the clock.', '', at ? `<span class="key mid">${esc(at)}</span>` : '')}${line('Open Airborne at login', '', sw('start_at_login', 'Open Airborne at login'))}</div>`,
      next: ['Finish', null, { do: 'finish' }], back: 'voice', ok: S.consented, why: 'Agree to what is sent first' }; },
};
function setup() {
  const k = setupSteps[S.settings.onboarding_step] ? S.settings.onboarding_step : 'agent', v = setupSteps[k](), order = ['agent', 'share', 'permissions', 'voice', 'practice'];
  const tab = k === 'share' ? 'agent' : k, ti = tab === 'practice' ? 3 : STEPS.findIndex(s => s[0] === tab);
  return `<div class="setup"><div class="bar">${drop(20)}<b style="font-size:15px;font-weight:650">Airborne</b><span class="grow"></span>${STEPS.map(([s, n], i) => `<span class="pill ${i === ti ? 'on' : i < ti ? 'did' : ''}">${i < ti ? I(ico.check, 12, 2) : `<b>${i + 1}</b>`}${n}</span>`).join('')}</div>
  <div class="hero" aria-hidden="true">${v.hero}</div><main class="body" data-step="${k}"><h1>${v.title}</h1><p class="sub">${v.sub}</p>${v.body}</main>
  <div class="foot">${v.back ? `<button class="btn" ${on({ do: 'step', to: v.back })}>Back</button>` : ''}<span class="grow"></span>${v.ok ? '' : `<span class="small">${esc(v.why)}</span>`}<button class="btn main" data-next="${esc(JSON.stringify([v.next[2] || null, v.next[1] ? { do: 'step', to: v.next[1] } : null].filter(Boolean)))}" ${v.ok ? '' : 'disabled'}>${v.next[0]}</button></div></div>`;
}
function practice() {
  const seq = ['hear', 'field', 'type', 'press', 'done'];
  seq.forEach((s, i) => setTimeout(() => { L.stage = s; draw(); }, i * 1000));
}

// ------------------------------------------------------------------- draw
// Change only what differs, so focus, typing and animations survive.
function morph(a, b) {
  if (a.nodeType !== b.nodeType || a.nodeName !== b.nodeName) return a.replaceWith(b);
  if (a.nodeType === 3) { if (a.data !== b.data) a.data = b.data; return; }
  for (const { name } of [...a.attributes]) if (!b.hasAttribute(name)) a.removeAttribute(name);
  for (const { name, value } of [...b.attributes]) if (a.getAttribute(name) !== value) a.setAttribute(name, value);
  if (a.nodeName === 'INPUT') { if (a !== document.activeElement && b.hasAttribute('value')) a.value = b.getAttribute('value'); return; }
  const x = [...a.childNodes], y = [...b.childNodes];
  y.forEach((n, i) => i < x.length ? morph(x[i], n) : a.append(n));
  x.slice(y.length).forEach(n => n.remove());
  if (a.nodeName === 'SELECT') a.value = (b.querySelector('option[selected]') || b.options[0] || {}).value ?? '';
}
let height = 0;
function draw() {
  if (!S) return;
  document.documentElement.classList.toggle('dark', !!S.dark);
  document.documentElement.classList.toggle('glass', !!S.glass);
  const box = document.createElement('div');
  box.innerHTML = { panel, settings, history, setup }[page]();
  if (root.firstElementChild) morph(root.firstElementChild, box.firstElementChild); else root.append(box.firstElementChild);
  if (page === 'panel') {
    const steps = document.querySelector('.steps'); if (steps && S.active) steps.scrollTop = 1e6;
    const fit = document.getElementById('fit'); fit.style.maxHeight = 'none';
    const h = Math.ceil(fit.getBoundingClientRect().height); fit.style.maxHeight = '';
    if (h !== height) { height = h; send({ do: 'fit', height: h }); }
  }
}
document.addEventListener('click', e => {
  const b = e.target.closest('button'); if (!b || b.disabled) return;
  const d = b.dataset;
  if (d.next) JSON.parse(d.next).forEach(send);
  if (d.m) { const m = JSON.parse(d.m); if (d.pane) m.pane = d.pane; send(m); if (m.do === 'key' || m.do === 'delete_key') L.key = false; }
  if (d.rec) { L.rec = L.rec === d.rec ? null : d.rec; send({ do: 'recording', on: !!L.rec }); draw(); }
  if (d.copy) { send(d.copy === 'mcp' ? { do: 'copy', text: S.mcp } : { do: 'report' }); b.textContent = 'Copied'; setTimeout(() => { b.textContent = 'Copy'; }, 1200); }
  if (d.log) { const t = S.tasks.find(x => x.id === d.log); send({ do: 'copy', text: [t.title, ...t.notes, ...t.steps.map(s => `${s.status}\t${s.text}\t${secs(total(s))}`)].join('\n') }); b.textContent = 'Copied'; setTimeout(() => { b.textContent = 'Copy log'; }, 1200); }
  const l = d.local || d.also;
  if (l) {
    if (l.startsWith('pane:')) { L.pane = l.slice(5); document.querySelector('.pane').scrollTop = 0; }
    if (l.startsWith('task:')) L.task = l.slice(5);
    if (l === 'key') L.key = true;
    if (l === 'clear') L.confirmClear = true;
    if (l === 'keep') L.confirmClear = false;
    if (l === 'practice') practice();
    draw();
    if (l === 'key') document.getElementById('key').focus();
  }
});
document.addEventListener('submit', e => {
  e.preventDefault();
  if (e.target.dataset.ask !== undefined) { const i = document.getElementById('ask'); if (i.value.trim()) send({ do: 'ask', text: i.value }); i.value = ''; }
  if (e.target.dataset.note !== undefined) { const i = document.getElementById('note'), app = document.getElementById('noteapp').value; if (app && i.value.trim()) { send({ do: 'note_add', app, text: i.value.trim() }); i.value = ''; } }
  if (e.target.dataset.key) { const i = document.getElementById('key'); send({ do: 'key', provider: e.target.dataset.key, value: i.value }); i.value = ''; L.key = false; i.blur(); }
});
document.addEventListener('change', e => {
  const t = e.target, d = t.dataset;
  if (t.id === 'noteapp') L.noteapp = t.value;
  if (d.set) send({ do: 'set', name: d.set, value: t.value });
  if (d.text) send({ do: 'set', name: d.text, value: t.value.trim() });
  if (d.num) send({ do: 'set', name: d.num, value: Number(t.value) });
  if (d.provider !== undefined) { L.key = false; send({ do: 'provider', value: t.value }); }
  if (d.private !== undefined) send({ do: 'set', name: 'private', value: t.value === '1' });
});
document.addEventListener('input', e => { if (e.target.id === 'find') { L.find = e.target.value; draw(); } });
document.addEventListener('keydown', e => {
  if (L.rec) {
    e.preventDefault();
    if (/^(Control|Alt|Shift|Meta)$/.test(e.key)) return;
    if (e.key !== 'Escape') send({ do: 'set', name: L.rec, value: { vk: e.keyCode, ctrl: e.ctrlKey, alt: e.altKey, shift: e.shiftKey, win: e.metaKey } });
    L.rec = null; send({ do: 'recording', on: false }); draw(); return;
  }
  if (e.key === 'Enter' && e.target.dataset && e.target.dataset.text) e.target.blur();
  // Only here, never in another app: a stray Enter there must not approve anything.
  if (S && S.confirm && page === 'panel' && !e.repeat && (e.key === 'Escape' || e.key === 'Enter' && !document.getElementById('ask')?.value.trim() && e.target.tagName !== 'BUTTON')) {
    e.preventDefault(); send({ do: 'answer', yes: e.key === 'Enter' }); return;
  }
  if (e.key === 'Escape' && page === 'panel') send({ do: 'hide' });
  if (/^F(3|5|7|12)$/.test(e.key) || (e.ctrlKey && /^[rpfgjsu]$/i.test(e.key))) e.preventDefault();
}, true);
addEventListener('contextmenu', e => { if (!e.target.closest('input,.sel')) e.preventDefault(); });
addEventListener('dragover', e => e.preventDefault()); addEventListener('drop', e => e.preventDefault());
function take(m) {
  if (m.show) { if (m.show.pane) L.pane = m.show.pane; if (page === 'panel') setTimeout(() => document.getElementById('ask')?.focus(), 30); draw(); return; }
  S = m; draw();
}
if (host) { host.addEventListener('message', e => take(e.data)); send({ do: 'hello' }); }
if (page === 'panel') setInterval(() => { if (S && S.active) draw(); }, 500);
