# L'installateur, par les mêmes scripts que le vrai ; puis l'ancienne version, et un installateur dont l'application ne s'ouvre pas.
set -euo pipefail
for d in parts/*/*/; do p=$(basename "$d"); [ $p = vieux ] || [ $p = panne ] || [ $p = ancien ] || { mkdir -p Rust/$p/target/release; cp "$d"*.exe "$d"*.d Rust/$p/target/release/; }; done
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Rust/application/Cargo.toml | head -1)
mkdir -p prog
if [ -f Rust/paquet/faire.sh ]; then
  # Le lecteur de musique ne vient jamais sur une branche d'essai : un autre petit programme tient sa place.
  mkdir -p Rust/musique/target/release; cp Rust/lecture/target/release/Lecture.exe Rust/musique/target/release/Musique.exe; cp Rust/lecture/target/release/Lecture.d Rust/musique/target/release/Musique.d; echo essai > Rust/musique/Licences-musique.txt
  python Rust/paquet/verifier.py --essai | tail -1; bash Rust/paquet/faire.sh "$V" v43
  cp "v43/Opti-Monor-installer-$V.exe" prog/installer.exe; python -c "import sys;i=open('prog/installer.exe','rb').read();b=open('Rust/application/target/release/OptiMonorRust.exe','rb').read();open('prog/paquet.zip','wb').write(i[len(b):])"
else
  bash outils/installer.sh "$(pwd -W)" "$V"; cat v43/zip.txt
  cp "v43/Opti Monor - installer $V.exe" prog/installer.exe; cp "v43/Opti Monor - essai $V.zip" prog/paquet.zip
fi
python - "$V" <<'P'
import io,os,sys,zipfile,glob
z=zipfile.ZipFile('prog/paquet.zip'); base=z.read('Opti Monor Rust/OptiMonorRust.exe'); entier=open('prog/installer.exe','rb').read(); assert entier==base+open('prog/paquet.zip','rb').read()
vieux=open(glob.glob('parts/*/vieux/OptiMonorRust.exe')[0],'rb').read(); print('vieux',len(vieux),'neuf',len(base))
def refaire(ou,change,tete=b''):
    o=io.BytesIO()
    with zipfile.ZipFile(o,'w',zipfile.ZIP_DEFLATED) as s:
        for n in z.namelist():
            if not n.endswith('/'): s.writestr(n,change(n,z.read(n)))
    open(ou,'wb').write(tete+o.getvalue())
# L'ancienne : presque chaque fichier change à la mise à jour.
def ancien(n,d):
    if n.endswith('/OptiMonorRust.exe'): return vieux
    if n.endswith('.exe'): return d+b'vieux'
    return d+b'\n# vieux\n' if n.endswith('.psd1') and 'Config' not in n else d
refaire('prog/vieux.zip',ancien)
plante=open(r'C:\Windows\System32\where.exe','rb').read()
refaire('prog/mauvais.exe',lambda n,d: plante if n.endswith('/OptiMonorRust.exe') else d,base)
open('prog/version.txt','w').write(sys.argv[1])
P
cp parts/*/panne/Depart.exe prog/depart-panne.exe 2>/dev/null || true
mkdir -p prog/ancien; cp parts/*/ancien/*.exe prog/ancien/
ls -la prog prog/ancien
