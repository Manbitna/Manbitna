#!/usr/bin/env python3
"""Generates the Manbitna progress page from specs/*/tasks.md and tools/progress/status.json.

Usage: python3 tools/progress/progress.py [OUT.html]. The counts come from the task lists; status.json holds
the hand-written lines (now, recently finished, waiting on the founder) and each feature's phase and note.
"""
import json, re, sys, html, datetime, pathlib
REPO = pathlib.Path(__file__).resolve().parents[2]
HERE = pathlib.Path(__file__).parent
status = json.loads((HERE / 'status.json').read_text())
TASK = re.compile(r'^\s*- \[([ xX])\] (T\d+)(.*)$')
ANDROID = re.compile(r'pending SDK|android/|\bAndroid\b|Kotlin|Compose test', re.I)
WAITING = re.compile(r'on staging|founder|appointed person|Arabic-speaking staff|pending 001 T009|Cloudflare account|real school', re.I)

feats = []
for f in status['features']:
    path = REPO / 'specs' / f['dir'] / 'tasks.md'
    c = dict(done=0, build=0, android=0, waiting=0)
    if path.exists():
        for line in path.read_text().splitlines():
            m = TASK.match(line)
            if not m: continue
            if m.group(1) in 'xX': c['done'] += 1
            elif ANDROID.search(line): c['android'] += 1
            elif WAITING.search(line): c['waiting'] += 1
            else: c['build'] += 1
    c['total'] = sum(c.values())
    feats.append({**f, **c})

def pct(n, t): return 0 if not t else round(100 * n / t)
pilot = [f for f in feats if f['pilot'] and f['total']]
P = {k: sum(f[k] for f in feats if f['pilot']) for k in ('done', 'build', 'android', 'waiting', 'total')}
planned_pilot = sum(1 for f in feats if f['pilot'])
unplanned = [f['num'] for f in feats if f['pilot'] and not f['total']]
web_total = P['done'] + P['build']
e = html.escape
now = datetime.datetime.now(datetime.timezone.utc).strftime('%-d %B %Y, %H:%M UTC')
PHASES = ['Spec', 'Plan', 'Tasks', 'Build', 'Done']

def bar(f):
    if not f['total']:
        return '<div class="bar empty" role="img" aria-label="No task list yet"><span>No task list yet</span></div>'
    segs = ''.join(f'<i class="s-{k}" style="flex-grow:{f[k]}"></i>' for k in ('done', 'build', 'android', 'waiting') if f[k])
    label = f"{f['done']} of {f['total']} tasks done; {f['build']} to build, {f['android']} Android, {f['waiting']} waiting"
    return f'<div class="bar" role="img" aria-label="{e(label)}">{segs}</div>'

def phase(f):
    i = PHASES.index(f['phase'])
    return ''.join(f'<li class="{"on" if j <= i else ""}{" cur" if j == i else ""}">{p}</li>' for j, p in enumerate(PHASES))

rows = []
for f in feats:
    counts = (f'<span class="num">{pct(f["done"], f["total"])}%</span><span class="sub">{f["done"]}/{f["total"]}</span>'
              if f['total'] else '<span class="num dim">—</span><span class="sub">not planned</span>')
    rows.append(f'''<li class="feat">
  <div class="fhead"><span class="fnum">{e(f["num"])}</span><span class="fname">{e(f["name"])}</span>{counts}</div>
  {bar(f)}
  <div class="fmeta"><ol class="phases" aria-label="Phase">{phase(f)}</ol><span class="note">{e(f["note"])}</span></div>
</li>''')

