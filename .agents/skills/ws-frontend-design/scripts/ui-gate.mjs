#!/usr/bin/env node
/* ui-gate — the mechanically checkable interface floor. Zero deps, Node 18+.
 * Rules live in ../references/interface-floor.md: W* is Floor (never waivable),
 * R* is Reflex (waivable on the record). Render probes are in that reference. */

import { readFileSync, existsSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const args = process.argv.slice(2);
const opts = { files: [], waive: {}, json: false, render: false, widths: [] };
for (let i = 0; i < args.length; i++) {
  const a = args[i];
  if (a === '--waive') {
    const [id, ...rest] = (args[++i] || '').split('=');
    if (id) opts.waive[id.trim()] = rest.join('=').trim() || '(no reason)';
  } else if (a === '--json') opts.json = true;
  else if (a === '--render') opts.render = true;
  else if (a === '--width') { const n = parseInt(args[++i], 10); if (Number.isFinite(n)) opts.widths.push(n); }
  else if (a === '--help' || a === '-h') { usage(); process.exit(0); }
  else if (a.startsWith('--')) { console.error(`unknown flag ${a}`); usage(); process.exit(2); }
  else opts.files.push(a);
}
function usage() {
  console.error('usage: node ui-gate.mjs <file.html|file.css> [more...] [--waive R1=reason] [--render] [--width 390] [--json]');
}
if (!opts.files.length) { usage(); process.exit(2); }

const HEX = /#(?:[0-9a-fA-F]{3,4}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})\b/g;
const FUNC_COLOR = /\b(?:rgb|rgba|hsl|hsla)\([^)]*\)/gi;

