// Pure-Node verification of static/js/sheet-reader.js against all 19 synthetic fixtures
// in tests/fixtures/sheet-reading/, plus model/privacy checks and optional SC-007 comparison.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const ROOT = path.resolve(path.dirname(new URL(import.meta.url).pathname), '../..');
const FIXTURES = path.join(ROOT, 'tests/fixtures/sheet-reading');
const reader = require(path.join(ROOT, 'static/js/sheet-reader.js'));
const spec = JSON.parse(fs.readFileSync(path.join(ROOT, 'static/data/layout_v1.json'), 'utf8'));

function decodePngLuma(filePath) {
  const buf = fs.readFileSync(filePath);
  assert.deepEqual(Array.from(buf.subarray(0, 8)), [137, 80, 78, 71, 13, 10, 26, 10], 'valid PNG signature');
  let off = 8;
  let width = 0, height = 0, bitDepth = 0, colorType = 0;
  const idat = [];
  while (off < buf.length) {
    const len = buf.readUInt32BE(off);
    const type = buf.subarray(off + 4, off + 8).toString('ascii');
    const data = buf.subarray(off + 8, off + 8 + len);
    off += 12 + len;
    if (type === 'IHDR') {
      width = data.readUInt32BE(0);
      height = data.readUInt32BE(4);
      bitDepth = data[8];
      colorType = data[9];
      assert.equal(bitDepth, 8, `${filePath}: only 8-bit PNG supported`);
    } else if (type === 'IDAT') {
      idat.push(data);
    } else if (type === 'IEND') {
      break;
    }
  }
  const channels = colorType === 0 ? 1 : colorType === 2 ? 3 : colorType === 4 ? 2 : colorType === 6 ? 4 : 0;
  assert.ok(channels > 0, `unsupported PNG colorType=${colorType}`);
  const raw = zlib.inflateSync(Buffer.concat(idat));
  const stride = width * channels;
  const img = new Uint8Array(width * height * channels);
  const paeth = (a, b, c) => {
    const p = a + b - c;
    const pa = Math.abs(p - a), pb = Math.abs(p - b), pc = Math.abs(p - c);
    return (pa <= pb && pa <= pc) ? a : (pb <= pc ? b : c);
  };
  let pos = 0;
  for (let y = 0; y < height; y++) {
    const filter = raw[pos++];
    const rowOff = y * stride;
    for (let x = 0; x < stride; x++) {
      const val = raw[pos++];
      const a = x >= channels ? img[rowOff + x - channels] : 0;
      const b = y > 0 ? img[rowOff - stride + x] : 0;
      const c = (y > 0 && x >= channels) ? img[rowOff - stride + x - channels] : 0;
      let out = val;
      if (filter === 1) out = (val + a) & 255;
      else if (filter === 2) out = (val + b) & 255;
      else if (filter === 3) out = (val + ((a + b) >> 1)) & 255;
      else if (filter === 4) out = (val + paeth(a, b, c)) & 255;
      img[rowOff + x] = out;
    }
  }
  const luma = new Uint8Array(width * height);
  if (channels === 1 || channels === 2) {
    for (let i = 0; i < luma.length; i++) luma[i] = img[i * channels];
  } else {
    for (let i = 0, j = 0; i < luma.length; i++, j += channels) {
      luma[i] = Math.round(0.299 * img[j] + 0.587 * img[j + 1] + 0.114 * img[j + 2]);
    }
  }
  return { width, height, y: luma };
}

function loadManifest(name) {
  return JSON.parse(fs.readFileSync(path.join(FIXTURES, name), 'utf8')).fixtures;
}

const compareArgIdx = process.argv.indexOf('--compare');
const comparePath = compareArgIdx >= 0 ? process.argv[compareArgIdx + 1] : null;
const clearMap = {};

const allEntries = [
  ...loadManifest('manifest.json'),
  ...loadManifest('memo_manifest.json'),
  ...loadManifest('extras_manifest.json'),
];
assert.equal(allEntries.length, 19, 'expected 19 synthetic fixtures');

