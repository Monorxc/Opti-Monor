# installer.sh <dossier de travail> <version> : le ZIP, puis l'installateur en un fichier.
set -euo pipefail; N="$(pwd -W)"; mkdir -p "$N/v43"
bash "$N/outils/zip.sh" "$1" "$2" > "$N/v43/zip.txt" || { cat "$N/v43/zip.txt"; exit 1; }; E="$N/v43/Opti Monor - installer $2.exe"
P=$(powershell -NoProfile -Command "(Get-Item '$1/Rust/application/target/release/OptiMonorRust.exe').VersionInfo.ProductVersion" | tr -d '\r'); [ "$P" = "$2" ] || { echo "ARRET : le programme est en version $P, pas $2"; exit 1; }
cat "$1/Rust/application/target/release/OptiMonorRust.exe" "$N/v43/Opti Monor - essai $2.zip" > "$E"; ls -la "$E"
