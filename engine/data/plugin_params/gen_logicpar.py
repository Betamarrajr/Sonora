#!/usr/bin/env python3
"""Genera engine/src/logicpar_data.rs dalle schede di Logic in questa cartella
(<Plugin>.json + scansioni). Uso: python3 -I gen_logicpar.py  (dalla radice del workspace o da qui).

Per ogni plug-in: elenco dei parametri nell'ordine della vista Controlli, con tipo, passo di
default, testi esatti per ogni passo (dalla scansione) e valore fisico nel motore di Sonora
per ogni passo. La mappatura verso i parametri del motore (`eng`) e la conversione delle
unità sono descritte qui sotto, plug-in per plug-in.
"""
import json, os, re, sys

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, '..', '..', 'src', 'logicpar_data.rs')


def load(n):
    with open(os.path.join(HERE, n), encoding='utf-8') as f:
        return json.load(f)


def num(t):
    m = re.search(r'[-+]?\d+(?:\.\d+)?', t)
    return float(m.group(0))


def rs(s):
    return '"' + s.replace('\\', '\\\\').replace('"', '\\"') + '"'


def f32(v):
    r = repr(float(v))
    return r if ('.' in r or 'e' in r) else r + '.0'


# ---------------------------------------------------------------- Compressor
def compressor():
    card = load('Compressor.json')
    scan = {p['nome']: p for p in load('Compressor_scan.json')['parametri']}
    # nome Logic -> (indice nel motore, conversione testo->valore del motore, opzioni->valori)
    eng = {
        'Threshold': 1, 'Ratio': 2, 'Attack': 3, 'Release': 4, 'Make Up': 9, 'Knee': 5,
        'Peak/RMS': 20, 'Auto Gain': 8, 'Distortion': 18, 'Circuit Type': 0,
        'Side Chain Detection': 21, 'Limiter Threshold': 17, 'Limiter On': 16, 'Auto Release': 11,
        'State': 15, 'Mode': 12, 'Frequency': 7, 'Q': 13, 'Gain': 14, 'Mix': 6,
        'Gain Reduction': -1, 'Input Gain': 10, 'Output Gain': 19, 'Display Select': 22,
        'View Select': 23,
    }
    # Circuit Type: ordine di Logic -> circuito del motore (0 PD, 1 VFET, 2 VOpto, 3 VVCA, 4 SVCA, 5 SFET, 6 CVCA).
    menu_vals = {'Circuit Type': [0, 4, 5, 6, 3, 1, 2]}
    # View Select: le opzioni non sono nel dump (solo il default «Output»): sono i due pulsanti dell'Editor.
    extra_opts = {'View Select': ['Side Chain', 'Output']}
    headers = {'State': 'Side Chain Filter'}
    out = []
    for p in card['parametri']:
        n = p['nome_en']
        e = {'name': n, 'eng': eng[n], 'header': headers.get(n)}
        t = p['tipo']
        if t == 'cursore':
            if n == 'Gain Reduction':
                e.update(kind='Meter', defs=0, texts=['0.0 dB'], vals=[0.0])
            elif n == 'Gain':
                # Gain del filtro della catena laterale: AX non dà l'intervallo (parametro disattivo
                # nel dump); Editor: -24…+24 dB, default 48 = 0.0 dB -> passo 0,5 dB.
                vals = [-24 + 0.5 * i for i in range(97)]
                e.update(kind='Slider', defs=48, texts=[('+' if v > 0 else '') + f'{v:.1f} dB' for v in vals], vals=vals)
            else:
                sc = scan[n]['scansione']
                assert [s[0] for s in sc] == list(range(p['min'], p['max'] + 1)), n
                texts = [s[1] for s in sc]
                if n == 'Frequency':
                    vals = [16.3516 * 2 ** (i / 12) for i in range(len(texts))]
                elif n == 'Mix':
                    vals = [num(x) / 100 for x in texts]
                else:
                    vals = [num(x) for x in texts]
                e.update(kind='Slider', defs=p['default'], texts=texts, vals=vals)
        elif t in ('menu', 'radio'):
            opts = p.get('opzioni') or extra_opts[n]
            e.update(kind='Menu' if t == 'menu' else 'Radio', defs=opts.index(p['default']), texts=opts,
                     vals=menu_vals.get(n, list(range(len(opts)))))
        elif t == 'casella':
            e.update(kind='Check', defs=int(p['default']), texts=[], vals=[0, 1])
        out.append(e)
    return 'COMPRESSOR', out


