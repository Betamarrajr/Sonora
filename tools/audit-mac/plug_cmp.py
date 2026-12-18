#!/usr/bin/env python3
"""Confronta i default di un plug-in 12.3 (plugin_params/<P>_default.json, oppure <P>.json) con <P>_default.json 13.0.
Uso: plug_cmp.py vecchio_default.json vecchia_scheda.json nuovo_default.json uscita.json"""
import json, sys

def load_old(dflt, card):
    m = {}
    try:
        for p in json.load(open(dflt))['parametri']:
            m[p['nome']] = p
    except Exception:
        pass
    try:
        for p in json.load(open(card))['parametri']:
            n = p.get('nome_en') or p.get('nome')
            q = m.setdefault(n, {'nome': n, 'tipo': p.get('tipo')})
            q.setdefault('valore', p.get('default'))
            if 'default_testo' in p: q.setdefault('testo', p['default_testo'])
            for k in ('min', 'max'):
                if k in p: q.setdefault(k, p[k])
    except Exception:
        pass
    return m

old_d, old_c, new_d, out = sys.argv[1:5]
a = load_old(old_d, old_c)
b = {p['nome']: p for p in json.load(open(new_d))['parametri']}
diff = []
for n in sorted(set(a) | set(b)):
    if n not in b: diff.append({'nome': n, 'solo_12_3': a[n]}); continue
    if n not in a: diff.append({'nome': n, 'solo_13_0': b[n]}); continue
    d = {}
    for k in ('tipo', 'valore', 'testo', 'min', 'max'):
        va, vb = a[n].get(k), b[n].get(k)
        if va is not None and vb is not None and va != vb:
            d[k] = [va, vb]
    if d: diff.append({'nome': n, 'diverso': d})
res = {'vecchio': [old_d, old_c], 'nuovo': new_d, 'parametri_12_3': len(a), 'parametri_13_0': len(b),
       'esito': 'invariati' if not diff else 'differenze', 'differenze': diff,
       'nota': 'confronto di tipo, valore interno, testo mostrato, min e max; i testi 12.3 delle schede possono avere un formato abbreviato (es. "20 Hz" invece di "20.0 Hz")'}
json.dump(res, open(out, 'w'), ensure_ascii=False, indent=1)
print(out.split('/')[-1], len(a), len(b), res['esito'], len(diff))
for x in diff[:40]: print('  ', json.dumps(x, ensure_ascii=False)[:220])
