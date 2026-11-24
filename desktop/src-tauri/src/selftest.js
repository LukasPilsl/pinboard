// Self-test driver, evaluated in the real webview by selftest.rs when PINBOARD_SELFTEST is set.
// Each step records {name, ok, detail}; the full report is pushed to the backend after every step.
(async () => {
  const inv = (c, a) => window.__TAURI_INTERNALS__.invoke(c, a || {});
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const q = (s) => document.querySelector(s);
  const t = (id) => q(`[data-testid="${id}"]`);
  const info = await inv('selftest_info');
  const phase = info.phase || 'main';
  const dir = info.dir;
  const report = { phase, info, steps: [], started: Date.now() };
  const push = (final) => inv('selftest_report', { json: JSON.stringify(report, null, 2), dom: final ? document.documentElement.outerHTML : null });
  const waitFor = async (fn, ms = 5000, what = 'condition') => {
    const end = Date.now() + ms;
    for (;;) {
      let v;
      try { v = fn(); } catch { v = null; }
      if (v) return v;
      if (Date.now() > end) throw new Error('timeout waiting for ' + what);
      await sleep(50);
    }
  };
  const step = async (name, fn) => {
    const s = { name, ok: false };
    report.steps.push(s);
    try { s.detail = await fn(); s.ok = true; } catch (e) { s.error = e && e.message ? `${e.message} | ${String(e.stack).split('\n').slice(0, 2).join(' < ')}` : String(e); }
    await push(false);
    return s;
  };
  const shot = (n) => inv('selftest_shot', { name: n }).catch(() => null);
  const click = (el) => { if (!el) throw new Error('missing element'); el.click(); };
  const ptr = (el, type, x, y, extra = {}) =>
    el.dispatchEvent(new PointerEvent(type, { bubbles: true, cancelable: true, composed: true, clientX: x, clientY: y, pointerId: 1, pointerType: 'mouse', isPrimary: true, button: 0, buttons: type === 'pointerup' ? 0 : 1, ...extra }));
  const tap = async (x, y) => {
    const el = document.elementFromPoint(x, y);
    ptr(el, 'pointermove', x, y, { buttons: 0 });
    await sleep(30);
    ptr(el, 'pointerdown', x, y);
    el.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, clientX: x, clientY: y }));
    await sleep(30);
    ptr(el, 'pointerup', x, y);
    el.dispatchEvent(new MouseEvent('mouseup', { bubbles: true, clientX: x, clientY: y }));
    el.dispatchEvent(new MouseEvent('click', { bubbles: true, clientX: x, clientY: y }));
    await sleep(60);
    return el;
  };
  const arm = async (el) => { ptr(el, 'pointerdown', 5, 5); await sleep(20); window.dispatchEvent(new PointerEvent('pointerup', { bubbles: true })); await sleep(100); };
  const dlgState = () => ['name-error', 'location-error', 'backend-error', 'open-error'].map((i) => t(i)?.textContent.trim()).filter(Boolean).join(' / ');
  const centre = (el) => { const b = el.getBoundingClientRect(); return { x: b.x + b.width / 2, y: b.y + b.height / 2 }; };
  const setVal = (el, v) => { Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(el, v); el.dispatchEvent(new Event('input', { bubbles: true })); };
  const holeScreen = (bb, hole) => {
    const mm = window.__pinboard.holeMm(bb, hole);
    const c = t('canvas'); const b = c.getBoundingClientRect();
    const k = Number(c.getAttribute('data-zoom'));
    return { x: b.x + Number(c.getAttribute('data-vx')) + mm[0] * k, y: b.y + Number(c.getAttribute('data-vy')) + mm[1] * k };
  };
  const lit = () => ({
    boardL: q('[data-testid="led-L"]')?.getAttribute('data-lit'),
    parts: [...document.querySelectorAll('[data-lit]')].filter((e) => !e.matches('[data-testid="led-L"]')).map((e) => `${e.getAttribute('data-testid') || e.tagName}:${e.getAttribute('data-lit')}`),
  });
  const done = async () => { report.finished = Date.now(); report.ok = report.steps.every((s) => s.ok); await push(true); };

  if (phase === 'reopen') {
    const exp = JSON.parse(info.expect || '{}');
    await step('reopen: shell with restored project', async () => {
      await waitFor(() => t('shell') && window.__pinboard, 8000, 'shell');
      await sleep(800);
      const s = window.__pinboard;
      const got = { title: document.title, parts: s.parts.length, bbs: s.bbs.length, wires: s.wires.length, via: s.wires.map((w) => w.via.length) };
      if (got.parts !== exp.parts || got.wires !== exp.wires || JSON.stringify(got.via) !== JSON.stringify(exp.via)) throw new Error('mismatch ' + JSON.stringify({ got, exp }));
      return got;
    });
    await shot('reopen');
    await done();
    await sleep(300);
    await inv('selftest_exit');
    return;
  }

  // (1) startup
  await step('1 start screen, window, font, icons', async () => {
    await waitFor(() => t('start-screen'), 5000, 'start screen');
    const fonts = [...document.fonts].map((f) => `${f.family}:${f.status}`);
    const cs = getComputedStyle(document.body).fontFamily;
    await document.fonts.ready;
    const interOk = document.fonts.check('14px "Inter Variable"');
    const icons = document.querySelectorAll('svg').length;
    if (!interOk) throw new Error('Inter not loaded: ' + JSON.stringify({ fonts, cs }));
    if (info.title !== 'Pinboard') throw new Error('title ' + info.title);
    info.frames = await inv('selftest_frames');
    const [iw, ih] = info.inner || [0, 0];
    const view = { innerWidth: window.innerWidth, innerHeight: window.innerHeight, clientH: document.documentElement.clientHeight, appH: t('shell')?.getBoundingClientRect().height ?? q('#app').getBoundingClientRect().height };
    if (Math.abs(view.innerHeight - ih) > 1 || Math.abs(view.innerWidth - iw) > 1) throw new Error('webview viewport differs from window: ' + JSON.stringify({ view, inner: info.inner }));
    return { view, title: info.title, inner: info.inner, scale: info.scale, bodyFont: cs, fonts, icons, docTitle: document.title };
  });
  await shot('1-start');

  // (2) board, zoom, pan
  await step('2 Uno card -> build mode, zoom, pan', async () => {
    click(t('board-uno'));
    await waitFor(() => t('board-art') && t('canvas'), 6000, 'board art');
    await sleep(600);
    const c = t('canvas'); const b = c.getBoundingClientRect();
    const z0 = Number(c.getAttribute('data-zoom'));
    for (let i = 0; i < 5; i++) { c.dispatchEvent(new WheelEvent('wheel', { bubbles: true, cancelable: true, deltaY: -120, clientX: b.x + b.width / 2, clientY: b.y + b.height / 2 })); await sleep(30); }
    await sleep(100);
    const z1 = Number(c.getAttribute('data-zoom'));
    const vx0 = c.getAttribute('data-vx');
    const x = b.x + 300, y = b.y + 300;
    ptr(c, 'pointerdown', x, y); await sleep(20); ptr(c, 'pointermove', x + 60, y + 40); await sleep(20); ptr(c, 'pointermove', x + 120, y + 80); ptr(c, 'pointerup', x + 120, y + 80);
    await sleep(100);
    const vx1 = c.getAttribute('data-vx');
    if (!(z1 > z0)) throw new Error(`wheel zoom did not change zoom ${z0} -> ${z1}`);
    if (vx0 === vx1) throw new Error('pan did not move view ' + vx0);
    click(document.querySelector('button[aria-label="Fit to view"]'));
    await sleep(300);
    return { z0, z1, vx0, vx1, pins: document.querySelectorAll('[data-testid^="pin-"]').length };
  });
  await shot('2-board');

  // (3) menu + template
  await step('3 menu opens; Templates > Blink loads hex + circuit, toast', async () => {
    click(t('menu-button'));
    await waitFor(() => t('menu-save'), 2000, 'menu');
    const items = [...document.querySelectorAll('[role=menuitem]')].map((e) => e.textContent.trim().slice(0, 30));
    await shot('3-menu');
    click(t('menu-button'));
    await sleep(200);
    const row = t('templates-row');
    row.dispatchEvent(new MouseEvent('mouseenter', { bubbles: true }));
    await waitFor(() => t('template-blink_classic'), 2000, 'templates flyout');
    click(t('template-blink_classic'));
    await waitFor(() => window.__pinboard.parts.length >= 2, 6000, 'template parts');
    await sleep(500);
    const s = window.__pinboard;
    const toasts = [...document.querySelectorAll('[data-testid="toast"]')].map((e) => e.textContent.trim());
    return { items, parts: s.parts.map((p) => `${p.id}:${p.component}`), wires: s.wires.length, toasts, status: q('[data-testid="run-state"]')?.textContent };
  });
  await shot('3-template');

  // (4) run
  await step('4 Run: LEDs blink at 1x; speed; stop; reset', async () => {
    click(document.querySelector('button[aria-label="Run"]'));
    await waitFor(() => /Running/.test(t('run-state').textContent), 3000, 'running');
    const samples = [];
    const t0 = Date.now();
    while (Date.now() - t0 < 3600) { samples.push({ ms: Date.now() - t0, st: t('sim-time').textContent.slice(0, 12), ...lit() }); await sleep(100); }
    report.samples4 = samples.filter((_, i) => i % 5 === 0);
    await shot('4-running');
    const key = (s) => `${s.boardL}|${s.parts.join(',')}`;
    const changes = samples.filter((s, i) => i && key(s) !== key(samples[i - 1])).length;
    const simTime1 = t('sim-time').textContent;
    const rate = async (ms) => { const a = Number(/t = ([\d.]+)/.exec(t('sim-time').textContent)[1]); await sleep(ms); const b = Number(/t = ([\d.]+)/.exec(t('sim-time').textContent)[1]); return (b - a) / (ms / 1000); };
    const r1 = await rate(1500);
    const sl = t('speed-slider');
    setVal(sl, '1000'); await sleep(400);
    const rMax = await rate(1500);
    const speedLabel = t('speed-value').textContent;
    const maxStatus = t('sim-time').textContent.replace(/\s+/g, ' ').trim();
    setVal(sl, '500'); await sleep(200);
    click(document.querySelector('button[aria-label="Stop"]'));
    await waitFor(() => /Stopped/.test(t('run-state').textContent), 3000, 'stopped');
    const stopT = t('sim-time').textContent; await sleep(500); const stopT2 = t('sim-time').textContent;
    click(document.querySelector('button[aria-label="Reset"]')); await sleep(400);
    const resetT = t('sim-time').textContent;
    if (changes < 2) throw new Error('LED did not change state: ' + JSON.stringify({ changes, first: samples[0], mid: samples[20] }));
    return { changes, distinct: [...new Set(samples.map(key))], simTime1, rateAt1x: r1, rateAtMax: rMax, speedLabel, maxStatus, stopT, stopT2, resetT };
  });

  // (5) part + wire + check
  await step('5 place part via UI, draw wire header->hole, Check', async () => {
    const s = window.__pinboard;
    const before = { parts: s.parts.length, wires: s.wires.length };
    const bbId = s.bbs[0].id;
    click(document.querySelector('button[aria-label="Fit to view"]'));
    await sleep(500);
    // place a pushbutton or second LED by arming from the panel and clicking a hole
    const item = document.querySelector('[data-testid^="part-"][data-testid*="resistor"]') || document.querySelector('[data-testid^="part-"]');
    await arm(item);
    if (!s.armed) throw new Error('part item did not arm');
    const h = holeScreen(bbId, 'b30');
    await tap(h.x - 30, h.y); // move ghost
    await tap(h.x, h.y);
    await sleep(200);
    const placed = s.parts.length - before.parts;
    q('body').dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    // wire tool
    await arm(t('part-wire-wire'));
    if (!s.armed || s.armed.kind !== 'wire') throw new Error('wire tool did not arm: ' + JSON.stringify(s.armed));
    const pin = t('pin-D12-IOH') || document.querySelector('[data-testid^="pin-D12"]');
    const pc = centre(pin);
    await tap(pc.x, pc.y);
    const hs = holeScreen(bbId, 'b40');
    await tap(hs.x, hs.y);
    await sleep(300);
    const wires = s.wires.length - before.wires;
    document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    click(document.querySelector('button[aria-label="Check circuit"]'));
    await waitFor(() => t('check-results') || t('check-ok') || document.querySelector('[data-testid="toast"]'), 4000, 'check result');
    const res = (t('check-results') || t('check-ok') || document.querySelector('[data-testid="toast"]'))?.textContent.trim();
    if (placed < 1) throw new Error('part not placed (armed click on hole): ' + JSON.stringify({ before, now: s.parts.length }));
    if (wires < 1) throw new Error('wire not created from pin click then hole click');
    return { placed, wires, checkResult: res };
  });
  await shot('5-parts-wire');

  // (6) save via dialog, rename, files
  await step('6 save project via dialog, rename; files on disk', async () => {
    const s = window.__pinboard;
    // add a waypoint to the first wire so the reopen test covers it
    const w = s.wires[s.wires.length - 1];
    const p0 = s.wirePath(w);
    s.setWireVia(w.id, [[p0[0][0] + 5, p0[0][1] + 5]]);
    await sleep(200);
    window.__pbExpect = { parts: s.parts.length, wires: s.wires.length, via: s.wires.map((x) => x.via.length) };
    click(t('menu-button')); await waitFor(() => t('menu-save')); click(t('menu-save'));
    await waitFor(() => t('save-dialog'), 3000, 'save dialog');
    setVal(t('project-name'), 'SelfTest');
    setVal(t('project-location'), dir);
    await sleep(150);
    click(t('save-submit'));
    await waitFor(() => !t('save-dialog'), 5000, 'dialog closed').catch((e) => { throw new Error(e.message + ' :: ' + dlgState() + ' :: name=' + t('project-name').value + ' loc=' + t('project-location').value); });
    await sleep(500);
    const ls1 = await inv('selftest_ls', { path: dir });
    const title1 = document.title;
    click(t('menu-button')); await waitFor(() => t('menu-rename')); click(t('menu-rename'));
    await waitFor(() => t('save-dialog'), 3000, 'rename dialog');
    setVal(t('project-name'), 'SelfRenamed');
    await sleep(100);
    click(t('save-submit'));
    await waitFor(() => !t('save-dialog'), 5000, 'rename closed').catch((e) => { throw new Error(e.message + ' :: ' + dlgState()); });
    await sleep(500);
    const ls2 = await inv('selftest_ls', { path: dir });
    report.expect = window.__pbExpect;
    return { ls1, title1, ls2, title2: document.title };
  });
  await shot('6-saved');

  // (7) program mode
  await step('7 Program mode: dialog, enable, Monaco, edit+save, verify, upload', async () => {
    const tabs = [...document.querySelectorAll('[role=tab]')].find((e) => /Program/.test(e.textContent));
    click(tabs);
    await waitFor(() => t('program-mode'), 4000, 'program mode');
    await waitFor(() => t('enable-dialog'), 4000, 'first-visit dialog');
    await shot('7-enable-dialog');
    click(t('enable'));
    await waitFor(() => t('editor') && t('editor').querySelector('.monaco-editor'), 15000, 'monaco').catch((e) => {
      throw new Error(e.message + ' :: editor=' + (t('editor') ? t('editor').outerHTML.slice(0, 200) : 'none') + ' :: pm=' + t('program-mode').innerText.replace(/\s+/g, ' ').slice(0, 300));
    });
    await sleep(800);
    const resources = performance.getEntriesByType('resource').map((r) => r.name.replace(/^.*\/\/[^/]+/, '').slice(0, 80));
    const text0 = t('editor').querySelector('.view-lines')?.textContent.slice(0, 80);
    // edit: replace the whole sketch with a fast blink (Cmd+A, type), then Cmd+S
    const ta = t('editor').querySelector('textarea');
    ta.focus();
    const key = (k, extra = {}) => ta.dispatchEvent(new KeyboardEvent('keydown', { key: k, code: 'Key' + k.toUpperCase(), keyCode: k.toUpperCase().charCodeAt(0), which: k.toUpperCase().charCodeAt(0), metaKey: true, bubbles: true, cancelable: true, ...extra }));
    key('a');
    await sleep(100);
    document.execCommand('insertText', false, 'void setup() { pinMode(LED_BUILTIN, OUTPUT); }\nvoid loop() { digitalWrite(LED_BUILTIN, HIGH); delay(200); digitalWrite(LED_BUILTIN, LOW); delay(200); } // pinboard selftest edit\n');
    await sleep(300);
    const dirtyShown = !!document.querySelector('[data-testid="file-list"] [class*=dirty], [data-testid="file-list"] .dot, [data-testid="file-list"] i');
    key('s');
    await sleep(600);
    const files = await inv('project_list_sources');
    const saved = await inv('source_read', { path: files.find((f) => f.endsWith('.ino')) });
    await shot('7-editor');
    if (!/pinboard selftest edit/.test(saved)) throw new Error('edit not saved to disk; typed? text0=' + text0 + ' saved=' + saved.slice(0, 120));
    // verify (skipped, not hung, when no arduino-cli is available)
    if (!info.cli) {
      await shot('7-editor-no-cli');
      return { skipped: 'verify/upload: no arduino-cli (set PINBOARD_ARDUINO_CLI)', saved: saved.slice(0, 60), text0 };
    }
    click(t('verify'));
    await waitFor(() => t('setup-help') || (!t('verify').disabled && /Done|error|Sketch uses|failed|Compilation/i.test(t('output-pane')?.textContent || '')), 90000, 'verify output');
    if (t('setup-help')) {
      await shot('7-setup-help');
      return { skipped: 'verify/upload: toolchain setup missing: ' + t('setup-help').textContent.replace(/\s+/g, ' ').slice(0, 160), saved: saved.slice(0, 60), text0 };
    }
    const verifyOut = (t('output-pane')?.textContent || '').trim().slice(-300);
    await shot('7-verified');
    click(t('upload'));
    await waitFor(() => !t('upload').disabled, 90000, 'upload finished');
    await sleep(800);
    const uploadOut = (t('output-pane')?.textContent || '').trim().slice(-300);
    // back to Build: the uploaded hex must be loaded and running, with the board LED toggling
    click([...document.querySelectorAll('[role=tab]')].find((e) => /Build/.test(e.textContent)));
    await waitFor(() => t('run-state'), 4000, 'build status bar');
    await sleep(500);
    const states = [];
    for (let i = 0; i < 30; i++) { states.push(t('run-state').textContent + ':' + q('[data-testid="led-L"]')?.getAttribute('data-lit')); await sleep(100); }
    const distinctL = new Set(states);
    if (!/Running/.test(t('run-state').textContent) || distinctL.size < 3) throw new Error('uploaded sketch not running/blinking: ' + [...distinctL].join(','));
    return { resources, text0, dirtyShown, saved: saved.slice(0, 60), verifyOut, uploadOut, distinctL: [...distinctL], serial: t('serial-status')?.textContent };
  });

  // (8) close with unsaved changes
  await step('8 close prompt + Cancel keeps window', async () => {
    const tabs = [...document.querySelectorAll('[role=tab]')].find((e) => /Build/.test(e.textContent));
    click(tabs); await sleep(500);
    const s = window.__pinboard;
    s.addBBFree && 0;
    const pc = s.parts[0];
    s.rotatePart(pc.id); // make the circuit dirty
    await sleep(300);
    await inv('selftest_close');
    await waitFor(() => t('confirm-dialog'), 4000, 'confirm dialog');
    const text = t('confirm-dialog').textContent.replace(/\s+/g, ' ').trim();
    await shot('8-close-prompt');
    click([...t('confirm-dialog').querySelectorAll('button')].find((b) => /Cancel/.test(b.textContent)));
    await sleep(600);
    const alive = await inv('selftest_alive');
    if (!alive) throw new Error('window closed after Cancel');
    return { text, alive };
  });

  await done();
  await sleep(300);
  await inv('selftest_exit');
})().catch(async (e) => {
  try { await window.__TAURI_INTERNALS__.invoke('log_frontend', { level: 'selftest-crash', message: String((e && e.stack) || e) }); } catch {}
});