for (const item of allEntries) {
  const exp = JSON.parse(fs.readFileSync(path.join(FIXTURES, item.expected), 'utf8'));
  const frame = decodePngLuma(path.join(FIXTURES, item.image));
  const qr = exp.qr_corners.map(([x, y]) => ({ x, y }));
  const t0 = performance.now();
  const res = reader.readSheet(exp.kind, frame, qr, spec, {
    dayCount: exp.day_count,
    pupilCount: exp.pupil_count,
    pageNumber: exp.page || 1,
    extractCrops: true,
  });
  const ms = performance.now() - t0;

  if (exp.expected_error) {
    assert.equal(res.ok, false, `${item.name}: expected error ${exp.expected_error}`);
    assert.equal(res.error, exp.expected_error, `${item.name}: wrong error`);
    console.log(`ok ${item.name} -> error=${res.error} (${ms.toFixed(1)} ms)`);
    continue;
  }

  assert.equal(res.ok, true, `${item.name}: unexpected error ${res.error}`);
  const page = res.page;
  if (typeof exp.exceeds_doubt_cutoff === 'boolean') {
    assert.equal(page.exceedsDoubtCutoff, exp.exceeds_doubt_cutoff, `${item.name}: exceedsDoubtCutoff`);
  }
  if (exp.taken) {
    for (const [k, v] of Object.entries(exp.taken)) {
      assert.equal(page.takenProposed[Number(k)], v, `${item.name}: taken[${k}]`);
    }
  }
  if (exp.handwriting_keys) {
    assert.deepEqual(
      Object.keys(page.handwritingCrops).sort(),
      exp.handwriting_keys.slice().sort(),
      `${item.name}: handwriting_keys`
    );
  }
  for (const ea of exp.answers || []) {
    const keyMatch = (a) => (ea.field !== undefined ? a.row === ea.row && a.field === ea.field : a.row === ea.row && a.day === ea.day);
    const actual = page.answers.find(keyMatch);
    assert.ok(actual, `${item.name}: missing answer ${JSON.stringify(ea)}`);
    assert.equal(actual.status, ea.status, `${item.name}: status mismatch at ${JSON.stringify(ea)} (got ${actual.status}/${actual.doubtReason}/${actual.proposedValue})`);
    assert.equal(actual.doubtReason, ea.doubt_reason, `${item.name}: reason mismatch at ${JSON.stringify(ea)}`);
    assert.equal(actual.proposedValue, ea.proposed_value, `${item.name}: value mismatch at ${JSON.stringify(ea)}`);
    if (exp.kind === 'attendance' && actual.status === 'clear' && actual.proposedValue !== null) {
      clearMap[`${item.name}:${actual.row}:${actual.day}`] = actual.proposedValue;
    }
  }
  console.log(`ok ${item.name} (${page.answers.length} answers, ${Object.keys(page.handwritingCrops).length} hw crops, ${ms.toFixed(1)} ms)`);
}

