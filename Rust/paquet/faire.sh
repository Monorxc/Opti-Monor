#!/bin/bash
# Fait les deux fichiers d'une version, à partir des programmes déjà fabriqués : bash Rust/paquet/faire.sh <version> <dossier de sortie>
#   Opti-Monor-installer-X.exe : l'installateur, pour tout le monde. C'est OptiMonorRust.exe, avec le paquet collé à la fin (Rust/application/src/poser.rs).
#   Opti-Monor-Rust-X.zip      : le même paquet, celui que l'application télécharge quand on clique sur « Mettre à jour » (Rust/application/src/remplacer.rs).
# Le nom du ZIP ne doit pas changer : les versions déjà en ligne le cherchent.
set -euo pipefail
V="${1:?quelle version ?}"; S="${2:?quel dossier de sortie ?}"
mkdir -p "$S"; S="$(cd "$S" && pwd -W)" # « -W » : un chemin de Windows, que Git et Python comprennent
cd "$(dirname "$0")/../.."
ZIP="$S/Opti-Monor-Rust-$V.zip"; INSTALLATEUR="$S/Opti-Monor-installer-$V.exe"; PAQUET="$S/paquet.zip"
rm -f "$ZIP" "$INSTALLATEUR" "$PAQUET"

# Seulement ce que la version en Rust lit ou ouvre : ni l'ancien « Opti Monor.exe », ni les scripts de la 1.11.x. verifier.py connaît la même liste.
avec=(Config.psd1 'Application/*.psd1' Application/Langues/en.tsv Application/Lanceur/Pilotes.js 'Application/Lanceur/TrayCompact/*.exe' 'Application/Lanceur/TrayCompact/*.dll')
ajouts=(--prefix='Opti Monor Rust/Application/Lanceur/')
programmes=(Rust/application/target/release/OptiMonorRust.exe)
for f in logos/Batteries lecture/Lecture carte/Carte musique/Musique barre/Barre barre/Depart explorateur/Dossiers explorateur/Dossiers-relais melangeur/Melangeur taches/Taches taches/Taches-relais; do
  programmes+=("Rust/${f%/*}/target/release/${f#*/}.exe")
  ajouts+=(--add-file="${programmes[-1]}")
done
ajouts+=(--add-file=Rust/musique/Licences-musique.txt --prefix='Opti Monor Rust/' --add-file=Rust/application/target/release/OptiMonorRust.exe --add-file=Rust/Licences.txt --add-file='Rust/paquet/A LIRE EN PREMIER.txt')

# Avant d'emballer : un programme oublié à la dernière compilation partirait tel qu'il était.
python Rust/paquet/verifier.py --sources "${programmes[@]}"

git archive --format=zip "${ajouts[@]}" -o "$PAQUET" HEAD -- "${avec[@]}"
cat Rust/application/target/release/OptiMonorRust.exe "$PAQUET" > "$INSTALLATEUR"

# Les versions 0.8.3 à 0.8.25 refusent une mise à jour sans « Opti Monor.exe ». Le ZIP en a donc un : OptiMonorRust.exe sous ce nom-là.
# La nouvelle version le retire en s'ouvrant (remplacer::retirer_passerelle). L'installateur n'en a pas besoin.
passe="$S/passerelle"; rm -rf "$passe"; mkdir "$passe"
cp Rust/application/target/release/OptiMonorRust.exe "$passe/Opti Monor.exe"
git archive --format=zip "${ajouts[@]}" --add-file="$passe/Opti Monor.exe" -o "$ZIP" HEAD -- "${avec[@]}"
rm -rf "$passe" "$PAQUET"

python Rust/paquet/verifier.py "$V" "$ZIP" "$INSTALLATEUR" Rust/application/target/release/OptiMonorRust.exe
