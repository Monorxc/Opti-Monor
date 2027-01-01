# L'installateur, par les mêmes scripts que le vrai ; puis l'ancienne version, et un installateur dont l'application ne s'ouvre pas.
set -euo pipefail
for d in parts/*/*/; do p=$(basename "$d"); [ $p = vieux ] || { mkdir -p Rust/$p/target/release; cp "$d"*.exe Rust/$p/target/release/; }; done
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Rust/application/Cargo.toml | head -1)
bash outils/installer.sh "$(pwd -W)" "$V"; cat v43/zip.txt
mkdir -p prog; cp "v43/Opti Monor - installer $V.exe" prog/installer.exe; cp "v43/Opti Monor - essai $V.zip" prog/paquet.zip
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
ls -la prog