def items(lst): return ''.join(f'<li>{e(x)}</li>' for x in lst)
web_pct = pct(P['done'], web_total)
all_pct = pct(P['done'], P['total'])
out = f'''<title>Manbitna Progress</title>
<meta name="claude:viewport-fit-sides" content="cover">
<link rel="preconnect" href="https://fonts.googleapis.com">
<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Readex+Pro:wght@500;600&family=IBM+Plex+Sans:wght@400;500;600&family=IBM+Plex+Mono:wght@500&display=swap">
<style>
/* Layout: one column of feature rows under a pilot summary; status lists side by side when wide. */
:root {{
  --bg: #f6f7f5; --panel: #ffffff; --ink: #18211e; --muted: #5d6b66; --line: #dfe4e1;
  --done: #1f6b55; --build: #c9a227; --android: #7d8fb3; --waiting: #c0674a; --track: #e7ebe8;
  --display: "Readex Pro", "IBM Plex Sans", system-ui, sans-serif;
  --body: "IBM Plex Sans", system-ui, sans-serif; --mono: "IBM Plex Mono", ui-monospace, monospace;
}}
@media (prefers-color-scheme: dark) {{ :root:not([data-theme="light"]) {{
  --bg: #111816; --panel: #18211e; --ink: #e8eeeb; --muted: #9aaba4; --line: #2a3632;
  --done: #4fb393; --build: #d9b84a; --android: #93a6cc; --waiting: #db8a6e; --track: #24302c; color-scheme: dark; }} }}
:root[data-theme="dark"] {{
  --bg: #111816; --panel: #18211e; --ink: #e8eeeb; --muted: #9aaba4; --line: #2a3632;
  --done: #4fb393; --build: #d9b84a; --android: #93a6cc; --waiting: #db8a6e; --track: #24302c; color-scheme: dark; }}
body {{ background: var(--bg); color: var(--ink); font: 15px/1.5 var(--body); }}
.wrap {{ max-width: 980px; margin: 0 auto; padding-block: 28px 48px;
  padding-left: max(16px, env(safe-area-inset-left, 0px)); padding-right: max(16px, env(safe-area-inset-right, 0px));
  display: grid; gap: 28px; }}
h1, h2 {{ font-family: var(--display); font-weight: 600; margin: 0; text-wrap: balance; }}
h1 {{ font-size: 1.6rem; }} h2 {{ font-size: 1.05rem; }}
.top {{ display: flex; flex-wrap: wrap; justify-content: space-between; align-items: baseline; gap: 8px 24px; }}
.stamp {{ color: var(--muted); font-size: .85rem; }}
.summary {{ background: var(--panel); border: 1px solid var(--line); border-radius: 10px; padding: 20px; display: grid; gap: 14px; }}
.big {{ display: flex; flex-wrap: wrap; gap: 8px 28px; align-items: baseline; }}
.big b {{ font: 600 2.4rem/1 var(--display); font-variant-numeric: tabular-nums; }}
.big span {{ color: var(--muted); }}
.bar {{ display: flex; height: 12px; border-radius: 6px; overflow: hidden; background: var(--track); }}
.summary .bar {{ height: 18px; border-radius: 9px; }}
.bar i {{ display: block; min-width: 3px; }}
.bar.empty {{ height: auto; background: none; border: 1px dashed var(--line); border-radius: 6px; padding: 2px 8px; color: var(--muted); font-size: .8rem; }}
.s-done {{ background: var(--done); }} .s-build {{ background: var(--build); }}
.s-android {{ background: var(--android); }} .s-waiting {{ background: var(--waiting); }}
.legend {{ display: flex; flex-wrap: wrap; gap: 6px 18px; font-size: .85rem; color: var(--muted); margin: 0; padding: 0; list-style: none; }}
.legend li::before {{ content: ""; display: inline-block; width: 10px; height: 10px; border-radius: 3px; margin-inline-end: 6px; vertical-align: -1px; background: var(--c); }}
.feats {{ list-style: none; margin: 0; padding: 0; display: grid; gap: 4px; }}
.feat {{ display: grid; gap: 8px; padding: 14px 0; border-bottom: 1px solid var(--line); }}
.fhead {{ display: grid; grid-template-columns: 2.6rem 1fr auto auto; gap: 10px; align-items: baseline; }}
.fnum {{ font: 500 .85rem var(--mono); color: var(--muted); }}
.fname {{ font-weight: 600; min-width: 0; }}
.num {{ font: 600 1rem var(--display); font-variant-numeric: tabular-nums; }} .num.dim {{ color: var(--muted); }}
.sub {{ color: var(--muted); font-size: .8rem; font-variant-numeric: tabular-nums; min-width: 4.5rem; text-align: end; }}
.fmeta {{ display: flex; flex-wrap: wrap; gap: 6px 16px; align-items: center; }}
.phases {{ display: flex; gap: 2px; margin: 0; padding: 0; list-style: none; font-size: .72rem; letter-spacing: .03em; text-transform: uppercase; }}
.phases li {{ padding: 1px 7px; border-radius: 4px; color: var(--muted); background: var(--track); }}
.phases li.on {{ color: var(--panel); background: var(--done); opacity: .55; }}
.phases li.cur {{ opacity: 1; }}
.note {{ color: var(--muted); font-size: .85rem; min-width: 0; }}
.cols {{ display: grid; grid-template-columns: repeat(auto-fit, minmax(280px, 1fr)); gap: 16px; }}
.card {{ background: var(--panel); border: 1px solid var(--line); border-radius: 10px; padding: 16px 18px; display: grid; gap: 8px; align-content: start; }}
.card ul {{ margin: 0; padding-inline-start: 18px; display: grid; gap: 6px; }}
.card.ask {{ border-color: var(--waiting); }}
footer {{ color: var(--muted); font-size: .8rem; }}
@media (max-width: 520px) {{ .fhead {{ grid-template-columns: 2.2rem 1fr auto; }} .sub {{ display: none; }} }}
</style>
<div class="wrap">
  <header class="top"><h1>Manbitna progress</h1><span class="stamp">Updated {now}</span></header>
  <section class="summary" aria-label="Pilot summary">
    <h2>Founding-school pilot (features 001–007 and the design system)</h2>
    <div class="big"><b>{web_pct}%</b><span>of the planned web and server tasks done ({P["done"]} of {web_total})</span></div>
    <div class="bar" role="img" aria-label="{P['done']} done, {P['build']} to build, {P['android']} Android, {P['waiting']} waiting">
      <i class="s-done" style="flex-grow:{P['done']}"></i><i class="s-build" style="flex-grow:{P['build']}"></i><i class="s-android" style="flex-grow:{P['android']}"></i><i class="s-waiting" style="flex-grow:{P['waiting']}"></i></div>
    <ul class="legend">
      <li style="--c:var(--done)">Done {P["done"]}</li><li style="--c:var(--build)">To build {P["build"]}</li>
      <li style="--c:var(--android)">Android app {P["android"]}</li><li style="--c:var(--waiting)">Waiting on accounts or people {P["waiting"]}</li>
    </ul>
    <span class="stamp">All planned tasks, Android included: {all_pct}% done. Not counted yet: features {", ".join(unplanned)} have a finished spec but no task list.</span>
  </section>
  <section aria-label="Features"><ul class="feats">{"".join(rows)}</ul></section>
  <div class="cols">
    <section class="card"><h2>Now</h2><ul>{items(status["now"])}</ul></section>
    <section class="card"><h2>Recently finished</h2><ul>{items(status["recent"])}</ul></section>
    <section class="card ask"><h2>Waiting on you</h2><ul>{items(status["waiting_on_you"])}</ul></section>
  </div>
  <footer>Counted from each feature's task list (specs/NNN/tasks.md) in the repository. Android tasks wait for the Android SDK to be reachable from the build machine.</footer>
</div>
'''
dest = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else HERE / 'manbitna-progress.html'
dest.write_text(out)
print('pilot', P, 'web', web_pct, 'all', all_pct)
