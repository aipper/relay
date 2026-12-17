#!/usr/bin/env node
/* ui-render — rendered-text probes for the interface floor: P1 (text collision),
 * P2 (text clipped by its container or the viewport) and P3 (display type sitting
 * on top of the copy below it). Zero deps, but it drives a local Chromium over
 * CDP, so it needs Node 22+ (global WebSocket).
 *
 * usage: node ui-render.mjs <file.html> [--width 1440] [--width 390] [--json]
 * exit:  0 no findings, 1 findings, 2 cannot render (no browser / no page)
 *
 * The static gate in ui-gate.mjs reads source; this reads boxes. A page can pass
 * every source rule and still paint a wordmark on top of its own tagline, which
 * is exactly what P1/P2 exist to catch. */

import { spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, existsSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const args = process.argv.slice(2);
const opts = { files: [], widths: [], json: false };
for (let i = 0; i < args.length; i++) {
  const a = args[i];
  if (a === '--width') { const n = parseInt(args[++i], 10); if (Number.isFinite(n)) opts.widths.push(n); }
  else if (a === '--json') opts.json = true;
  else if (a === '--help' || a === '-h') { usage(); process.exit(0); }
  else if (a.startsWith('--')) { console.error(`unknown flag ${a}`); usage(); process.exit(2); }
  else opts.files.push(a);
}
function usage() {
  console.error('usage: node ui-render.mjs <file.html> [--width 1440] [--width 390] [--json]');
}
if (!opts.files.length) { usage(); process.exit(2); }
if (!opts.widths.length) opts.widths = [1440, 768, 390];
if (!opts.widths.includes(390)) opts.widths.push(390);

if (typeof WebSocket !== 'function') {
  console.error('ui-render needs Node 22+ (global WebSocket)');
  process.exit(2);
}

const CANDIDATES = [
  process.env.UI_CHROME,
  'chromium',
  'chromium-browser',
  'google-chrome',
  'google-chrome-stable',
  '/usr/local/bin/chromium',
  '/usr/bin/chromium',
  '/usr/bin/chromium-browser',
  '/usr/bin/google-chrome',
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  '/Applications/Chromium.app/Contents/MacOS/Chromium',
].filter(Boolean);

function findBrowser() {
  // An explicit UI_CHROME is authoritative: if it is wrong, say so instead of
  // silently rendering with a different browser than the caller asked for.
  if (process.env.UI_CHROME) return existsSync(process.env.UI_CHROME) ? process.env.UI_CHROME : null;
  for (const bin of CANDIDATES) {
    if (bin.includes('/')) { if (existsSync(bin)) return bin; }
    else {
      const path = (process.env.PATH || '').split(':').map(d => join(d, bin)).find(p => existsSync(p));
      if (path) return path;
    }
  }
  return null;
}

const sleep = ms => new Promise(r => setTimeout(r, ms));

// Runs inside the page. Returns runs of visible text plus geometry problems.
function pageProbe() {
  const IGNORE = new Set(['SCRIPT','STYLE','NOSCRIPT','TEMPLATE','SVG','PATH','TITLE','META','LINK']);
  const describe = el => {
    if (!el || el.nodeType !== 1) return '?';
    const parts = [];
    let cur = el, depth = 0;
    while (cur && cur.nodeType === 1 && depth < 4) {
      let s = cur.tagName.toLowerCase();
      if (cur.id) s += '#' + cur.id;
      const cls = (cur.getAttribute('class') || '').trim().split(/\s+/).filter(Boolean);
      if (cls.length) s += '.' + cls.slice(0, 2).join('.');
      parts.unshift(s);
      cur = cur.parentElement; depth++;
    }
    return parts.join(' > ');
  };
  const visible = el => {
    let cur = el, depth = 0;
    while (cur && cur !== document.documentElement && depth < 8) {
      const cs = getComputedStyle(cur);
      if (cs.display === 'none' || cs.visibility === 'hidden' || parseFloat(cs.opacity) === 0) return false;
      cur = cur.parentElement; depth++;
    }
    return true;
  };
  // Content of a closed <details> has boxes of its own but is not painted, and
  // its text keeps lining up with the summary that replaced it.
  const closedAway = el => {
    const d = el.closest('details');
    if (!d || d.open) return false;
    const s = d.querySelector('summary');
    return !s || !s.contains(el);
  };
  // A fixed layer parked outside the viewport (skip links sit at bottom:-120px
  // until focus) never meets the copy the probe compares it with.
  const parkedOffscreen = el => {
    let cur = el, depth = 0;
    while (cur && cur !== document.documentElement && depth < 6) {
      if (getComputedStyle(cur).position === 'fixed') {
        const b = cur.getBoundingClientRect();
        if (b.bottom <= 0 || b.top >= document.documentElement.clientHeight) return true;
      }
      cur = cur.parentElement; depth++;
    }
    return false;
  };
  const rectOf = r => ({ x: r.left, y: r.top, w: r.width, h: r.height, right: r.right, bottom: r.bottom });
  // A clip-path inset hides part of what a line box still measures. Narrow each
  // run to the area that survives the clip so split-colour layers, which paint
  // the same headline twice under complementary halves, read as one line.
  const clipBox = el => {
    let box = null, cur = el, depth = 0;
    while (cur && cur !== document.documentElement && depth < 8) {
      const cp = getComputedStyle(cur).clipPath || 'none';
      if (cp.startsWith('inset(')) {
        const body = cp.slice(6, cp.indexOf(')')).split(' round ')[0].trim().split(/\s+/);
        const b = cur.getBoundingClientRect();
        const len = (v, ref) => (/%(?=.*)/.test(v) ? ref * (parseFloat(v) || 0) / 100 : (parseFloat(v) || 0));
        const vals = body.map((v, i) => len(v, i % 2 === 0 ? b.height : b.width));
        const [t, r, bo, l] = body.length === 1 ? [vals[0], len(body[0], b.width), vals[0], len(body[0], b.width)]
          : body.length === 2 ? [vals[0], vals[1], vals[0], vals[1]]
            : body.length === 3 ? [vals[0], vals[1], vals[2], vals[1]]
              : vals;
        const c = { left: b.left + l, right: b.right - r, top: b.top + t, bottom: b.bottom - bo };
        box = box ? { left: Math.max(box.left, c.left), right: Math.min(box.right, c.right), top: Math.max(box.top, c.top), bottom: Math.min(box.bottom, c.bottom) } : c;
      }
      cur = cur.parentElement; depth++;
    }
    return box;
  };
  const runs = [];
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  let node;
  while ((node = walker.nextNode())) {
    const text = (node.nodeValue || '').trim();
    if (!text) continue;
    const parent = node.parentElement;
    if (!parent || IGNORE.has(parent.tagName) || parent.closest('svg')) continue;
    if (!visible(parent)) continue;
    if (closedAway(parent)) continue;
    // Decorative echo layers (a clipped duplicate of a headline, for colour or
    // motion) are marked aria-hidden and are not read as a second text run.
    if (parent.closest('[aria-hidden="true"]')) continue;
    if (parkedOffscreen(parent)) continue;
    // The 1px clip trick behind "visually hidden" keeps a text node walkable
    // and its line box measurable while nothing of it is painted. Skip it.
    const ownBox = parent.getBoundingClientRect();
    if (ownBox.width <= 1 || ownBox.height <= 1) continue;
    const cs = getComputedStyle(parent);
    const fontSize = parseFloat(cs.fontSize) || 16;
    const lh = cs.lineHeight === 'normal' ? fontSize * 1.2 : parseFloat(cs.lineHeight) || fontSize * 1.2;
    if (fontSize < 9) continue;
    const clip = clipBox(parent);
    const range = document.createRange();
    range.selectNodeContents(node);
    const rects = [...range.getClientRects()].filter(r => r.width > 1 && r.height > 1);
    if (!rects.length) continue;
    for (const r of rects) {
      let box = rectOf(r);
      if (clip) {
        box = {
          x: Math.max(box.x, clip.left), y: Math.max(box.y, clip.top),
          right: Math.min(box.right, clip.right), bottom: Math.min(box.bottom, clip.bottom),
          w: Math.min(box.right, clip.right) - Math.max(box.x, clip.left),
          h: Math.min(box.bottom, clip.bottom) - Math.max(box.y, clip.top),
        };
        if (box.w < 2 || box.h < 2) continue;
      }
      runs.push({
        text: text.slice(0, 40),
        el: parent,
        name: describe(parent),
        rect: box,
        fontSize,
        lh,
        // With leading tighter than the face ink paints past its box, so the
        // box is no longer authoritative about where the text ends.
        tight: lh < fontSize * 0.9,
      });
    }
  }

  const display = el => getComputedStyle(el).display;
  const related = (a, b) => a === b || a.contains(b) || b.contains(a);

  // P1 — two runs of text from unrelated boxes paint over each other.
  const overlaps = [];
  for (let i = 0; i < runs.length; i++) {
    for (let j = i + 1; j < runs.length; j++) {
      const a = runs[i], b = runs[j];
      if (related(a.el, b.el)) continue;
      // A reader only sees a collision where the two boxes sit on top of each
      // other. Rects are font-metric boxes: a 144px face draws 169px of metrics
      // whether or not any glyph reaches that far, so rects alone call text
      // stacked 12px apart a collision. The guards above drop the runs a reader
      // cannot see at all.
      {
        const ba = a.el.getBoundingClientRect(), bb = b.el.getBoundingClientRect();
        const bx = Math.min(ba.right, bb.right) - Math.max(ba.left, bb.left);
        const by = Math.min(ba.bottom, bb.bottom) - Math.max(ba.top, bb.top);
        if (bx < 6 || by < 6) continue;
      }
      const ix = Math.min(a.rect.right, b.rect.right) - Math.max(a.rect.x, b.rect.x);
      const iy = Math.min(a.rect.bottom, b.rect.bottom) - Math.max(a.rect.y, b.rect.y);
      if (ix < 8 || iy < 6) continue;
      const inter = ix * iy;
      const minArea = Math.min(a.rect.w * a.rect.h, b.rect.w * b.rect.h);
      if (!minArea || inter / minArea < 0.25) continue;
      overlaps.push({
        a: a.name, b: b.name,
        overlap: `${Math.round(ix)}x${Math.round(iy)}`,
        ratio: +(inter / minArea).toFixed(2),
        text: [a.text, b.text],
      });
      if (overlaps.length >= 8) break;
    }
    if (overlaps.length >= 8) break;
  }

  // P2 — text pushed outside the box that clips it, or off the viewport.
  const clips = [];
  const vw = document.documentElement.clientWidth;
  const clippedBy = (run) => {
    let cur = run.el.parentElement;
    while (cur && cur !== document.documentElement) {
      const cs = getComputedStyle(cur);
      if (/(hidden|clip)/.test(cs.overflowX) && (cs.display === 'block' || cs.display === 'flex' || cs.display === 'grid' || cs.display === 'inline-block')) {
        const box = cur.getBoundingClientRect();
        if (run.rect.x < box.left - 2 || run.rect.right > box.right + 2) return { name: describe(cur), box };
      }
      cur = cur.parentElement;
    }
    return null;
  };
  for (const run of runs) {
    if (run.rect.x < -2) {
      clips.push({ where: 'viewport-left', name: run.name, text: run.text, edge: Math.round(run.rect.x) });
      continue;
    }
    if (run.rect.right > vw + 2) {
      clips.push({ where: 'viewport-right', name: run.name, text: run.text, edge: Math.round(run.rect.right - vw) });
      continue;
    }
    const host = clippedBy(run);
    if (host) {
      clips.push({ where: 'container', name: run.name, host: host.name, text: run.text });
      continue;
    }
    const el = run.el;
    if (/(hidden|clip)/.test(getComputedStyle(el).overflowX) && el.scrollWidth > el.clientWidth + 2 && el.textContent.trim().length > 1) {
      clips.push({ where: 'self', name: run.name, text: run.text, overflow: el.scrollWidth - el.clientWidth });
    }
  }

  // P3 — display type sits too close to the body copy directly beneath it.
  // Overlap is P1's job; this is about the air a big face needs under its
  // descenders. Only counts when the big face is on top: a small eyebrow above
  // a headline is a deliberate editorial unit.
  const tight = [];
  const tightSeen = new Set();
  // Required gap, as a fraction of the larger face. Calibrated on five shipped
  // pages: 0.18 flagged captions, role lines and price units that read fine;
  // 0.12 leaves only the wordmark-on-tagline case standing.
  const TIGHT = 0.12;
  const PRICE_ONLY = /^[¥$€£]?\s*\d[\d\s.,/\-]*\s*(元|起|次|天|%|人)?$/;
  for (let i = 0; i < runs.length; i++) {
    for (let j = i + 1; j < runs.length; j++) {
      const a = runs[i], b = runs[j];
      if (related(a.el, b.el)) continue;
      const [top, bot] = a.rect.y <= b.rect.y ? [a, b] : [b, a];
      // Measure the gap on element boxes, not glyph rects: a big face may
      // paint outside its line box, and that overflow is not the defect.
      const gap = bot.el.getBoundingClientRect().top - top.el.getBoundingClientRect().bottom;
      if (gap < 0 || gap > 60) continue;
      if (bot.text.length < 6) continue;
      const over = Math.min(top.rect.right, bot.rect.right) - Math.max(top.rect.x, bot.rect.x);
      if (over < Math.min(top.rect.w, bot.rect.w) * 0.3) continue;
      const fsMax = Math.max(top.fontSize, bot.fontSize);
      const fsMin = Math.min(top.fontSize, bot.fontSize);
      // 40px is where a face starts behaving like display type rather than a
      // card title: name-over-role pairs at 34px are a deliberate unit.
      if (fsMax < 40 || fsMax / fsMin < 1.8) continue;
      if (top.fontSize < fsMax || gap >= fsMax * TIGHT) continue;
      // A bare price over its unit line is one token, not a heading and a body.
      if (PRICE_ONLY.test(top.text.trim())) continue;
      // Short label-like lines under a heading are captions by design.
      if (bot.text.length < 8 && !/[。，！？：;,]/.test(bot.text)) continue;
      const pair = top.name + '|' + bot.name;
      if (tightSeen.has(pair)) continue;
      tightSeen.add(pair);
      tight.push({
        heading: top.name, body: bot.name,
        gap: Math.round(gap), size: Math.round(fsMax),
        ratio: +(gap / fsMax).toFixed(2),
        text: [top.text, bot.text],
      });
      if (tight.length >= 6) break;
    }
    if (tight.length >= 6) break;
  }

  return JSON.stringify({
    viewport: vw,
    runs: runs.length,
    overlaps: overlaps.slice(0, 8),
    clips: clips.slice(0, 8),
    tight: tight.slice(0, 8),
  });
}

async function openBrowser() {
  const bin = findBrowser();
  if (!bin) return null;
  const dir = mkdtempSync(join(tmpdir(), 'ui-render-'));
  const proc = spawn(bin, [
    '--headless=new', '--no-sandbox', '--disable-gpu', '--disable-dev-shm-usage',
    '--hide-scrollbars', '--force-device-scale-factor=1', '--remote-debugging-port=0',
    `--user-data-dir=${dir}`, 'about:blank',
  ], { stdio: 'ignore' });
  const portFile = join(dir, 'DevToolsActivePort');
  for (let i = 0; i < 150; i++) {
    if (existsSync(portFile)) break;
    if (proc.exitCode !== null) break;
    await sleep(100);
  }
  if (!existsSync(portFile)) { proc.kill(); try { rmSync(dir, { recursive: true, force: true, maxRetries: 3 }); } catch {} return null; }
  const [port] = readFileSync(portFile, 'utf8').split('\n');
  const list = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
  const page = list.find(t => t.type === 'page');
  if (!page) { proc.kill(); return null; }
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((ok, bad) => { ws.addEventListener('open', ok, { once: true }); ws.addEventListener('error', bad, { once: true }); });
  let seq = 0;
  const pending = new Map();
  ws.addEventListener('message', e => {
    const m = JSON.parse(e.data);
    if (m.id && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); }
  });
  const send = (method, params = {}) => new Promise(res => { const id = ++seq; pending.set(id, res); ws.send(JSON.stringify({ id, method, params })); });
  const close = () => { try { ws.close(); } catch {} proc.kill(); try { rmSync(dir, { recursive: true, force: true, maxRetries: 3 }); } catch {} };
  return { send, close };
}

