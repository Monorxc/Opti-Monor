set -euo pipefail
N="$(pwd -W)"
# Le dossier de travail à empaqueter : zip.sh <dossier> <version>. Tous les programmes y sont déjà fabriqués en version finale.
D="${1:?}"; V="${2:?quelle version ?}"
cd "$D"
mkdir -p "$N/v43"; echo "Essai" > "$N/v43/A LIRE EN PREMIER.txt"
# Seulement ce que la version en Rust lit ou ouvre : ni l'ancien « Opti Monor.exe », ni les scripts de la 1.11.x.
avec=(Config.psd1 'Application/*.psd1' Application/Langues/en.tsv Application/Lanceur/Pilotes.js 'Application/Lanceur/TrayCompact/*.exe' 'Application/Lanceur/TrayCompact/*.dll')
Z="$N/v43/Opti Monor - essai $V.zip"; rm -f "$Z"
git archive --format=zip --prefix='Opti Monor Rust/Application/Lanceur/' --add-file=Rust/logos/target/release/Batteries.exe --add-file=Rust/lecture/target/release/Lecture.exe --add-file=Rust/carte/target/release/Carte.exe --add-file=Rust/barre/target/release/Barre.exe --add-file=Rust/barre/target/release/Depart.exe --add-file=Rust/explorateur/target/release/Dossiers.exe --add-file=Rust/explorateur/target/release/Dossiers-relais.exe --add-file=Rust/melangeur/target/release/Melangeur.exe --add-file=Rust/taches/target/release/Taches.exe --add-file=Rust/taches/target/release/Taches-relais.exe --prefix='Opti Monor Rust/' --add-file=Rust/application/target/release/OptiMonorRust.exe --add-file=Rust/Licences.txt --add-file="$N/v43/A LIRE EN PREMIER.txt" -o "$Z" HEAD -- "${avec[@]}"
python - "$Z" <<'P'
import sys,zipfile,re,struct
rate=[]
z=zipfile.ZipFile(sys.argv[1]); assert z.testzip() is None
n=z.namelist(); print(len(n),'fichiers'); print('\n'.join(x for x in n if x.lower().endswith('.exe') or x.count('/')==1))
mots=[b'librespot',b'spotify:']
for x in n:
    d=z.read(x); b=d.lower(); u=d.replace(b'\0',b'').lower()
    r=[m.decode() for m in mots if m.lower() in b or m.lower() in u]
    if r: print('!!',x,r)
    if [m for m in r if 'users' not in m.lower() and not (m=='spotify:' and x.endswith('en.tsv') and b.count(b'spotify:')==b.count(b'spotify: '))]: rate.append((x,r)) # « C:\\Users\\PC » dans un programme : l'adresse où il est fabriqué
    if x.endswith(('/Opti Monor.exe','.ps1','.bat','.cs')): rate.append(('ancien fichier',x))
    if x.endswith('.exe') and b'VCRUNTIME140.dll' in d: rate.append(('VCRUNTIME',x))
if rate: sys.exit('ARRET : '+str(rate))
P
ls -la "$Z"
