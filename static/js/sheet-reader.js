// Client-side OMR engine & in-memory models for feature 063 (matches 060 omr-algorithm.md and layout_v1.json).
// Runs strictly in tab memory: zero uploads, zero persistent storage, zero third-party CV dependencies.
(function (root) {
  'use strict';

  const SUPPORTED_MAX_LAYOUT = 1;
  const MAX_IMAGE_DIM = 2400;
  const ALLOWED_IMAGE_TYPES = new Set(['image/jpeg', 'image/png', 'image/webp']);
  const ALLOWED_IMAGE_EXT = /\.(jpe?g|png|webp)$/i;
  const MEMO_VALUE_MAP = {
    owed_all: 'all', owed_half: 'half',
    new_mastered: 'mastered', new_memorized: 'memorized', new_revision: 'revision',
    review_mastered: 'mastered', review_memorized: 'memorized', review_revision: 'revision',
    next_5: '5', next_10: '10', next_20: '20',
    unit_surah: 'surah', unit_verses: 'verses', unit_page: 'page',
    unit_eighth: 'eighth', unit_quarter: 'quarter', unit_half: 'half', unit_hizb: 'hizb',
  };

  function dist(a, b) {
    return Math.hypot(a.x - b.x, a.y - b.y);
  }

  class SteadinessTracker {
    constructor() { this.previous = null; }
    isSteady(corners640, frameDurationMs) {
      if (frameDurationMs > 400) {
        this.previous = corners640;
        return true;
      }
      const prev = this.previous;
      this.previous = corners640;
      if (!prev || prev.length !== 4 || !corners640 || corners640.length !== 4) return false;
      let maxDelta = 0;
      for (let i = 0; i < 4; i++) {
        const d = dist(corners640[i], prev[i]);
        if (d > maxDelta) maxDelta = d;
      }
      return maxDelta < 4.0;
    }
    reset() { this.previous = null; }
  }

  function disposeCrop(crop) {
    if (crop && crop.pixels && crop.pixels.fill) crop.pixels.fill(0);
    if (crop) crop.pixels = null;
  }

  function disposeReading(reading) {
    if (!reading || !reading.pages) return;
    for (const p of Object.values(reading.pages)) {
      if (!p) continue;
      for (const a of p.answers || []) {
        if (a.circleCrops) {
          for (const c of a.circleCrops) disposeCrop(c);
          a.circleCrops = [];
        }
        disposeCrop(a.rowContextCrop);
        a.rowContextCrop = null;
      }
      if (p.handwritingCrops) {
        for (const c of Object.values(p.handwritingCrops)) disposeCrop(c);
        p.handwritingCrops = {};
      }
    }
    reading.pages = {};
  }

  function rescanMerge(existing, incoming) {
    if (!existing) return incoming;
    const prevPage = existing.pages && existing.pages[incoming.pageNumber];
    if (!prevPage) {
      existing.pages[incoming.pageNumber] = incoming;
      return existing;
    }
    const byId = new Map(incoming.answers.map((a) => [a.id, a]));
    const mergedAnswers = prevPage.answers.map((oldA) => {
      if (oldA.status !== 'unread' || oldA.confirmed) return oldA;
      const nextA = byId.get(oldA.id);
      if (!nextA) return oldA;
      disposeCrop(oldA.rowContextCrop);
      for (const c of oldA.circleCrops || []) disposeCrop(c);
      return nextA;
    });
    const unresolved = mergedAnswers.filter((a) => !a.confirmed).length;
    const total = mergedAnswers.length;
    const taken = { ...(prevPage.takenProposed || {}) };
    for (const [k, v] of Object.entries(incoming.takenProposed || {})) {
      if (!taken[k]) taken[k] = v;
    }
    const hw = { ...(incoming.handwritingCrops || {}), ...(prevPage.handwritingCrops || {}) };
    existing.pages[incoming.pageNumber] = {
      pageNumber: incoming.pageNumber,
      answers: mergedAnswers,
      takenProposed: taken,
      handwritingCrops: hw,
      doubtfulRatio: total === 0 ? 0 : unresolved / total,
      exceedsDoubtCutoff: unresolved * 4 > total,
    };
    return existing;
  }

  function canSend(reading, takenConfirmed, activeKeys) {
    if (!reading || !reading.pages) return false;
    const pages = Object.values(reading.pages);
    if (!pages.length) return false;
    const filter = activeKeys ? new Set(activeKeys) : null;
    for (const p of pages) {
      for (const a of p.answers) {
        if (filter && !filter.has(a.id)) continue;
        if (!a.confirmed || a.settledValue === null || a.settledValue === undefined) return false;
      }
    }
    if (reading.kind === 'attendance' && takenConfirmed) {
      for (const ok of Object.values(takenConfirmed)) {
        if (!ok) return false;
      }
    }
    return true;
  }

  class PileQueue {
    constructor() { this.items = []; }
    readableItems() { return this.items.filter((i) => i.reading !== null && i.state !== 'saved'); }
    queueDisplayItems() { return this.items.filter((i) => i.reading !== null || i.state === 'saved'); }
    find(sheetId) { return this.items.find((i) => i.sheet.id === sheetId) || null; }
    stateFor(pendingCount, handwritingCount) {
      if (handwritingCount > 0) return 'needsTyping';
      if (pendingCount > 0) return 'needsConfirm';
      return 'ready';
    }
    addOrUpdate(entry) {
      const idx = this.items.findIndex((i) => i.sheet.id === entry.sheet.id);
      if (idx >= 0) {
        const old = this.items[idx].reading;
        if (old && old !== entry.reading) disposeReading(old);
        this.items[idx] = entry;
      } else {
        this.items.push(entry);
      }
    }
    updateReading(sheetId, reading, pendingCount, handwritingCount) {
      const item = this.find(sheetId);
      if (!item) return;
      if (item.reading && item.reading !== reading) disposeReading(item.reading);
      item.reading = reading;
      item.pendingCount = pendingCount;
      item.handwritingCount = handwritingCount;
      item.state = this.stateFor(pendingCount, handwritingCount);
    }
    remove(sheetId) {
      const idx = this.items.findIndex((i) => i.sheet.id === sheetId);
      if (idx >= 0) {
        disposeReading(this.items[idx].reading);
        this.items.splice(idx, 1);
      }
    }
    markSaved(sheetId) {
      const item = this.find(sheetId);
      if (!item) return;
      item.state = 'saved';
      disposeReading(item.reading);
      item.reading = null;
    }
    markFailed(sheetId) {
      const item = this.find(sheetId);
      if (item) item.state = 'failed';
    }
    nextUnconfirmed(afterSheetId) {
      const candidates = this.readableItems();
      if (!candidates.length) return null;
      if (!afterSheetId) return candidates.find((i) => i.state !== 'failed') || candidates[0];
      const idx = this.items.findIndex((i) => i.sheet.id === afterSheetId);
      const rotated = idx >= 0
        ? this.items.slice(idx + 1).concat(this.items.slice(0, idx)).filter((i) => i.sheet.id !== afterSheetId && i.reading !== null && i.state !== 'saved')
        : candidates.filter((i) => i.sheet.id !== afterSheetId);
      return rotated.find((i) => i.state !== 'failed') || rotated[0] || null;
    }
    clear() {
      for (const item of this.items) disposeReading(item.reading);
      this.items = [];
    }
  }

  function rgbaToLuma(rgba, width, height) {
    const out = new Uint8Array(width * height);
    for (let i = 0, j = 0; i < out.length; i++, j += 4) {
      out[i] = Math.round(0.299 * rgba[j] + 0.587 * rgba[j + 1] + 0.114 * rgba[j + 2]);
    }
    return out;
  }

  function centralMeanBrightness(frame) {
    const x0 = Math.floor(frame.width * 0.2);
    const x1 = Math.floor(frame.width * 0.8);
    const y0 = Math.floor(frame.height * 0.2);
    const y1 = Math.floor(frame.height * 0.8);
    let sum = 0;
    let count = 0;
    const { y: data, width } = frame;
    for (let y = y0; y < y1; y++) {
      const row = y * width;
      for (let x = x0; x < x1; x++) {
        sum += data[row + x];
        count++;
      }
    }
    return count === 0 ? 0 : sum / count;
  }

  function centralLaplacianVariance(frame) {
    const x0 = Math.floor(frame.width * 0.2);
    const y0 = Math.floor(frame.height * 0.2);
    const cw = Math.max(3, Math.floor(frame.width * 0.6));
    const ch = Math.max(3, Math.floor(frame.height * 0.6));
    const s = 320 / Math.max(cw, ch);
    const sw = Math.max(3, Math.round(cw * s));
    const sh = Math.max(3, Math.round(ch * s));
    const buf = new Float64Array(sw * sh);
    const { y: data, width, height } = frame;
    for (let y = 0; y < sh; y++) {
      const sy = Math.min(height - 1, y0 + Math.floor(y / s));
      const sRow = sy * width;
      for (let x = 0; x < sw; x++) {
        const sx = Math.min(width - 1, x0 + Math.floor(x / s));
        buf[y * sw + x] = data[sRow + sx];
      }
    }
    let sum = 0;
    let sumSq = 0;
    let n = 0;
    for (let y = 1; y < sh - 1; y++) {
      for (let x = 1; x < sw - 1; x++) {
        const idx = y * sw + x;
        const lap = buf[idx - sw] + buf[idx + sw] + buf[idx - 1] + buf[idx + 1] - 4 * buf[idx];
        sum += lap;
        sumSq += lap * lap;
        n++;
      }
    }
    if (n === 0) return 0;
    const mean = sum / n;
    return sumSq / n - mean * mean;
  }

  function downsampleBilinear(src, dw, dh) {
    const out = new Int32Array(dw * dh);
    const { width, height, y: data } = src;
    const sxMax = width - 1;
    const syMax = height - 1;
    const xr = width / dw;
    const yr = height / dh;
    for (let y = 0; y < dh; y++) {
      const sy = Math.max(0, Math.min(syMax, (y + 0.5) * yr - 0.5));
      const iy = Math.floor(sy);
      const iy1 = Math.min(height - 1, iy + 1);
      const fy = sy - iy;
      const r0 = iy * width;
      const r1 = iy1 * width;
      for (let x = 0; x < dw; x++) {
        const sx = Math.max(0, Math.min(sxMax, (x + 0.5) * xr - 0.5));
        const ix = Math.floor(sx);
        const ix1 = Math.min(width - 1, ix + 1);
        const fx = sx - ix;
        const p00 = data[r0 + ix];
        const p10 = data[r0 + ix1];
        const p01 = data[r1 + ix];
        const p11 = data[r1 + ix1];
        out[y * dw + x] = Math.round((p00 * (1 - fx) + p10 * fx) * (1 - fy) + (p01 * (1 - fx) + p11 * fx) * fy);
      }
    }
    return out;
  }

  function adaptiveThreshold(gray, w, h) {
    const stride = w + 1;
    const integral = new Int32Array(stride * (h + 1));
    for (let y = 0; y < h; y++) {
      let rowSum = 0;
      const gRow = y * w;
      const iPrev = y * stride;
      const iCur = (y + 1) * stride;
      for (let x = 0; x < w; x++) {
        rowSum += gray[gRow + x];
        integral[iCur + x + 1] = integral[iPrev + x + 1] + rowSum;
      }
    }
    const win = Math.max(15, (w >> 4) | 1);
    const half = win >> 1;
    const black = new Uint8Array(w * h);
    for (let y = 0; y < h; y++) {
      const y0 = Math.max(0, y - half);
      const y1 = Math.min(h - 1, y + half);
      const r0 = y0 * stride;
      const r1 = (y1 + 1) * stride;
      const gRow = y * w;
      for (let x = 0; x < w; x++) {
        const x0 = Math.max(0, x - half);
        const x1 = Math.min(w - 1, x + half);
        const area = (x1 - x0 + 1) * (y1 - y0 + 1);
        const sum = integral[r1 + x1 + 1] - integral[r0 + x1 + 1] - integral[r1 + x0] + integral[r0 + x0];
        if (gray[gRow + x] * area * 100 < sum * 85) black[gRow + x] = 1;
      }
    }
    return black;
  }

  function findSquareBlobs(black, w, h) {
    const nPx = w * h;
    const visited = new Uint8Array(nPx);
    const stack = [];
    const blobs = [];
    for (let i = 0; i < nPx; i++) {
      if (!black[i] || visited[i]) continue;
      stack.push(i);
      visited[i] = 1;
      let area = 0;
      let sumX = 0;
      let sumY = 0;
      let minX = w, maxX = 0, minY = h, maxY = 0;
      while (stack.length) {
        const idx = stack.pop();
        const x = idx % w;
        const y = (idx - x) / w;
        area++;
        sumX += x;
        sumY += y;
        if (x < minX) minX = x;
        if (x > maxX) maxX = x;
        if (y < minY) minY = y;
        if (y > maxY) maxY = y;
        if (x > 0 && black[idx - 1] && !visited[idx - 1]) { visited[idx - 1] = 1; stack.push(idx - 1); }
        if (x + 1 < w && black[idx + 1] && !visited[idx + 1]) { visited[idx + 1] = 1; stack.push(idx + 1); }
        if (y > 0 && black[idx - w] && !visited[idx - w]) { visited[idx - w] = 1; stack.push(idx - w); }
        if (y + 1 < h && black[idx + w] && !visited[idx + w]) { visited[idx + w] = 1; stack.push(idx + w); }
      }
      if (area < 15 || area > 4000) continue;
      const bw = maxX - minX + 1;
      const bh = maxY - minY + 1;
      const solidity = area / (bw * bh);
      const aspect = bw / bh;
      if (solidity >= 0.65 && aspect >= 0.65 && aspect <= 1.50) {
        blobs.push({ cx: sumX / area, cy: sumY / area, area, minX, maxX, minY, maxY });
      }
    }
    blobs.sort((a, b) => b.area - a.area);
    return blobs.slice(0, 24);
  }

  function isConvex(pts) {
    let sign = 0;
    for (let i = 0; i < 4; i++) {
      const p0 = pts[i], p1 = pts[(i + 1) & 3], p2 = pts[(i + 2) & 3];
      const cross = (p1.x - p0.x) * (p2.y - p1.y) - (p1.y - p0.y) * (p2.x - p1.x);
      if (Math.abs(cross) < 1e-6) return false;
      if (sign === 0) sign = cross;
      else if (sign * cross < 0) return false;
    }
    return true;
  }

  function pointInConvexQuad(px, py, pts) {
    let sign = 0;
    for (let i = 0; i < 4; i++) {
      const p0 = pts[i], p1 = pts[(i + 1) & 3];
      const cross = (p1.x - p0.x) * (py - p0.y) - (p1.y - p0.y) * (px - p0.x);
      if (sign === 0) sign = cross;
      else if (sign * cross < 0) return false;
    }
    return true;
  }

  function polygonArea(pts) {
    let sum = 0;
    for (let i = 0; i < 4; i++) {
      const a = pts[i], b = pts[(i + 1) & 3];
      sum += a.x * b.y - b.x * a.y;
    }
    return Math.abs(sum) * 0.5;
  }

  function findValidQuads(blobs, dw, dh) {
    const n = blobs.length;
    if (n < 4) return [];
    const minArea = 0.08 * dw * dh;
    const minSideReq = 0.15 * Math.min(dw, dh);
    const quads = [];
    for (let a = 0; a < n; a++) {
      for (let b = a + 1; b < n; b++) {
        for (let c = b + 1; c < n; c++) {
          for (let d = c + 1; d < n; d++) {
            const pts = [blobs[a], blobs[b], blobs[c], blobs[d]].map((bl) => ({ x: bl.cx, y: bl.cy }));
            const cx = (pts[0].x + pts[1].x + pts[2].x + pts[3].x) * 0.25;
            const cy = (pts[0].y + pts[1].y + pts[2].y + pts[3].y) * 0.25;
            pts.sort((p, q) => Math.atan2(p.y - cy, p.x - cx) - Math.atan2(q.y - cy, q.x - cx));
            if (!isConvex(pts)) continue;
            const s0 = dist(pts[0], pts[1]);
            const s1 = dist(pts[1], pts[2]);
            const s2 = dist(pts[2], pts[3]);
            const s3 = dist(pts[3], pts[0]);
            if (Math.min(s0, s1, s2, s3) < minSideReq) continue;
            if (Math.max(s0, s2) / Math.min(s0, s2) > 1.45 || Math.max(s1, s3) / Math.min(s1, s3) > 1.45) continue;
            const avgA = (s0 + s2) * 0.5;
            const avgB = (s1 + s3) * 0.5;
            const ratio = Math.max(avgA, avgB) / Math.min(avgA, avgB);
            if (ratio < 1.15 || ratio > 1.75) continue;
            const d1 = dist(pts[0], pts[2]);
            const d2 = dist(pts[1], pts[3]);
            if (Math.max(d1, d2) / Math.min(d1, d2) > 1.40) continue;
            const area = polygonArea(pts);
            if (area >= minArea) quads.push({ corners: pts, area, cx, cy });
          }
        }
      }
    }
    quads.sort((p, q) => q.area - p.area);
    return quads;
  }

  function hasTwoDisjointQuads(quads) {
    for (let i = 0; i < quads.length; i++) {
      const a = quads[i].corners;
      const aMinX = Math.min(a[0].x, a[1].x, a[2].x, a[3].x);
      const aMaxX = Math.max(a[0].x, a[1].x, a[2].x, a[3].x);
      const aMinY = Math.min(a[0].y, a[1].y, a[2].y, a[3].y);
      const aMaxY = Math.max(a[0].y, a[1].y, a[2].y, a[3].y);
      for (let j = i + 1; j < quads.length; j++) {
        const b = quads[j].corners;
        const bMinX = Math.min(b[0].x, b[1].x, b[2].x, b[3].x);
        const bMaxX = Math.max(b[0].x, b[1].x, b[2].x, b[3].x);
        const bMinY = Math.min(b[0].y, b[1].y, b[2].y, b[3].y);
        const bMaxY = Math.max(b[0].y, b[1].y, b[2].y, b[3].y);
        if (!(aMinX < bMaxX && aMaxX > bMinX && aMinY < bMaxY && aMaxY > bMinY)) return true;
      }
    }
    return false;
  }

  function orientCorners(corners, qrCenter, qrIsTopLeft) {
    const cx = (corners[0].x + corners[1].x + corners[2].x + corners[3].x) * 0.25;
    const cy = (corners[0].y + corners[1].y + corners[2].y + corners[3].y) * 0.25;
    const cw = corners.slice().sort((p, q) => Math.atan2(p.y - cy, p.x - cx) - Math.atan2(q.y - cy, q.x - cx));
    let nearest = 0;
    let bestD = Infinity;
    for (let i = 0; i < 4; i++) {
      const d = dist(cw[i], qrCenter);
      if (d < bestD) { bestD = d; nearest = i; }
    }
    const shift = qrIsTopLeft ? nearest : (nearest + 3) % 4;
    return [0, 1, 2, 3].map((i) => cw[(shift + i) % 4]);
  }

  function solveHomography(src, dst) {
    const a = Array.from({ length: 8 }, () => new Float64Array(9));
    for (let i = 0; i < 4; i++) {
      const sx = src[i].x, sy = src[i].y, dx = dst[i].x, dy = dst[i].y;
      a[2 * i].set([sx, sy, 1, 0, 0, 0, -dx * sx, -dx * sy, dx]);
      a[2 * i + 1].set([0, 0, 0, sx, sy, 1, -dy * sx, -dy * sy, dy]);
    }
    for (let col = 0; col < 8; col++) {
      let pivot = col;
      for (let r = col + 1; r < 8; r++) {
        if (Math.abs(a[r][col]) > Math.abs(a[pivot][col])) pivot = r;
      }
      if (Math.abs(a[pivot][col]) < 1e-12) return null;
      if (pivot !== col) { const tmp = a[col]; a[col] = a[pivot]; a[pivot] = tmp; }
      const div = a[col][col];
      for (let j = col; j <= 8; j++) a[col][j] /= div;
      for (let r = 0; r < 8; r++) {
        if (r === col) continue;
        const f = a[r][col];
        for (let j = col; j <= 8; j++) a[r][j] -= f * a[col][j];
      }
    }
    return [a[0][8], a[1][8], a[2][8], a[3][8], a[4][8], a[5][8], a[6][8], a[7][8], 1];
  }

  function warpBilinear(src, cw, ch, hInv) {
    const out = new Uint8Array(cw * ch);
    out.fill(242);
    const { width: w, height: h, y: data } = src;
    const h0 = hInv[0], h1 = hInv[1], h2 = hInv[2], h3 = hInv[3], h4 = hInv[4], h5 = hInv[5], h6 = hInv[6], h7 = hInv[7], h8 = hInv[8];
    for (let y = 0; y < ch; y++) {
      const rowOff = y * cw;
      for (let x = 0; x < cw; x++) {
        const denom = h6 * x + h7 * y + h8;
        const sx = (h0 * x + h1 * y + h2) / denom;
        const sy = (h3 * x + h4 * y + h5) / denom;
        if (sx >= 0 && sx < w - 1 && sy >= 0 && sy < h - 1) {
          const ix = Math.floor(sx), iy = Math.floor(sy);
          const fx = sx - ix, fy = sy - iy;
          const r0 = iy * w + ix, r1 = r0 + w;
          const v = (data[r0] * (1 - fx) + data[r0 + 1] * fx) * (1 - fy) + (data[r1] * (1 - fx) + data[r1 + 1] * fx) * fy;
          out[rowOff + x] = Math.max(0, Math.min(255, Math.round(v)));
        }
      }
    }
    return out;
  }

  function localBackground(img, cw, ch, cx, cy, r) {
    const rMin = 1.25 * r;
    const rMax = 1.60 * r;
    const x0 = Math.max(0, Math.floor(cx - rMax));
    const x1 = Math.min(cw - 1, Math.ceil(cx + rMax));
    const y0 = Math.max(0, Math.floor(cy - rMax));
    const y1 = Math.min(ch - 1, Math.ceil(cy + rMax));
    const hist = new Int32Array(256);
    let count = 0;
    for (let y = y0; y <= y1; y++) {
      const dy = y - cy;
      const rowOff = y * cw;
      for (let x = x0; x <= x1; x++) {
        const d = Math.hypot(x - cx, dy);
        if (d >= rMin && d <= rMax) {
          hist[img[rowOff + x]]++;
          count++;
        }
      }
    }
    if (count === 0) return 242;
    const target = Math.floor((count * 8) / 10);
    let acc = 0;
    for (let v = 0; v < 256; v++) {
      acc += hist[v];
      if (acc >= target) return v;
    }
    return 242;
  }

  function classifyCircle(img, cw, ch, cx, cy, r) {
    const bg = localBackground(img, cw, ch, cx, cy, r);
    const thresh = bg - Math.max(28, 0.18 * bg);
    const rIn = 0.72 * r;
    const x0 = Math.max(0, Math.floor(cx - rIn));
    const x1 = Math.min(cw - 1, Math.ceil(cx + rIn));
    const y0 = Math.max(0, Math.floor(cy - rIn));
    const y1 = Math.min(ch - 1, Math.ceil(cy + rIn));
    let dark = 0, total = 0;
    for (let y = y0; y <= y1; y++) {
      const dy = y - cy;
      const rowOff = y * cw;
      for (let x = x0; x <= x1; x++) {
        if (Math.hypot(x - cx, dy) <= rIn) {
          if (img[rowOff + x] < thresh) dark++;
          total++;
        }
      }
    }
    if (total === 0) return 'empty';
    const fill = dark / total;
    if (fill < 0.06) return 'empty';
    if (fill >= 0.18) return 'marked';
    return 'faint';
  }

  function isUnderlined(img, cw, ch, cx, cy, r, rowBottom) {
    const bg = localBackground(img, cw, ch, cx, cy, r);
    const thresh = bg - Math.max(28, 0.18 * bg);
    const y0 = Math.max(0, Math.round(cy + 1.05 * r));
    const y1 = Math.min(ch - 1, Math.min(Math.round(cy + 1.55 * r), Math.floor(rowBottom - 2)));
    const x0 = Math.max(0, Math.round(cx - 0.80 * r));
    const x1 = Math.min(cw - 1, Math.round(cx + 0.80 * r));
    if (y1 < y0 || x1 < x0) return false;
    let bestRun = 0, run = 0;
    for (let x = x0; x <= x1; x++) {
      let hasDark = false;
      for (let y = y0; y <= y1; y++) {
        if (img[y * cw + x] < thresh) { hasDark = true; break; }
      }
      if (hasDark) {
        run++;
        if (run > bestRun) bestRun = run;
      } else {
        run = 0;
      }
    }
    return bestRun >= 0.65 * (2 * r);
  }

  function extractCrop(img, cw, ch, cx, cy, w, h) {
    const out = new Uint8Array(w * h);
    out.fill(242);
    const ox = Math.round(cx - w / 2);
    const oy = Math.round(cy - h / 2);
    for (let y = 0; y < h; y++) {
      const sy = Math.max(0, Math.min(ch - 1, oy + y));
      const sRow = sy * cw;
      const dRow = y * w;
      for (let x = 0; x < w; x++) {
        const sx = Math.max(0, Math.min(cw - 1, ox + x));
        out[dRow + x] = img[sRow + sx];
      }
    }
    return { width: w, height: h, pixels: out };
  }

  function extractRectCrop(img, cw, ch, rect) {
    const x0 = Math.max(0, Math.min(cw - 1, rect.x0));
    const x1 = Math.max(x0 + 1, Math.min(cw, rect.x1));
    const y0 = Math.max(0, Math.min(ch - 1, rect.y0));
    const y1 = Math.max(y0 + 1, Math.min(ch, rect.y1));
    const w = x1 - x0;
    const h = y1 - y0;
    const out = new Uint8Array(w * h);
    for (let y = 0; y < h; y++) {
      const sStart = (y0 + y) * cw + x0;
      out.set(img.subarray(sStart, sStart + w), y * w);
    }
    return { width: w, height: h, pixels: out };
  }

  function hasHandwritingInk(img, cw, ch, rect) {
    const x0 = Math.max(0, Math.min(cw - 1, rect.x0 + 6));
    const x1 = Math.max(x0 + 1, Math.min(cw, rect.x1 - 6));
    const y0 = Math.max(0, Math.min(ch - 1, rect.y0 + 5));
    const y1 = Math.max(y0 + 1, Math.min(ch, rect.y1 - 5));
    let dark = 0, total = 0;
    for (let y = y0; y < y1; y++) {
      const rowOff = y * cw;
      for (let x = x0; x < x1; x++) {
        if (img[rowOff + x] < 165) dark++;
        total++;
      }
    }
    return total > 0 && dark / total >= 0.015;
  }

  function canonicalCorners(sheet, cornerMarks, pxPerMm) {
    const c = cornerMarks.center_from_edge_mm * pxPerMm;
    const w = sheet.canonical_width_px;
    const h = sheet.canonical_height_px;
    return [{ x: c, y: c }, { x: w - c, y: c }, { x: w - c, y: h - c }, { x: c, y: h - c }];
  }

  function prepareWarp(frame, qrCorners, spec, sheet) {
    if (centralMeanBrightness(frame) < 55.0) return { ok: false, error: 'too_dark' };
    if (centralLaplacianVariance(frame) < 80.0) return { ok: false, error: 'blurry' };
    const scale = 640 / Math.max(frame.width, frame.height);
    const dw = Math.max(1, Math.round(frame.width * scale));
    const dh = Math.max(1, Math.round(frame.height * scale));
    const small = downsampleBilinear(frame, dw, dh);
    const binary = adaptiveThreshold(small, dw, dh);

    const pts = qrCorners && qrCorners.length ? qrCorners : [{ x: 0, y: 0 }];
    let qrCx = 0, qrCy = 0, qMinX = Infinity, qMaxX = -Infinity, qMinY = Infinity, qMaxY = -Infinity;
    for (const p of pts) {
      qrCx += p.x; qrCy += p.y;
      if (p.x < qMinX) qMinX = p.x;
      if (p.x > qMaxX) qMaxX = p.x;
      if (p.y < qMinY) qMinY = p.y;
      if (p.y > qMaxY) qMaxY = p.y;
    }
    qrCx /= pts.length; qrCy /= pts.length;
    const sMinX = qMinX * scale - 6, sMaxX = qMaxX * scale + 6;
    const sMinY = qMinY * scale - 6, sMaxY = qMaxY * scale + 6;

    const filtered = findSquareBlobs(binary, dw, dh).filter(
      (b) => !(b.cx >= sMinX && b.cx <= sMaxX && b.cy >= sMinY && b.cy <= sMaxY)
    );
    const quads = findValidQuads(filtered, dw, dh);
    if (!quads.length) return { ok: false, error: 'missing_corners' };
    if (hasTwoDisjointQuads(quads)) return { ok: false, error: 'two_sheets' };

    const qCxS = qrCx * scale, qCyS = qrCy * scale;
    const best = quads.find((q) => pointInConvexQuad(qCxS, qCyS, q.corners)) || quads[0];
    const fullCorners = best.corners.map((p) => ({ x: p.x / scale, y: p.y / scale }));
    const ordered = orientCorners(fullCorners, { x: qrCx, y: qrCy }, spec.qr_corner_rtl === 'top_left');
    const dst = canonicalCorners(sheet, spec.corner_marks, spec.canonical_px_per_mm);
    const hInv = solveHomography(dst, ordered);
    if (!hInv) return { ok: false, error: 'missing_corners' };
    return {
      ok: true,
      warped: warpBilinear(frame, sheet.canonical_width_px, sheet.canonical_height_px, hInv),
      corners640: best.corners,
      cornersNormalized: ordered.map((p) => ({ x: p.x / frame.width, y: p.y / frame.height })),
    };
  }

  function attCenter(t, pxPerMm, day, sub, row, dayCount) {
    const dayW = t.day_area_width_mm / dayCount;
    const subW = dayW / 3;
    return {
      x: (t.day_area_right_mm - day * dayW - (sub + 0.5) * subW) * pxPerMm,
      y: (t.top_mm + t.header_height_mm + (row + 0.5) * t.row_height_mm) * pxPerMm,
    };
  }

  function isRowFolded(img, cw, ch, t, pxPerMm, row, dayCount, r, rowTop, rowH) {
    const bottomY = Math.min(ch - 1, Math.round(rowTop + rowH));
    const xStart = Math.max(0, Math.min(cw - 1, Math.round(t.left_mm * pxPerMm + 4)));
    const xEnd = Math.max(0, Math.min(cw - 1, Math.round(t.day_area_right_mm * pxPerMm - 4)));
    let darkBorder = 0, totalBorder = 0;
    for (let x = xStart; x < xEnd; x += 4) {
      let localMin = 255;
      for (let dy = -2; dy <= 2; dy++) {
        const py = Math.max(0, Math.min(ch - 1, bottomY + dy));
        const v = img[py * cw + x];
        if (v < localMin) localMin = v;
      }
      if (localMin < 180) darkBorder++;
      totalBorder++;
    }
    if (totalBorder > 0 && darkBorder / totalBorder < 0.50) return true;
    let ringDark = 0, ringTotal = 0;
    for (let d = 0; d < dayCount; d++) {
      const pt = attCenter(t, pxPerMm, d, 0, row, dayCount);
      for (let k = 0; k < 12; k++) {
        const ang = (k * 2 * Math.PI) / 12;
        const rx = Math.max(1, Math.min(cw - 2, Math.round(pt.x + r * Math.cos(ang))));
        const ry = Math.max(1, Math.min(ch - 2, Math.round(pt.y + r * Math.sin(ang))));
        let minV = 255;
        for (let oy = -1; oy <= 1; oy++) {
          for (let ox = -1; ox <= 1; ox++) {
            const v = img[(ry + oy) * cw + (rx + ox)];
            if (v < minV) minV = v;
          }
        }
        if (minV < 180) ringDark++;
        ringTotal++;
      }
    }
    return ringTotal > 0 && ringDark / ringTotal < 0.35;
  }

  function readAttendance(frame, qrCorners, spec, opts) {
    const sheet = spec.sheets.attendance;
    const t = sheet.table;
    const px = spec.canonical_px_per_mm;
    const dayCount = opts.dayCount;
    const pupilCount = opts.pupilCount;
    const pageNumber = opts.pageNumber || 1;
    const printedStudents = opts.printedStudents || [];
    const sessionIds = opts.sessionIds || [];
    const extractCrops = opts.extractCrops !== false;

    const prep = prepareWarp(frame, qrCorners, spec, sheet);
    if (!prep.ok) return prep;
    const { warped } = prep;
    const cw = sheet.canonical_width_px;
    const ch = sheet.canonical_height_px;
    const r = (t.circle_diameter_mm / 2) * px;
    const rowH = t.row_height_mm * px;
    const subNames = t.subcolumns_rtl;
    const pageOffset = (pageNumber - 1) * t.rows_per_page;
    const answers = [];
    let unresolved = 0;

    for (let row = 0; row < pupilCount; row++) {
      const rowTop = (t.top_mm + t.header_height_mm + row * t.row_height_mm) * px;
      const folded = isRowFolded(warped, cw, ch, t, px, row, dayCount, r, rowTop, rowH);
      const studentId = pageOffset + row < printedStudents.length ? printedStudents[pageOffset + row] : null;
      const rowCtx = extractCrops && !folded ? extractRectCrop(warped, cw, ch, {
        x0: Math.round(t.left_mm * px),
        y0: Math.round((t.top_mm + t.header_height_mm + Math.max(0, row - 1) * t.row_height_mm) * px),
        x1: Math.round(t.day_area_right_mm * px),
        y1: Math.round((t.top_mm + t.header_height_mm + Math.min(t.rows_per_page, row + 2) * t.row_height_mm) * px),
      }) : null;

      for (let day = 0; day < dayCount; day++) {
        const field = day < sessionIds.length ? `attendance:${sessionIds[day]}` : `attendance:d${day}`;
        const id = `${row}:${day}:${field}`;
        if (folded) {
          answers.push({
            id, row, day, studentId, field, status: 'unread',
            proposedValue: null, settledValue: null, confirmed: false,
            doubtReason: 'unread', circleCrops: [], rowContextCrop: null,
          });
          unresolved++;
          continue;
        }
        const centers = [0, 1, 2].map((sub) => attCenter(t, px, day, sub, row, dayCount));
        const states = centers.map((c) => classifyCircle(warped, cw, ch, c.x, c.y, r));
        const marked = [];
        const faint = [];
        states.forEach((st, i) => { if (st === 'marked') marked.push(i); else if (st === 'faint') faint.push(i); });

        let status, reason, proposed;
        if (marked.length === 0 && faint.length === 0) {
          status = 'clear'; reason = null; proposed = 'present';
        } else if (marked.length === 1 && faint.length === 0) {
          status = 'clear'; reason = null; proposed = subNames[marked[0]];
        } else if (marked.length >= 2) {
          const underlined = marked.filter((i) => isUnderlined(warped, cw, ch, centers[i].x, centers[i].y, r, rowTop + rowH));
          if (underlined.length === 1) {
            status = 'doubtful'; reason = 'multiple_underlined'; proposed = subNames[underlined[0]];
          } else {
            status = 'doubtful'; reason = 'multiple'; proposed = null;
          }
        } else {
          status = 'doubtful'; reason = 'faint'; proposed = null;
        }
        const isClear = status === 'clear';
        if (!isClear) unresolved++;
        const needsVisual = extractCrops && (!isClear || proposed !== 'present');
        const circleCrops = needsVisual ? centers.map((c) => extractCrop(warped, cw, ch, c.x, c.y, 40, 40)) : [];
        answers.push({
          id, row, day, studentId, field, status,
          proposedValue: proposed,
          settledValue: isClear ? proposed : null,
          confirmed: isClear,
          doubtReason: reason,
          circleCrops,
          rowContextCrop: needsVisual ? rowCtx : null,
        });
      }
    }

    const takenProposed = {};
    const dayW = t.day_area_width_mm / dayCount;
    for (let day = 0; day < dayCount; day++) {
      const cx = (t.day_area_right_mm - (day + 0.5) * dayW) * px;
      const cy = (t.top_mm + t.header_height_mm + (t.rows_per_page + 0.5) * t.row_height_mm) * px;
      takenProposed[day] = classifyCircle(warped, cw, ch, cx, cy, r) === 'marked';
    }
    const total = answers.length;
    return {
      ok: true,
      corners640: prep.corners640,
      cornersNormalized: prep.cornersNormalized,
      page: {
        pageNumber,
        answers,
        takenProposed,
        handwritingCrops: {},
        doubtfulRatio: total === 0 ? 0 : unresolved / total,
        exceedsDoubtCutoff: unresolved * 4 > total,
      },
    };
  }

  function gridColSpanPx(t, colIndex, px) {
    let right = t.right_mm;
    for (let i = 0; i < colIndex; i++) right -= t.columns_rtl[i].width_mm;
    return [(right - t.columns_rtl[colIndex].width_mm) * px, right * px];
  }

  function readGridSheet(frame, qrCorners, spec, kind, opts) {
    const sheet = spec.sheets[kind];
    const t = sheet.table;
    const px = spec.canonical_px_per_mm;
    const pupilCount = kind === 'availability' ? 7 : opts.pupilCount;
    const pageNumber = opts.pageNumber || 1;
    const printedStudents = opts.printedStudents || [];
    const extractCrops = opts.extractCrops !== false;

    const prep = prepareWarp(frame, qrCorners, spec, sheet);
    if (!prep.ok) return prep;
    const { warped } = prep;
    const cw = sheet.canonical_width_px;
    const ch = sheet.canonical_height_px;
    const r = (t.circle_diameter_mm / 2) * px;
    const rowH = t.row_height_mm * px;
    const pageOffset = (pageNumber - 1) * t.rows_per_page;

    const groupOrder = [];
    const groupCols = Object.create(null);
    const handwritingCols = [];
    t.columns_rtl.forEach((col, idx) => {
      if (col.kind === 'circle' && col.group) {
        if (!groupCols[col.group]) { groupOrder.push(col.group); groupCols[col.group] = []; }
        groupCols[col.group].push(idx);
      } else if (col.kind === 'handwriting') {
        handwritingCols.push([idx, col.key]);
      }
    });

    const answers = [];
    const handwritingCrops = {};
    let unresolved = 0;

    for (let row = 0; row < pupilCount; row++) {
      const rowTop = (t.top_mm + t.header_height_mm + row * t.row_height_mm) * px;
      const studentId = pageOffset + row < printedStudents.length ? printedStudents[pageOffset + row] : null;
      const rowCtx = extractCrops ? extractRectCrop(warped, cw, ch, {
        x0: Math.round(t.left_mm * px),
        y0: Math.round((t.top_mm + t.header_height_mm + Math.max(0, row - 1) * t.row_height_mm) * px),
        x1: Math.round(t.right_mm * px),
        y1: Math.round((t.top_mm + t.header_height_mm + Math.min(t.rows_per_page, row + 2) * t.row_height_mm) * px),
      }) : null;

      for (const group of groupOrder) {
        const colIndices = groupCols[group];
        const centers = colIndices.map((idx) => {
          const [l, ri] = gridColSpanPx(t, idx, px);
          return { x: (l + ri) * 0.5, y: rowTop + rowH * 0.5 };
        });
        const states = centers.map((c) => classifyCircle(warped, cw, ch, c.x, c.y, r));
        const marked = [], faint = [];
        states.forEach((st, i) => { if (st === 'marked') marked.push(i); else if (st === 'faint') faint.push(i); });

        let status, reason, proposed;
        if (marked.length === 0 && faint.length === 0) {
          status = 'clear'; reason = null; proposed = '';
        } else if (marked.length === 1 && faint.length === 0) {
          const key = t.columns_rtl[colIndices[marked[0]]].key;
          status = 'clear'; reason = null; proposed = MEMO_VALUE_MAP[key] || '1';
        } else if (marked.length >= 2) {
          const underlined = marked.filter((i) => isUnderlined(warped, cw, ch, centers[i].x, centers[i].y, r, rowTop + rowH));
          if (underlined.length === 1) {
            const key = t.columns_rtl[colIndices[underlined[0]]].key;
            status = 'doubtful'; reason = 'multiple_underlined'; proposed = MEMO_VALUE_MAP[key] || '1';
          } else {
            status = 'doubtful'; reason = 'multiple'; proposed = null;
          }
        } else {
          status = 'doubtful'; reason = 'faint'; proposed = null;
        }
        const isClear = status === 'clear';
        if (!isClear) unresolved++;
        const circleCrops = extractCrops && !isClear ? centers.map((c) => extractCrop(warped, cw, ch, c.x, c.y, 40, 40)) : [];
        answers.push({
          id: `${row}:0:${group}`, row, day: 0, studentId, field: group, status,
          proposedValue: proposed,
          settledValue: isClear ? proposed : null,
          confirmed: isClear,
          doubtReason: reason,
          circleCrops,
          rowContextCrop: isClear ? null : rowCtx,
        });
      }

      if (extractCrops) {
        for (const [colIdx, colKey] of handwritingCols) {
          const [l, ri] = gridColSpanPx(t, colIdx, px);
          const rect = { x0: Math.floor(l), y0: Math.floor(rowTop), x1: Math.floor(ri), y1: Math.floor(rowTop + rowH) };
          if (hasHandwritingInk(warped, cw, ch, rect)) {
            handwritingCrops[`${row}:${colKey}`] = extractRectCrop(warped, cw, ch, rect);
          }
        }
      }
    }

    if (extractCrops && t.bottom_handwriting_box) {
      const b = t.bottom_handwriting_box;
      const rect = {
        x0: Math.floor(b.left_mm * px),
        y0: Math.floor(b.top_mm * px),
        x1: Math.floor((b.left_mm + b.width_mm) * px),
        y1: Math.floor((b.top_mm + b.height_mm) * px),
      };
      if (hasHandwritingInk(warped, cw, ch, rect)) {
        handwritingCrops[`sheet:${b.key}`] = extractRectCrop(warped, cw, ch, rect);
      }
    }

    const total = answers.length;
    return {
      ok: true,
      corners640: prep.corners640,
      cornersNormalized: prep.cornersNormalized,
      page: {
        pageNumber,
        answers,
        takenProposed: {},
        handwritingCrops,
        doubtfulRatio: total === 0 ? 0 : unresolved / total,
        exceedsDoubtCutoff: unresolved * 4 > total,
      },
    };
  }

  function readSheet(kind, frame, qrCorners, spec, opts) {
    if (!spec || spec.version > SUPPORTED_MAX_LAYOUT) return { ok: false, error: 'unsupported_layout' };
    if (kind === 'attendance') return readAttendance(frame, qrCorners, spec, opts);
    if (spec.sheets && spec.sheets[kind]) return readGridSheet(frame, qrCorners, spec, kind, opts);
    return { ok: false, error: 'unsupported_layout' };
  }

  function isSupportedImageFile(file) {
    if (!file) return false;
    if (file.type) return ALLOWED_IMAGE_TYPES.has(file.type.toLowerCase());
    return ALLOWED_IMAGE_EXT.test(file.name || '');
  }

  async function decodeImageFile(file) {
    if (!isSupportedImageFile(file)) return { ok: false, error: 'unsupported_file' };
    let source = null;
    let closeSource = () => {};
    try {
      if (typeof createImageBitmap !== 'function') return { ok: false, error: 'unsupported_file' };
      const bitmap = await createImageBitmap(file, { imageOrientation: 'from-image' });
      source = bitmap;
      closeSource = () => { try { bitmap.close(); } catch (_) {} };
      const sw = source.width || source.naturalWidth;
      const sh = source.height || source.naturalHeight;
      if (!sw || !sh) return { ok: false, error: 'unsupported_file' };
      const scale = Math.min(1, MAX_IMAGE_DIM / Math.max(sw, sh));
      const w = Math.max(1, Math.round(sw * scale));
      const h = Math.max(1, Math.round(sh * scale));
      const canvas = document.createElement('canvas');
      canvas.width = w;
      canvas.height = h;
      const ctx = canvas.getContext('2d', { willReadFrequently: true });
      ctx.drawImage(source, 0, 0, w, h);
      const imageData = ctx.getImageData(0, 0, w, h);
      const luma = rgbaToLuma(imageData.data, w, h);
      canvas.width = 0;
      canvas.height = 0;
      return { ok: true, frame: { width: w, height: h, y: luma }, imageData, width: w, height: h };
    } catch (_) {
      return { ok: false, error: 'unsupported_file' };
    } finally {
      closeSource();
    }
  }

  const api = {
    SUPPORTED_MAX_LAYOUT,
    SteadinessTracker,
    PileQueue,
    readAttendance,
    readGridSheet,
    readSheet,
    rescanMerge,
    canSend,
    disposeReading,
    disposeCrop,
    rgbaToLuma,
    isSupportedImageFile,
    decodeImageFile,
    centralMeanBrightness,
    centralLaplacianVariance,
  };

  if (typeof module !== 'undefined' && module.exports) module.exports = api;
  if (root) root.MBSheetReader = api;
})(typeof window !== 'undefined' ? window : globalThis);
