"""Refait Licences-musique.txt : python outils/licences.py, depuis Rust/musique. Les briques prises par le programme Windows, chacune avec sa licence ; un même texte n'est écrit qu'une fois."""
import json, os, re, subprocess
lancer = lambda *a: subprocess.run(['cargo', *a], capture_output=True, text=True, encoding='utf-8', check=True).stdout
cible = 'x86_64-pc-windows-msvc'
prises = {tuple(l.split()[:2]) for l in lancer('tree', '--target', cible, '-e', 'normal', '--prefix', 'none', '--format', '{p}').splitlines() if l.strip()}
paquets = [p for p in json.loads(lancer('metadata', '--format-version', '1', '--filter-platform', cible))['packages'] if (p['name'], 'v' + p['version']) in prises and p['name'] != 'opti-musique']
NOMS = re.compile(r'^(licen[sc]e|copying|unlicense|notice)', re.I)
simple = lambda s: re.sub(r'\s+', ' ', s).strip()
textes, sans = {}, []
for p in sorted(paquets, key=lambda p: p['name']):
    d, l = os.path.dirname(p['manifest_path']), p['license'] or 'voir le texte'
    f = [x for x in sorted(os.listdir(d)) if NOMS.match(x) and os.path.isfile(os.path.join(d, x))]
    # Au choix entre MIT et autre chose : prise sous MIT.
    mit = [x for x in f if 'mit' in x.lower()]
    if 'MIT' in l and ' AND ' not in l and mit: f = mit
    if not f: sans.append((p, l)); continue
    t = '\n\n'.join(open(os.path.join(d, x), encoding='utf-8', errors='replace').read().replace('\r', '').strip() for x in f)
    textes.setdefault(simple(t), [t, []])[1].append((p, l))
trait = '-' * 78
o = ["Musique.exe (Opti Monor) : les projets libres dont il contient du code, et leurs licences.", "Musique.exe (Opti Monor): the open-source projects whose code is inside it, and their licenses.", "",
     "Ces licences portent sur ces projets, pas sur Opti Monor. / These licenses cover those projects, not Opti Monor.",
     "Au choix entre MIT et une autre licence, ils sont pris sous MIT. / Where MIT is one of the choices, MIT is used.",
     "Les projets sous MPL-2.0 ne sont pas modifiés ; leur code est à l'adresse indiquée, et sur https://crates.io. / MPL-2.0 projects are unmodified; their source is at the address shown, and on https://crates.io.",
     "Spotify Soloist n'est ni dans ce programme ni livré avec lui : chacun le prend chez Spotify, sous les conditions de Spotify. Opti Monor n'est pas un produit de Spotify. / Spotify Soloist is neither inside this program nor shipped with it: everyone gets it from Spotify, under Spotify's terms. Opti Monor is not a Spotify product.", ""]
ligne = lambda p, l: f"{p['name']} {p['version']} ({(p['repository'] or 'https://crates.io/crates/' + p['name']).removesuffix('.git')}) : {l}"
for t, v in sorted(textes.values(), key=lambda x: (not x[1][0][0]['name'].startswith('librespot'), x[1][0][0]['name'])):
    o += [trait, *(ligne(*x) for x in v), trait, '', t, '']
MIT = """Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE."""
# Leur paquet n'a pas le texte : le texte habituel, avec leurs auteurs.
for mit in (True, False):
    v = [x for x in sans if ('MIT' in x[1]) == mit]
    if v: o += [trait, *(ligne(*x) for x in v), trait, '', *sorted({'Copyright (c) ' + ', '.join(re.sub(r' *<.*?>', '', a) for a in x[0]['authors']) for x in v}), '', MIT if mit else 'Mozilla Public License 2.0: https://mozilla.org/MPL/2.0/', '']
open('Licences-musique.txt', 'w', encoding='utf-8-sig', newline='\r\n').write('\n'.join(o))
print(len(paquets), 'briques,', len(textes), 'textes,', len(sans), 'sans texte ;', os.path.getsize('Licences-musique.txt') // 1024, 'Ko')
print('MPL :', [p['name'] for p in paquets if 'MPL' in (p['license'] or '')])
print('sans texte :', [(p['name'], l) for p, l in sans])
print('autres :', [(p['name'], p['license']) for p in paquets if 'MIT' not in (p['license'] or '')])