# ---------------------------------------------------------------- Channel EQ
def q_text(v):
    """Testo del Q di Logic: 2 cifre significative, scritte con 2 decimali sotto 10, 1 decimale
    sotto 100, intero da 100 (es. 0.71, 1.10, 11.0, 100)."""
    from math import floor, log10
    v = round(v, 1 - floor(log10(v)))
    if v < 9.995:
        return f'{v:.2f}'
    if v < 99.95:
        return f'{v:.1f}'
    return f'{v:.0f}'


def channel_eq():
    card = load('ChannelEQ.json')
    scans = {k: load(f'ChannelEQ_scan_{k}.json') for k in
             ('Frequency', 'Gain', 'MasterGain', 'Q_cut', 'Q_peak', 'Q_shelf', 'AnalyzerTop', 'AnalyzerDecay', 'EQScaleShift')}
    bands = ['Low Cut', 'Low Shelf', 'Peak 1', 'Peak 2', 'Peak 3', 'Peak 4', 'High Shelf', 'High Cut']
    eng = {'Master  Gain': 24}
    for k, b in enumerate(bands):
        eng[f'{b} On/Off'] = 25 + k
        eng[f'{b} Frequency'] = 3 * k
        eng[f'{b} Gain'] = 3 * k + 1
        eng[f'{b} Slope'] = 3 * k + 1
        eng[f'{b} Q-Factor'] = 3 * k + 2
    for i, n in enumerate(['Analyzer On/Off', 'Analyzer Resolution', 'Analyzer Top', 'Analyzer Position', 'Analyzer Mode',
                           'Analyzer Decay', 'Gain-Q Coupling', 'Gain-Q Couple Mode', 'Oversampling', 'Visualize Master Gain',
                           'EQ dB Scale Mode', 'EQ Scale Shift', 'Analyzer Range']):
        eng[n] = 33 + i
    law_scan = {'freq': 'Frequency', 'gain': 'Gain', 'q52': 'Q_shelf'}
    out = []
    for p in card['parametri']:
        n = p['nome_en']
        e = {'name': n, 'eng': eng[n], 'header': None}
        t = p['tipo']
        if t == 'cursore':
            if 'valori' in p:
                sname = {'Analyzer Top': 'AnalyzerTop', 'Analyzer Decay': 'AnalyzerDecay', 'EQ Scale Shift': 'EQScaleShift'}[n]
                sc = scans[sname]['valori']
                texts = [x[1] for x in sc]
                assert texts == p['valori'], n
            else:
                law = p['legge']
                if n == 'Master  Gain':
                    sname = 'MasterGain'
                elif law == 'q127':
                    sname = 'Q_cut' if 'Cut' in n else 'Q_peak'
                else:
                    sname = law_scan[law]
                sc = scans[sname]['valori']
                texts = [x[1] for x in sc]
            assert [x[0] for x in sc] == list(range(p['min'], p['max'] + 1)), n
            law = p.get('legge')
            if law == 'q127':
                vals = [0.1 * 1000 ** (i / 127) for i in range(len(texts))]
            elif law == 'q52':
                vals = [0.1 * 20 ** (i / 52) for i in range(len(texts))]
            else:
                vals = [num(x) for x in texts]
            if law in ('q127', 'q52'):
                # La legge geometrica dà esattamente i testi della scansione.
                bad = [(i, q_text(v), x) for i, (v, x) in enumerate(zip(vals, texts)) if q_text(v) != x]
                assert not bad, (n, bad[:5])
            e.update(kind='Slider', defs=p['default'], texts=texts, vals=vals)
        elif t in ('menu', 'radio'):
            opts = p['opzioni']
            if n.endswith('Slope'):
                texts = [f'{o} dB/Oct' for o in opts]
                vals = [float(o) for o in opts]
                defs = texts.index(p['default'])
            else:
                texts, vals, defs = opts, list(range(len(opts))), opts.index(p['default'])
            e.update(kind='Menu' if t == 'menu' else 'Radio', defs=defs, texts=texts, vals=vals)
        elif t == 'casella':
            e.update(kind='Check', defs=int(p['default']), texts=[], vals=[0, 1])
        out.append(e)
    assert len(out) == 46
    return 'CHANNEL_EQ', out


