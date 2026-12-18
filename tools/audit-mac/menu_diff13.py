#!/usr/bin/env python3
"""Confronta un menu (barra, locale, contestuale o popup) registrato in Logic 12.3 con lo stesso menu in 13.0.
Uso: menu_diff13.py vecchio.json nuovo.json uscita.md
Scrive voci aggiunte, rimosse, rinominate (stessa scorciatoia e stesso genitore) e con stato cambiato."""
import json, re, sys

def modstr(m):
    if m is None: return ''
    return ('fn' if m & 16 else '') + ('⌃' if m & 4 else '') + ('⌥' if m & 2 else '') + ('⇧' if m & 1 else '') + ('' if m & 8 else '⌘')

def norm(t):
    t = re.sub(r'^(Annulla|Ripristina) .*', r'\1 …', t)       # voci annulla/ripristina dipendono dalla cronologia
    # le letture a menu chiuso (tutta la 12.3, alcune 13.0 dell'11/12) perdono «Mostra »/«Nascondi »:
    # si confronta il titolo senza questo prefisso e con l'iniziale minuscola
    if not t.startswith('Mostra/'):
        t = re.sub(r'^(Mostra|Nascondi) ', '', t)
    return t[:1].lower() + t[1:]

# tasti di punteggiatura: la VM della 12.3 aveva la tastiera italiana, quella della 13.0 la tastiera U.S.
LAYOUT = {'È': "'", 'Ò': '/', 'À': ';', 'Ì': ']', "'": '[', '<': '`', 'Ù': '\\', 'é': '"'}
def lay(sc):
    return sc[:-1] + LAYOUT.get(sc[-1], sc[-1]) if sc else sc


def flat(path):
    d = json.load(open(path))
    if isinstance(d, dict):
        d = [d]
    s = {}
    def walk(items, p):
        for it in items or []:
            if it.get('sep') or not it.get('title'):
                continue
            t = norm(it['title'])
            if p.startswith('Finestra') and ' - ' in t:      # elenco delle finestre aperte
                continue
            k = p + ' > ' + t
            sc = it.get('scorciatoia') or ((modstr(it.get('mods')) + it['key']) if it.get('key') else '')
            s[k] = (it.get('enabled', True), sc, it.get('mark') or '')
            walk(it.get('sub') or it.get('items'), k)
    for top in d:
        name = top.get('title') or top.get('button') or top.get('elemento') or 'menu'
        walk(top.get('items'), name)
    return s

old, new, out = sys.argv[1:4]
a, b = flat(old), flat(new)
OLD_IT = '/audit26/' in old
if OLD_IT:
    a = {k: (v[0], lay(v[1]), v[2]) for k, v in a.items()}
add = sorted(set(b) - set(a)); rem = sorted(set(a) - set(b))
ren = []
for r in list(rem):
    par = r.rsplit(' > ', 1)[0]
    for x in add:
        if x.rsplit(' > ', 1)[0] == par and a[r][1] and a[r][1] == b[x][1]:
            ren.append((r, x)); rem.remove(r); add.remove(x); break
ch = sorted(k for k in a if k in b and a[k] != b[k])
def unread(k):
    # voce dentro un sottomenu che nella lettura vecchia esisteva ma senza figli (sottomenu non espanso)
    p = k.rsplit(' > ', 1)[0]
    while ' > ' in p:
        if p in a and not any(x.startswith(p + ' > ') for x in a):
            return True
        p = p.rsplit(' > ', 1)[0]
    return False
add_real = [k for k in add if not unread(k)]; add_unread = [k for k in add if unread(k)]
L = ['# Differenze menu 12.3 → 13.0: `%s`\n' % new.split('/')[-1],
     'Vecchio: `%s` (%d voci). Nuovo: `%s` (%d voci).' % (old, len(a), new, len(b)),
     'Aggiunte %d (di cui %d dentro sottomenu che la lettura vecchia non aveva espanso), rimosse %d, rinominate %d, stato cambiato %d.\n' % (len(add), len(add_unread), len(rem), len(ren), len(ch)),
     'Stato = (attiva, scorciatoia, spunta). Normalizzazioni: titoli senza «Mostra/Nascondi» iniziale e con iniziale minuscola (le letture a menu chiuso li perdono), voci Annulla/Ripristina, elenco finestre escluso, scorciatoie di punteggiatura 12.3 convertite dalla tastiera italiana alla U.S. (È→\', Ò→/, À→;, Ì→], \'→[, <→`). Gli stati attiva/spunta letti a menu chiuso possono essere vecchi.\n',
     '## Aggiunte in 13.0\n'] + ['- %s %s%s' % (k, '' if b[k][0] else '(disattivata)', ' `%s`' % b[k][1] if b[k][1] else '') for k in add_real]
L += ['\n## Voci dentro sottomenu non espansi nella lettura 12.3 (non necessariamente nuove)\n'] + ['- %s' % k for k in add_unread]
L += ['\n## Rimosse in 13.0\n'] + ['- %s%s' % (k, ' `%s`' % a[k][1] if a[k][1] else '') for k in rem]
L += ['\n## Rinominate (stessa scorciatoia)\n'] + ['- %s → %s' % (r, x.rsplit(' > ', 1)[1]) for r, x in ren]
L += ['\n## Stato cambiato\n'] + ['- %s: %s → %s' % (k, a[k], b[k]) for k in ch]
open(out, 'w').write('\n'.join(L) + '\n')
print('%-70s +%d(+%d) -%d ~%d *%d' % (new.split('/')[-1], len(add_real), len(add_unread), len(rem), len(ren), len(ch)))
