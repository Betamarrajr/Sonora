#!/usr/bin/env python3
"""Confronta due elenchi di comandi da tastiera esportati da Logic (Copia comandi da tastiera negli appunti).
Uso: kc_diff.py vecchio.txt nuovo.txt uscita.md"""
import sys
LAYOUT = {'È': "'", 'Ò': '/', 'À': ';', 'Ì': ']', "'": '[', '<': '`', 'Ù': '\\', 'é': '"', 'è': "'", 'ò': '/', 'à': ';', 'ì': ']', 'ù': '\\'}

def load(p):
    d = {}; grp = ''
    for line in open(p, encoding='utf-8'):
        line = line.rstrip('\n')
        if line.startswith('- '):
            grp = line[2:].strip(); continue
        if not line.startswith('\t'):
            continue
        f = line.split('\t')
        if len(f) < 2 or f[1] == 'Comando':
            continue
        name = f[1].strip(); key = f[2].strip() if len(f) > 2 else ''; tb = f[3].strip() if len(f) > 3 else ''
        k = (grp, name)
        while k in d: k = (grp, k[1] + ' #')
        d[k] = (key, tb)
    return d

def lay(k):
    return k[:-1] + LAYOUT.get(k[-1], k[-1]) if k else k

old, new, out = sys.argv[1:4]
a, b = load(old), load(new)
add = sorted(set(b) - set(a)); rem = sorted(set(a) - set(b))
ch = sorted(k for k in a if k in b and lay(a[k][0]) != b[k][0])
lo = sorted(k for k in a if k in b and a[k][0] != b[k][0] and lay(a[k][0]) == b[k][0])
grp_a = sorted({g for g, _ in a}); grp_b = sorted({g for g, _ in b})
L = ['# Comandi da tastiera 12.3 → 13.0\n',
     'Vecchio: `%s` (%d comandi, %d gruppi). Nuovo: `%s` (%d comandi, %d gruppi).' % (old, len(a), len(grp_a), new, len(b), len(grp_b)),
     'Preset 12.3: tastiera italiana; preset 13.0: «U.S.». Le scorciatoie di punteggiatura che differiscono solo per il layout sono contate a parte (%d).\n' % len(lo),
     'Aggiunti %d, rimossi o rinominati %d, scorciatoia cambiata %d.\n' % (len(add), len(rem), len(ch)),
     '## Gruppi nuovi\n'] + ['- ' + g for g in grp_b if g not in grp_a] + ['\n## Gruppi spariti\n'] + ['- ' + g for g in grp_a if g not in grp_b]
L += ['\n## Comandi aggiunti in 13.0\n'] + ['- [%s] %s%s' % (g, n, ' `%s`' % b[(g, n)][0] if b[(g, n)][0] else '') for g, n in add]
L += ['\n## Comandi rimossi o rinominati\n'] + ['- [%s] %s%s' % (g, n, ' `%s`' % a[(g, n)][0] if a[(g, n)][0] else '') for g, n in rem]
L += ['\n## Scorciatoia cambiata\n'] + ['- [%s] %s: `%s` → `%s`' % (g, n, a[(g, n)][0], b[(g, n)][0]) for g, n in ch]
open(out, 'w', encoding='utf-8').write('\n'.join(L) + '\n')
print(len(a), len(b), 'add', len(add), 'rem', len(rem), 'ch', len(ch), 'layout', len(lo))