# ---------------------------------------------------------------- ChromaVerb
def freq_text(v):
    """Testo delle frequenze di ChromaVerb (legge 20·1000^(i/479)): arrotondamento a passi di
    1/2/5 alla terza cifra significativa (20–49,5: 0,5; 50–99: 1; 100–199: 2; 200–499: 5; …),
    1 decimale sotto 100 Hz. Riproduce le scansioni senza scarti."""
    from math import floor, log10
    e = floor(log10(v))
    m = v / 10 ** e
    st = 10 ** (e - 2) * (2 if m < 2 else 5 if m < 5 else 10)
    r = round(v / st) * st
    return f'{r:.1f} Hz' if r < 100 else f'{r:.0f} Hz'


# Indici del motore di ChromaVerb (AudioFx::ChromaVerb): 0–39 quelli di prima, 40–58 nuovi
# (ChromaExt): bande di picco del Damping EQ e accensioni, ordini e Q dell'Output EQ.
CHROMA_ENG = {
    'Dry': 10, 'Wet': 11, 'Room Type': 0, 'Predelay': 4, 'Predelay Sync': 5, 'Decay Time': 6,
    'DecayTime Sync': 7, 'Attack': 1, 'Size': 2, 'Density': 3, 'Distance': 9, 'Early/Late Mix': 18,
    'Width': 12, 'Mono Maker': 19, 'Mono Maker Freq': 20, 'Freeze': 8, 'Quality': 13,
    'Modulation Depth': 15, 'Modulation Speed': 14, 'Modulation Source': 16, 'Modulation Smoothing': 17,
    'Damping Low Shelf Freq': 21, 'Damping Low Shelf Ratio': 22, 'Damping Low Shelf Q': 23,
    'Damping Low Peak Freq': 40, 'Damping Low Peak Ratio': 41, 'Damping Low Peak Q': 42,
    'Damping High Peak Freq': 43, 'Damping High Peak Ratio': 44, 'Damping High Peak Q': 45,
    'Damping High Shelf Freq': 24, 'Damping High Shelf Ratio': 25, 'Damping High Shelf Q': 26,
    'EQ On/Off': 27,
    'Low Cut On/Off': 46, 'Low Cut Freq': 28, 'Low Cut Order': 47, 'Low Cut Q': 48,
    'Low Shelf On/Off': 49, 'Low Shelf Freq': 29, 'Low Shelf Gain': 30, 'Low Shelf Q': 50,
    'Low Peak On/Off': 51, 'Low Peak Freq': 31, 'Low Peak Gain': 32, 'Low Peak Q': 33,
    'High Peak On/Off': 52, 'High Peak Freq': 34, 'High Peak Gain': 35, 'High Peak Q': 36,
    'High Shelf On/Off': 53, 'High Shelf Freq': 37, 'High Shelf Gain': 38, 'High Shelf Q': 54,
    'High Cut On/Off': 55, 'High Cut Freq': 39, 'High Cut Order': 56, 'High Cut Q': 57,
    'Visualizer': 58,
}


def centered(texts):
    """Valori distinti per testi ripetuti (Decay Time: «1.10 s» per i passi 76…82): ogni gruppo
    si distribuisce in scala logaritmica fra i punti medi con i gruppi vicini, così ogni valore
    arrotondato dà ancora il testo di Logic."""
    from math import sqrt
    v = [num(x) for x in texts]
    groups = []
    for i, x in enumerate(v):
        if groups and groups[-1][0] == x:
            groups[-1][1].append(i)
        else:
            groups.append((x, [i]))
    out = [0.0] * len(v)
    for g, (x, idx) in enumerate(groups):
        if len(idx) == 1:
            out[idx[0]] = x
            continue
        lo = sqrt(groups[g - 1][0] * x) if g else x
        hi = sqrt(groups[g + 1][0] * x) if g + 1 < len(groups) else x
        k = len(idx)
        for j, i in enumerate(idx):
            out[i] = lo * (hi / lo) ** ((j + 0.5) / k)
    return out