// Model lifecycle checks: rescanMerge, canSend, disposeReading, PileQueue, SteadinessTracker.
{
  const settled = { id: '0:0:attendance:s0', row: 0, day: 0, status: 'clear', proposedValue: 'absent', settledValue: 'absent', confirmed: true, doubtReason: null, circleCrops: [], rowContextCrop: null };
  const unread = { id: '1:0:attendance:s0', row: 1, day: 0, status: 'unread', proposedValue: null, settledValue: null, confirmed: false, doubtReason: 'unread', circleCrops: [], rowContextCrop: null };
  const existing = { sheetId: 'sh1', number: 1, kind: 'attendance', layout: 1, totalPages: 1, pages: { 1: { pageNumber: 1, answers: [settled, unread], takenProposed: { 0: false }, handwritingCrops: {}, doubtfulRatio: 0.5, exceedsDoubtCutoff: true } }, createdAtMs: 0 };
  assert.equal(reader.canSend(existing, { 0: true }), false, 'unread blocks send');
  const incoming = { pageNumber: 1, answers: [{ ...settled, proposedValue: 'present', settledValue: 'present' }, { ...unread, status: 'clear', proposedValue: 'late', settledValue: 'late', confirmed: true, doubtReason: null }], takenProposed: { 0: true }, handwritingCrops: {} };
  reader.rescanMerge(existing, incoming);
  assert.equal(existing.pages[1].answers[0].settledValue, 'absent', 'rescan preserves settled answer');
  assert.equal(existing.pages[1].answers[1].settledValue, 'late', 'rescan fills unread row');
  assert.equal(reader.canSend(existing, { 0: false }), false, 'unconfirmed taken blocks send');
  assert.equal(reader.canSend(existing, { 0: true }), true, 'all settled + taken allows send');
  const crop = { width: 2, height: 2, pixels: new Uint8Array([10, 20, 30, 40]) };
  existing.pages[1].answers[0].circleCrops = [crop];
  reader.disposeReading(existing);
  assert.equal(crop.pixels, null, 'dispose clears pixel buffer ref');

  const q = new reader.PileQueue();
  q.addOrUpdate({ sheet: { id: 'a' }, entry: null, reading: { pages: {} }, pendingCount: 0, handwritingCount: 0, state: 'ready' });
  q.addOrUpdate({ sheet: { id: 'b' }, entry: null, reading: { pages: {} }, pendingCount: 1, handwritingCount: 0, state: 'needsConfirm' });
  q.markFailed('a');
  assert.equal(q.nextUnconfirmed()?.sheet.id, 'b', 'failed item skipped in nextUnconfirmed');
  q.markSaved('b');
  assert.equal(q.find('b').reading, null, 'saved item clears reading');
  q.clear();
  assert.equal(q.items.length, 0);

  const st = new reader.SteadinessTracker();
  const c1 = [{ x: 10, y: 10 }, { x: 100, y: 10 }, { x: 100, y: 150 }, { x: 10, y: 150 }];
  assert.equal(st.isSteady(c1, 50), false);
  assert.equal(st.isSteady(c1.map((p) => ({ x: p.x + 2, y: p.y })), 50), true);
  assert.equal(st.isSteady(c1, 450), true, 'slow device accepts single sharp frame');
  assert.equal(reader.isSupportedImageFile({ type: 'application/pdf', name: 'x.pdf' }), false);
  assert.equal(reader.isSupportedImageFile({ type: 'image/jpeg', name: 'x.jpg' }), true);
  assert.equal(reader.readSheet('attendance', { width: 10, height: 10, y: new Uint8Array(100) }, [], { version: 2 }).error, 'unsupported_layout');
}

// Privacy static scan: none of our reading scripts may touch persistent storage or data/blob URLs.
const forbidden = /\b(localStorage|sessionStorage|indexedDB|caches\.open|caches\.match|toDataURL|createObjectURL|sendBeacon)\b/;
for (const file of ['static/js/sheet-reader.js', 'static/js/sheet-review.js', 'static/js/sheet-entry.js', 'static/js/scan.js']) {
  const full = path.join(ROOT, file);
  if (!fs.existsSync(full)) continue;
  const src = fs.readFileSync(full, 'utf8');
  const m = forbidden.exec(src);
  assert.equal(m, null, `${file}: forbidden API ${m?.[0]}`);
}

if (comparePath) {
  const other = JSON.parse(fs.readFileSync(comparePath, 'utf8'));
  const keys = Array.from(new Set([...Object.keys(clearMap), ...Object.keys(other)])).sort();
  const same = keys.filter((k) => clearMap[k] === other[k]).length;
  const pct = keys.length ? (same * 100) / keys.length : 0;
  console.log(`SC-007 web vs iOS agreement: ${same}/${keys.length} (${pct.toFixed(2)}%, target >= 99.5%)`);
  assert.ok(pct >= 99.5, `SC-007 agreement ${pct.toFixed(2)}% below 99.5%`);
}

console.log('ALL 19 FIXTURES + MODEL + PRIVACY CHECKS PASSED');