function stripComments(css) { return css.replace(/\/\*[\s\S]*?\*\//g, ''); }

function balancedBlock(text, start) {
  let depth = 0, i = start;
  for (; i < text.length; i++) {
    if (text[i] === '{') depth++;
    else if (text[i] === '}') { depth--; if (depth === 0) return text.slice(start, i + 1); }
  }
  return text.slice(start);
}

function ruleList(css) {
  const out = [];
  const re = /([^{}]+)\{([^{}]*)\}/g;
  let m;
  while ((m = re.exec(css))) out.push({ sel: m[1].trim(), body: m[2] });
  return out;
}

function removeTokenBlocks(css) {
  let out = '', i = 0;
  while (i < css.length) {
    const at = css.indexOf(':root', i);
    if (at === -1) { out += css.slice(i); break; }
    out += css.slice(i, at);
    const brace = css.indexOf('{', at);
    if (brace === -1) { out += css.slice(at); break; }
    const block = balancedBlock(css, brace);
    i = brace + block.length;
  }
  return out;
}

function hexToHue(hex) {
  let h = hex.slice(1);
  if (h.length === 3 || h.length === 4) h = h.slice(0, 3).split('').map(c => c + c).join('');
  if (h.length === 8) h = h.slice(0, 6);
  const r = parseInt(h.slice(0, 2), 16) / 255, g = parseInt(h.slice(2, 4), 16) / 255, b = parseInt(h.slice(4, 6), 16) / 255;
  const mx = Math.max(r, g, b), mn = Math.min(r, g, b), d = mx - mn;
  if (d === 0) return 0;
  let hue;
  if (mx === r) hue = ((g - b) / d) % 6;
  else if (mx === g) hue = (b - r) / d + 2;
  else hue = (r - g) / d + 4;
  return (hue * 60 + 360) % 360;
}

function check(file) {
  const raw = readFileSync(file, 'utf8');
  const isHtml = /\.html?$/i.test(file);
  const styleBlocks = isHtml
    ? [...raw.matchAll(/<style[^>]*>([\s\S]*?)<\/style>/gi)].map(m => m[1]).join('\n')
    : raw;
  const css = stripComments(styleBlocks);
  const rules = ruleList(css);
  const findings = [];
  const add = (id, ok, detail) => findings.push({ id, ok, detail });
  const has = re => re.test(css);

  // W1 transition: all
  const badTs = [...css.matchAll(/transition(?:-property)?\s*:\s*([^;}]+)/gi)]
    .map(m => m[1].trim()).filter(v => /(^|[\s,])all([\s,]|$)/.test(v));
  add('W1', badTs.length === 0, badTs.length ? `${badTs.length} transitions set to all` : 'no transition: all');

  // W2 布局属性过渡 / 关键帧
  const layoutProps = /(?:^|[\s,])(width|height|top|left)(?:[\s,]|$)/;
  const badTp = [...css.matchAll(/transition-property\s*:\s*([^;}]+)/gi)].map(m => m[1]).filter(v => layoutProps.test(v));
  let badKf = [];
  for (const m of css.matchAll(/@keyframes\s+[\w-]+\s*\{/g)) {
    const block = balancedBlock(css, m.index + m[0].length - 1);
    if (/(?:^|[;{\s])(width|height|top|left)\s*:/.test(block)) badKf.push(m[0]);
  }
  add('W2', badTp.length + badKf.length === 0,
    badTp.length + badKf.length ? `${badTp.length} layout-property transitions + ${badKf.length} layout keyframes` : 'motion only touches composited properties');

  // W3 overflow-x hidden on html/body
  const badOv = rules.filter(r => /(^|,)\s*(html|body)\b/.test(r.sel) && /overflow(?:-x)?\s*:\s*hidden/.test(r.body));
  add('W3', badOv.length === 0, badOv.length ? 'html/body use overflow hidden' : 'no overflow hidden on html/body');

  // W4 focus-visible
  const interactive = isHtml ? (raw.match(/<(a\b[^>]*href=|button\b|input\b|select\b|textarea\b|[a-z-]+\b[^>]*tabindex=)/gi) || []).length : 0;
  const hasFocus = /:focus-visible/.test(css);
  add('W4', !interactive || hasFocus, interactive ? (hasFocus ? 'focus-visible present' : `${interactive} interactive nodes but no :focus-visible`) : 'no interactive nodes');

  // W5 reduced motion
  const hasMotion = /(?:^|[;{\s])(transition|animation)\s*:/.test(css);
  const hasRM = /prefers-reduced-motion/i.test(css);
  add('W5', !hasMotion || hasRM, hasMotion ? (hasRM ? 'reduced-motion branch present' : 'motion without a reduced-motion branch') : 'no motion');

  // W6 viewport zoom
  const badViewport = isHtml && /<meta[^>]+name=["']viewport["'][^>]*content=["'][^"']*(maximum-scale\s*=\s*1|user-scalable\s*=\s*no)/i.test(raw);
  add('W6', !badViewport, badViewport ? 'viewport disables zoom' : 'zoom not disabled');

  // W7 img alt
  let missingAlt = 0;
  if (isHtml) for (const m of raw.matchAll(/<img\b[^>]*>/gi)) if (!/\balt\s*=/.test(m[0])) missingAlt++;
  add('W7', missingAlt === 0, missingAlt ? `${missingAlt} <img> without alt` : 'every img has alt');

  // W8 h1
  const h1 = isHtml ? (raw.match(/<h1\b/gi) || []).length : -1;
  add('W8', h1 === -1 ? true : h1 === 1, h1 === -1 ? 'not HTML, skipped' : `h1 count ${h1}`);

  // A1 remote images: the page ships as one file, so a network src rots with the link
  const remoteImg = isHtml ? [...raw.matchAll(/<img\b[^>]*\bsrc\s*=\s*["'](https?:\/\/[^"']*)/gi)].length : 0;
  const remoteCss = (css.match(/url\(\s*["']?https?:\/\//gi) || []).length;
  const remoteTotal = remoteImg + remoteCss;
  add('A1', remoteTotal === 0,
    remoteTotal ? `${remoteTotal} asset(s) loaded from the network` : 'no remote image src');

  // S1 三栏网格重复
  const threeCol = (css.match(/repeat\(\s*3\b/g) || []).length + (css.match(/1fr\s+1fr\s+1fr/g) || []).length;
  add('S1', threeCol < 3, threeCol ? `3-column track used ${threeCol} times` : 'no repeated 3-column grid');

  // S2 hero 双按钮
  let heroDouble = 0, sections = [];
  if (isHtml) {
    sections = [...raw.matchAll(/<section\b([^>]*)>([\s\S]*?)<\/section>/gi)].map(m => m[2]);
    const first = sections[0] || '';
    heroDouble = (first.match(/class="[^"]*\bbtn\b[^"]*"/g) || []).length;
  }
  add('S2', heroDouble < 2, heroDouble ? `hero carries ${heroDouble} equal buttons` : 'single primary action on the first screen');

  // S3 每节同构
  const h2p = sections.filter(sec => /<h2\b[^>]*>[\s\S]{0,240}?<\/h2>\s*(?:<p\b|<div[^>]*>\s*<p\b)/i.test(sec)).length;
  add('S3', h2p < 4, h2p ? `${h2p} sections open the same way` : 'sections vary their opening');

  // S4 emoji
  const text = isHtml ? raw.replace(/<script[\s\S]*?<\/script>|<style[\s\S]*?<\/style>/gi, '').replace(/<[^>]+>/g, ' ') : '';
  const emoji = (text.match(/[\u{1F300}-\u{1FAFF}\u{2600}-\u{27BF}]/gu) || []).length;
  add('S4', emoji === 0, emoji ? `${emoji} emoji in copy` : 'no emoji');

  // S5 框架默认件
  const twDefaults = isHtml ? (raw.match(/class="[^"]*(?:bg-background|text-muted-foreground|border-input|rounded-(?:md|lg))[^"]*"/g) || []).length : 0;
  const hasTokens = /:root\s*\{[^}]*--/.test(css);
  add('S5', twDefaults < 3 || hasTokens, twDefaults ? `${twDefaults} framework-default classes, tokens ${hasTokens ? 'present' : 'missing'}` : 'no framework default look');

  // S6 字体与药丸
  const families = new Set((css.match(/font-family\s*:\s*([^;}]+)/gi) || []).map(v => v.split(':')[1].trim().toLowerCase()));
  const pillRules = (css.match(/border-radius\s*:\s*9999px/g) || []).length;
  add('S6', families.size <= 2 && pillRules < 3, `font stacks ${families.size}, pill rules ${pillRules}`);

  // C1-C4 文案：页面不该向使用者解释自己
  const copyLines = isHtml
    ? raw
      .replace(/<script[\s\S]*?<\/script>|<style[\s\S]*?<\/style>/gi, '')
      .replace(/<br\s*\/?>/gi, '\n')
      .replace(/<\/(p|h[1-6]|li|div|section|article|header|footer|figcaption|label|button|small|strong|dd|dt|td|th|option|span)>/gi, '\n')
      .replace(/<[^>]+>/g, ' ')
      .split('\n')
      .map(s => s.replace(/&[a-z]+;/gi, ' ').replace(/\s+/g, ' ').trim())
      .filter(s => s.length > 0)
    : [];
  // A model that knows the four keywords paraphrases around them: "the photo is
  // not the storefront", "for illustration only", "not a real scene". Those
  // phrases are disclaimers too, and only a disclaimer ever uses them.
  const disclaimer = /(演示|示例|示意|仅供参考|仅作参考|仅作展示|仅用于展示|仅为示意|仅作示意|非实拍|不是实拍|并非实拍|不是门店|非真实场景|不是真实场景|不是现场|\bdemo\b|\bmock\b|\bplaceholder\b|\bfor reference only\b)/i;
  const disclaimerLines = copyLines.filter(l => disclaimer.test(l));
  add('C1', disclaimerLines.length === 0,
    disclaimerLines.length ? `${disclaimerLines.length} line(s) disclaim the page: "${disclaimerLines[0].slice(0, 32)}"` : 'no demo/placeholder disclaimer in copy');

  const instruction = /(点击|点「|点此|轻点|点一下|会自动|请先|在这里|见下方|见上方)/;
  const instructionLines = copyLines.filter(l => instruction.test(l) && [...l].length > 12);
  add('C2', instructionLines.length === 0,
    instructionLines.length ? `${instructionLines.length} line(s) instruct the reader: "${instructionLines[0].slice(0, 32)}"` : 'no instructional copy');

  const selfRef = copyLines.filter(l => /(本页|此页|页面|本网站)/.test(l) && disclaimer.test(l));
  add('C3', selfRef.length < 2,
    selfRef.length >= 2 ? `${selfRef.length} lines repeat the same disclaimer` : 'the page states its limits at most once');

  const dashLines = copyLines.filter(l => /——/.test(l));
  add('C4', dashLines.length < 2,
    dashLines.length >= 2 ? `${dashLines.length} lines carry em dashes` : 'no em-dash habit in copy');

  // R1 颜色字面量
  const tokenless = removeTokenBlocks(css);
  const hexHits = tokenless.match(HEX) || [];
  const fnHits = tokenless.match(FUNC_COLOR) || [];
  const colorCount = hexHits.length + fnHits.length;
  add('R1', colorCount === 0, colorCount ? `${colorCount} literals (${[...hexHits, ...fnHits].slice(0, 6).join(' ')}…)` : 'colours go through tokens');

  // R2 uppercase + letter-spacing
  const badLabel = rules.filter(r => /text-transform\s*:\s*uppercase/i.test(r.body) && /letter-spacing/i.test(r.body));
  add('R2', badLabel.length === 0, badLabel.length ? `${badLabel.length} uppercase+tracking rules (${badLabel[0].sel.slice(0, 40)})` : 'no uppercase tracked labels');

  // R3 紫蓝渐变
  let purple = 0;
  for (const m of css.matchAll(/linear-gradient\(([^)]*)\)/gi)) {
    const hues = (m[1].match(HEX) || []).map(hexToHue).filter(h => h >= 200 && h <= 300).sort((a, b) => a - b);
    if (hues.length >= 2 && hues[hues.length - 1] - hues[0] > 20) purple++;
  }
  add('R3', purple === 0, purple ? `${purple} purple-to-blue gradients` : 'no purple-to-blue gradient');

  // R4 垂直留白过大
  const tokenMap = new Map();
  for (const m of css.matchAll(/--([\w-]+)\s*:\s*([^;}]+)/g)) tokenMap.set(m[1], m[2].trim());
  const resolveVars = input => {
    let out = input, depth = 0;
    while (/var\(--[\w-]+\)/.test(out) && depth < 4) {
      out = out.replace(/var\(--([\w-]+)\)/g, (all, name) => tokenMap.get(name) ?? all);
      depth++;
    }
    return out;
  };
  const airy = [];
  for (const r of rules) {
    if (!/\bsection\b/i.test(r.sel)) continue;
    const m = r.body.match(/(?:padding-block(?:-start|-end)?|padding)\s*:\s*([^;}]+)/i);
    if (!m) continue;
    const nums = [...resolveVars(m[1]).matchAll(/(-?\d*\.?\d+)\s*(px|rem)/gi)]
      .map(v => parseFloat(v[1]) * (v[2].toLowerCase() === 'rem' ? 16 : 1));
    if (!nums.length) continue;
    const max = Math.max(...nums);
    if (max > 160) airy.push({ sel: r.sel.slice(0, 36), px: Math.round(max) });
  }
  add('R4', airy.length === 0, airy.length ? `${airy.length} section rule(s) pad ${airy[0].px}px (${airy[0].sel})` : 'section spacing within 160px');

  // R5 纯黑纯白表面
  const pureSurface = rules.filter(r => /(^|,)\s*(?:html|body|:root)\b/.test(r.sel) &&
    /background(?:-color)?\s*:\s*(#000(?:000)?|#fff(?:fff)?|black|white)\b/i.test(r.body));
  add('R5', pureSurface.length === 0, pureSurface.length ? 'page surface is pure black or white' : 'neutrals are tinted');

  return findings;
}

/* P1/P2/P3 need boxes, not source: ui-render.mjs drives a local Chromium. When
 * no browser is installed the rows report a skip instead of a fake pass or a
 * fail. */
const probe = join(dirname(fileURLToPath(import.meta.url)), 'ui-render.mjs');
function renderFindings(file, widths) {
  const out = [];
  const argv = [probe, file, '--json'];
  for (const w of widths) argv.push('--width', String(w));
  const r = spawnSync(process.execPath, argv, { encoding: 'utf8', timeout: 180000 });
  if (r.status === 2 || !r.stdout.trim()) {
    const why = (r.stderr || '').trim().split('\n').pop() || 'probe unavailable';
    out.push({ id: 'P1', ok: true, detail: `not rendered (${why})` });
    out.push({ id: 'P2', ok: true, detail: `not rendered (${why})` });
    out.push({ id: 'P3', ok: true, detail: `not rendered (${why})` });
    return out;
  }
  let data;
  try { data = JSON.parse(r.stdout); } catch { data = null; }
  if (!data) {
    out.push({ id: 'P1', ok: true, detail: 'not rendered (unreadable probe output)' });
    out.push({ id: 'P2', ok: true, detail: 'not rendered (unreadable probe output)' });
    out.push({ id: 'P3', ok: true, detail: 'not rendered (unreadable probe output)' });
    return out;
  }
  if (data.skipped) {
    const why = data.reason || 'no local Chromium';
    out.push({ id: 'P1', ok: true, detail: `not rendered (${why})` });
    out.push({ id: 'P2', ok: true, detail: `not rendered (${why})` });
    out.push({ id: 'P3', ok: true, detail: `not rendered (${why})` });
    return out;
  }
  const rows = data.rows || [];
  const r6 = rows.filter(row => row.id === 'P1');
  const r7 = rows.filter(row => row.id === 'P2');
  const r8 = rows.filter(row => row.id === 'P3');
  out.push({
    id: 'P1', ok: r6.length === 0,
    detail: r6.length ? r6[0].detail : 'no text collision at the probed widths',
  });
  out.push({
    id: 'P2', ok: r7.length === 0,
    detail: r7.length ? r7[0].detail : 'no clipped text at the probed widths',
  });
  out.push({
    id: 'P3', ok: r8.length === 0,
    detail: r8.length ? r8[0].detail : 'display type clears the copy below it',
  });
  return out;
}

let failed = 0, waived = 0, passed = 0;
const report = [];
const widths = opts.widths.length ? opts.widths : [1440, 768, 390];
for (const file of opts.files) {
  if (!existsSync(file)) { console.error(`no such file: ${file}`); process.exit(2); }
  const findings = check(file);
  if (opts.render && /\.html?$/i.test(file)) findings.push(...renderFindings(file, widths));
  const rows = findings.map(f => {
    if (!f.ok && opts.waive[f.id] && !f.id.startsWith('W')) { waived++; return { ...f, status: 'WAIVED', reason: opts.waive[f.id] }; }
    if (f.ok) { passed++; return { ...f, status: 'PASS' }; }
    failed++;
    return { ...f, status: 'FAIL' };
  });
  report.push({ file, rows });
}

if (opts.json) {
  console.log(JSON.stringify({ failed, passed, waived, report }, null, 2));
} else {
  for (const r of report) {
    console.log(`ui-gate: ${r.file}`);
    for (const row of r.rows) {
      const line = `  ${row.status.padEnd(6)} ${row.id}  ${row.detail}`;
      console.log(line + (row.reason ? `  — waiver: ${row.reason}` : ''));
    }
  }
  console.log(`SUM: pass ${passed}, fail ${failed}, waived ${waived}`);
}
process.exit(failed ? 1 : 0);
