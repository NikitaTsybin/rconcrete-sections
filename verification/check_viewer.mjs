// Run from the repository root. No npm dependencies or FEM recalculation.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';

const text = path => readFileSync(path, 'utf8').replaceAll('\r\n', '\n');
const html = text('viewer.html');
const marker = 'const groups=';
const start = html.indexOf(marker) + marker.length;
const data = html.slice(start, html.indexOf(';\n', start));
const groups = JSON.parse(data);
const wasm = text('examples/viewer/rcs.wasm.b64');
if (!process.argv.includes('--rebuilt')) {
  const snapshot = text('examples/viewer.html.in')
    .replace('__RCS_WASM__', () => wasm).replace('__CATALOGUE__', () => data);
  assert.ok(html === snapshot, 'Refresh viewer.html after changing HTML or WASM');
  const live = JSON.parse(execFileSync('cargo', [
    'run', '--release', '--quiet', '--no-default-features', '--example', 'viewer', '--', '--live-json',
  ], {maxBuffer: 128 * 1024 * 1024}));
  // SVG coordinates and near-zero moments may round differently across platforms.
  assert.equal(live.length, groups.length);
  for (const [i, {rows, ...meta}] of live.entries()) {
    const {rows: saved, ...savedMeta} = groups[i];
    assert.deepEqual(savedMeta, meta);
    assert.equal(rows.length, saved.length);
    for (const [j, {original, simple, ...profile}] of rows.entries()) {
      const {original: a, simple: b, ...stored} = saved[j];
      assert.deepEqual(stored, profile);
      assert.deepEqual(a.mech, original.mech);
      assert.deepEqual(b?.mech, simple?.mech);
      assert.equal(!!b, !!simple);
    }
  }
}

const w = new WebAssembly.Instance(new WebAssembly.Module(Buffer.from(wasm, 'base64'))).exports;
function evaluate(source, args) {
  const data = Buffer.from(JSON.stringify({source, args}));
  const addr = w.reserve(data.length);
  new Uint8Array(w.memory.buffer, addr, data.length).set(data);
  const size = w.evaluate();
  return JSON.parse(Buffer.from(w.memory.buffer, w.output(), size).toString());
}
const square = String.raw`\parameters{b}
\begin{outline}
\rectangle{0}{0}{b}{100}
\end{outline}`;
assert.equal(evaluate(square, [100]).original.a, 10000);
for (const block of ['hole', 'simplified']) {
  const bad = square + '\n\\begin{' + block + '}\n\\rectangle{120}{20}{130}{30}\n\\end{' + block + '}';
  assert.ok(evaluate(bad, [100]).error, block);
}
const {templates, templatePaths} = groups[0];
let count = 0;
for (const [id, source] of Object.entries(templates)) {
  assert.equal(text(templatePaths[id]).trim(), source.trim());
  const {names} = evaluate(source);
  const profiles = groups.flatMap(g => g.rows).filter(row => row.form === id);
  assert.ok(profiles.length, id);
  for (const row of profiles) {
    const result = evaluate(source, names.map(n => row.dims[n]));
    assert.ok(!result.error, row.name + ' ' + result.error);
    for (const key of row.simple ? ['original','simple'] : ['original']) {
      const a = result[key], b = row[key];
      for (const field of ['a','c','i','bounds']) {
        const lhs = [a[field]].flat(Infinity), rhs = [b[field]].flat(Infinity);
        assert.equal(lhs.length, rhs.length);
        for (const [j, v] of lhs.entries()) {
          assert.ok(Math.abs(v - rhs[j]) <= 1e-6 + Math.abs(v) * 1e-9,
            [id, row.name, key, field, v, rhs[j]].join(' '));
        }
      }
      count++;
    }
  }
}
console.log('WASM verified', count, 'geometries');