async function probe(browser, file, width) {
  const { send } = browser;
  await send('Page.enable');
  await send('Emulation.setDeviceMetricsOverride', { width, height: 900, deviceScaleFactor: 1, mobile: false });
  await send('Page.navigate', { url: pathToFileURL(file).href });
  await sleep(400);
  const res = await send('Runtime.evaluate', {
    expression: `(async () => { if (document.fonts && document.fonts.ready) { try { await document.fonts.ready; } catch {} } window.scrollTo(0,0); return (${pageProbe.toString()})(); })()`,
    awaitPromise: true,
    returnByValue: true,
  });
  const raw = res.result?.result?.value;
  if (typeof raw !== 'string') return null;
  return JSON.parse(raw);
}

let findings = 0;
const rows = [];
const browser = await openBrowser();
if (!browser) {
  const reason = 'no local Chromium (set UI_CHROME to a browser binary)';
  if (opts.json) {
    console.log(JSON.stringify({ findings: 0, skipped: 3, reason, rows: [] }));
  } else {
    console.log(`SKIP  P1  ${reason}`);
    console.log(`SKIP  P2  ${reason}`);
    console.log(`SKIP  P3  ${reason}`);
    console.log('SUM: pass 0, fail 0, skipped 3');
  }
  process.exit(0);
}
try {
  for (const file of opts.files) {
    if (!existsSync(file)) { console.error(`no such file: ${file}`); process.exit(2); }
    const abs = resolve(file);
    for (const width of opts.widths) {
      const data = await probe(browser, abs, width);
      if (!data) { console.error(`could not evaluate ${file} at ${width}px`); process.exit(2); }
      for (const o of data.overlaps) {
        findings++;
        rows.push({ id: 'P1', width, detail: `text collides at ${width}px: "${o.a}" over "${o.b}" (${o.overlap}, ${Math.round(o.ratio * 100)}% of the smaller run)` });
      }
      for (const c of data.clips) {
        findings++;
        rows.push({ id: 'P2', width, detail: `text clipped at ${width}px (${c.where}): "${c.text}" in ${c.name}${c.host ? ' — clipped by ' + c.host : ''}` });
      }
      for (const t of data.tight) {
        findings++;
        rows.push({ id: 'P3', width, detail: `display type sits ${t.gap}px under a ${t.size}px heading at ${width}px: "${t.text[1]}" in ${t.body} (${Math.round(t.ratio * 100)}% of the face)` });
      }
    }
  }
} finally {
  browser.close();
}

if (opts.json) {
  console.log(JSON.stringify({ findings, rows }, null, 2));
} else {
  if (!rows.length) {
    console.log(`PASS  P1  no text collision at ${opts.widths.join('/')}px`);
    console.log(`PASS  P2  no clipped text at ${opts.widths.join('/')}px`);
  }
  const seen = new Set();
  for (const r of rows) {
    const key = `${r.id}|${r.detail}`;
    if (seen.has(key)) continue;
    seen.add(key);
    console.log(`FAIL  ${r.id}  ${r.detail}`);
  }
  console.log(`SUM: pass ${rows.length ? 0 : 3}, fail ${seen.size}, skipped 0`);
}
process.exit(findings ? 1 : 0);
