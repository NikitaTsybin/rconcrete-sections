"""Check completeness, physical ranges and mesh changes for the additional catalogues."""
from pathlib import Path
import csv
import json
import math
import statistics

root = Path(__file__).resolve().parents[1]
cat = {}
circles = []
checks = []

for f in sorted((root / 'data/rolled').glob('*/*/calculated.jsonl')):
    folder = f.parent
    info = json.loads((folder / 'catalog.json').read_text('utf8'))
    if info['standard_id'] not in ('gost-19771-93', 'gost-19772-93', 'gost-26020-83', 'gost-32931-2015', 'gost-8278-83', 'gost-8281-80', 'gost-8732-78', 'sto-aschm-20-93', 'tu-24107-008-00186269-2021'):
        continue
    meta = json.loads((folder / 'calculation.json').read_text('utf8'))
    data = dict(((row['name'], row) for row in csv.DictReader((folder / 'geometry.tsv').read_text('utf8').splitlines(), delimiter='\t')))
    kinds = ['original'] if info['family'] in ['tube_round', 'sheet_pile'] else ['original', 'simple']
    desired = {(name, form) for name in data for form in kinds}
    assert meta['variants'] == len(desired) and meta['elements_target'] == 5000
    for line in f.read_text('utf8').splitlines():
        (key, v) = json.loads(line)
        assert info['id'] == key['catalog'] == meta['dataset']
        name = key['profile']
        desired.remove((name, key['form']))
        assert v['it'] > 0 and math.isfinite(v['it'])
        if info['family'].startswith('tube_'):
            assert v['iw'] is None
        else:
            assert v['iw'] > 0 and math.isfinite(v['iw'])
        if info['family'] == 'tube_round':
            (h, t) = (float(data[name]['h']), float(data[name]['t']))
            exact = math.pi * (h ** 4 - (h - 2 * t) ** 4) / 32
            assert v['analytic'] and math.isclose(v['it'], exact, rel_tol=1e-10)
            circles.append(abs(v['it'] / exact - 1))
        assert set(v['shear']) == {f'{n / 10:.1f}' for n in range(6)}
        for sh in v['shear'].values():
            assert all((math.isfinite(x) for k in ['k', 'as', 'sc', 'c', 'diff'] for x in sh[k]))
            for i in [0, 1]:
                assert 0 < sh['k'][i] <= 1 and abs(sh['as'][i] * sh['c'][i] - 1) < 1e-10
        checks.append((key['catalog'], name, key['form'], v['n'], v['diff'][0], v['diff'][1], max((max(q['diff']) for q in v['shear'].values()))))
    assert not desired
    cat[info['id']] = (len(data), meta['variants'])

print('datasets/rows/variants', len(cat), sum((x[0] for x in cat.values())), len(checks))
print('round tubes', len(circles), 'worst relative error', max(circles))
for i in [3, 4, 5, 6]:
    s = sorted((r for r in checks if r[i] is not None), key=lambda r: r[i])
    label = {3: 'elements', 4: 'It', 5: 'Iomega', 6: 'kappa'}[i]
    print(label, 'median', statistics.median((r[i] for r in s)), 'maximum', s[-1][i], s[-1][:3])
assert len(cat) == 11 and sum((n for (n, _) in cat.values())) == 4085 and (len(checks) == 6023) and (len(circles) == 2146)