def chromaverb():
    card = load('ChromaVerb.json')
    scan = {}
    for fn in ('ChromaVerb_scan.json', 'ChromaVerb_scan2.json'):
        for p in load(fn)['parametri']:
            if 'scansione' in p and len(p['scansione']) > 1:
                scan[p['nome']] = p['scansione']
    pd = load('ChromaVerb_scan_Predelay.json')
    scan['Predelay'] = pd['valori']
    # Room Type: ordine di Logic -> stanza del motore (Airy e Strange Room scambiati rispetto a prima).
    menu_vals = {'Room Type': [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 11, 13]}
    out = []
    for p in card['parametri']:
        n = p['nome_en']
        e = {'name': n, 'eng': CHROMA_ENG[n], 'header': None}
        t = p['tipo']
        if t == 'cursore':
            law = p.get('legge') or ''
            if n == 'Width':
                # Istanza mono nel dump: massimo non valido. Editor (PNG DETAILS): il cappuccio di
                # Width 100 % è al 66,4 % della corsa (linea a y 653, corsa 736…611) = 100/150:
                # 0…150 %, lineare come gli altri fader.
                vals = list(range(151))
                texts = [f'{v} %' for v in vals]
            elif n == 'Mono Maker':
                # Interruttore (pulsante di accensione nell'Editor): 0 = «Off».
                vals, texts = [0, 1], ['Off', 'On']
            elif n == 'Mono Maker Freq':
                # Non misurato (istanza mono): 20…500 Hz a passi di 1 Hz, testo come il default «20 Hz».
                vals = list(range(20, 501))
                texts = [f'{v} Hz' for v in vals]
            elif 'Freq' in n:
                vals = [20 * 1000 ** (i / 479) for i in range(480)]
                texts = [freq_text(v) for v in vals]
            elif 'Ratio' in n:
                vals = [round(0.10 + 0.01 * i, 2) for i in range(191)]
                texts = [f'{v:.2f} x' for v in vals]
            elif 'Gain' in n:
                vals = [-24 + 0.5 * i for i in range(97)]
                texts = [('+' if v > 0 else '') + f'{v:.1f} dB' for v in vals]
            elif n.endswith(' Q') and p['max'] == 127:
                vals = [0.1 * 1000 ** (i / 127) for i in range(128)]
                texts = [q_text(v) for v in vals]
            elif n.endswith(' Q') and p['max'] == 52:
                vals = [0.1 * 20 ** (i / 52) for i in range(53)]
                texts = [q_text(v) for v in vals]
            elif n == 'Modulation Speed':
                texts = [s[1] for s in scan[n]]
                vals = [0.1 * 100 ** (i / 227) for i in range(228)]
            else:
                texts = [s[1] for s in scan[n]]
                if n == 'Early/Late Mix':
                    vals = list(range(101))
                elif n == 'Modulation Depth':
                    vals = list(range(101))  # passo 0 = «off»
                elif n == 'Decay Time':
                    vals = centered(texts)
                else:
                    vals = [num(x) for x in texts]
            if n in scan:
                sc = scan[n]
                assert [s[0] for s in sc] == list(range(len(texts))), n
                bad = [(s[0], texts[s[0]], s[1]) for s in sc if texts[s[0]] != s[1]]
                assert not bad, (n, bad[:5])
            if p.get('max') is not None:
                assert len(texts) == p['max'] + 1, n
            assert texts[p['default']] == p['default_testo'], (n, texts[p['default']], p['default_testo'])
            e.update(kind='Slider', defs=p['default'], texts=texts, vals=vals)
        elif t in ('menu', 'radio'):
            opts = p['opzioni']
            vals = menu_vals.get(n, list(range(len(opts))))
            e.update(kind='Menu' if t == 'menu' else 'Radio', defs=opts.index(p['default']), texts=opts, vals=vals)
        elif t == 'casella':
            e.update(kind='Check', defs=int(p['default']), texts=[], vals=[0, 1])
        out.append(e)
    assert len(out) == 59
    return 'CHROMAVERB', out


# ---------------------------------------------------------------- Tape Delay
# Indici del motore (AudioFx::TapeDelay): 0–17 quelli di prima, 18 Sync Time (frazione di
# intero), 19 Note (menu di Logic, 17 valori). Note scrive anche Sync Time (motore).
TAPE_ENG = {
    'Feedback': 14, 'High Cut': 9, 'Low Cut': 8, 'Tempo Sync': 0, 'Note': 19, 'Deviation': 3,
    'Smoothing': 4, 'Flutter Rate': 12, 'Flutter Intensity': 13, 'LFO Rate': 10, 'LFO Intensity': 11,
    'Freeze': 15, 'Dry': 16, 'Wet': 17, 'Clip Threshold': 5, 'Delay Time': 2, 'Tape Head Mode': 7,
    'Sync Time': 18, 'Spread': 6,
}


def tape_delay():
    card = load('TapeDelay.json')
    scan = {p['nome']: p['scansione'] for p in load('TapeDelay_scan.json')['parametri'] if 'scansione' in p}
    out = []
    for p in card['parametri']:
        n = p['nome_en']
        e = {'name': n, 'eng': TAPE_ENG[n], 'header': None}
        t = p['tipo']
        if t == 'cursore':
            if n == 'Delay Time':
                # Massimo non valido nel dump (disattivo con Tempo Sync): default 6665 = «666.6 ms»
                # -> ms = (i + 1) / 10; corsa fino a 2000 ms (manuale: delay libero).
                vals = [(i + 1) / 10 for i in range(20000)]
                texts = [f'{v:.1f} ms' for v in vals]
                defs = p['default']
            elif n == 'Spread':
                # Solo istanza stereo (nessun dato nel dump): l'Editor mostra «0» con l'indice a
                # ore 12, quindi bipolare: −100…+100, testo senza unità, default 0 (passo 100).
                vals = list(range(-100, 101))
                texts = [f'{v}' for v in vals]
                defs = 100
            else:
                texts = [s[1] for s in scan[n]]
                assert [s[0] for s in scan[n]] == list(range(p['min'], p['max'] + 1)), n
                if n in ('High Cut', 'Low Cut'):
                    vals = [20 * 1000 ** (i / 119) for i in range(120)]
                elif n == 'Sync Time':
                    # Gruppi di testi uguali distribuiti in scala log; il passo 900 (default, 1/4)
                    # vale esattamente 0.25 (il gruppo «0.25» è spostato di conseguenza).
                    vals = centered(texts)
                    g = [i for i, x in enumerate(texts) if x == texts[900]]
                    k = 0.25 / vals[900]
                    for i in g:
                        vals[i] *= k
                    assert all(a < b for a, b in zip(vals, vals[1:]))
                else:
                    vals = [num(x) for x in texts]
                defs = p['default']
            if 'default_testo' in p:
                assert texts[defs] == p['default_testo'], (n, texts[defs])
            e.update(kind='Slider', defs=defs, texts=texts, vals=vals)
        elif t in ('menu', 'radio'):
            opts = p['opzioni']
            e.update(kind='Menu' if t == 'menu' else 'Radio', defs=opts.index(p['default']), texts=opts, vals=list(range(len(opts))))
        elif t == 'casella':
            e.update(kind='Check', defs=int(p['default']), texts=[], vals=[0, 1])
        out.append(e)
    assert len(out) == 19
    return 'TAPE_DELAY', out


def dedupe(vals):
    """Passi con lo stesso testo (es. Ratio 0 e 1 = "1.0:1"): valori fisici distinti, a metà
    fra i vicini, così il passo si ricava sempre dal valore."""
    v = list(vals)
    i = 0
    while i < len(v):
        j = i
        while j + 1 < len(v) and v[j + 1] == v[i]:
            j += 1
        if j > i:
            lo = v[i]
            hi = v[j + 1] if j + 1 < len(v) else v[i] + (v[i] - v[i - 1] if i else 1)
            for k in range(i, j + 1):
                v[k] = lo + (hi - lo) * (k - i) / (j - i + 1)
        i = j + 1
    return v


def emit(name, ps):
    lines = [f'pub static {name}: [LParam; {len(ps)}] = [']
    for p in ps:
        texts = ', '.join(rs(t) for t in p['texts'])
        vals = ', '.join(f32(v) for v in (dedupe(p['vals']) if p['kind'] == 'Slider' else p['vals']))
        hdr = f'Some({rs(p["header"])})' if p['header'] else 'None'
        lines.append(f'    LParam {{ name: {rs(p["name"])}, kind: LKind::{p["kind"]}, def: {p["defs"]}, eng: {p["eng"]}, header: {hdr}, texts: &[{texts}], vals: &[{vals}] }},')
    lines.append('];')
    return '\n'.join(lines)


def main():
    parts = ['// Generato da engine/data/plugin_params/gen_logicpar.py: non modificare a mano.',
             '']
    for fn in (compressor, channel_eq, chromaverb, tape_delay):
        n, ps = fn()
        parts.append(emit(n, ps))
        parts.append('')
    with open(OUT, 'w', encoding='utf-8') as f:
        f.write('\n'.join(parts))
    print('scritto', os.path.normpath(OUT))


if __name__ == '__main__':
    main()
