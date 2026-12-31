# etape.sh <nom> <délai en secondes> : une partie de l'essai, puis l'Explorateur remis et le journal envoyé, quoi qu'il arrive.
E=$1; D=$2; S=sortie/$E; mkdir -p "$S"
# Sur les machines ARM, une console de Linux s'ouvre toute seule et prend le clavier : elle n'a rien à faire dans nos essais.
case "$M" in *arm*) MSYS2_ARG_CONV_EXCL='*' reg add 'HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\wsl.exe' /v Debugger /d systray.exe /f > /dev/null 2>&1 < /dev/null; taskkill //im wsl.exe //f > /dev/null 2>&1 < /dev/null;; esac
envoyer() {
  for i in 1 2 3 4 5 6; do
    rm -rf ../envoi; git worktree prune; git fetch -q origin essai-barre && git worktree add -q -f --detach ../envoi origin/essai-barre || { sleep 3; continue; }
    mkdir -p "../envoi/resultats/$M/$E"; cp -r "$S"/* "../envoi/resultats/$M/$E/"
    (cd ../envoi && git add -A resultats && { git diff --cached --quiet || git commit -qm "résultat $M, $E, essai $GITHUB_RUN_NUMBER"; } && git push -q origin HEAD:essai-barre) && return 0
    sleep $((RANDOM % 5 + 2))
  done
}
git config --global user.name essai; git config --global user.email essai@users.noreply.github.com
echo "début $E" > "$S/bilan.txt"
[ -f prog/Barre.exe ] || { [ "$E" = unites ] || cp sortie/commun/fabrication.txt "$S/"; grep -aE "^error|^warning: unused|test result|FAILED|panicked" -A6 "$S"/*.txt | head -150 >> "$S/bilan.txt"; envoyer; exit 0; }
timeout -k 5 $((D + 20)) python -u outils/$(case $E in filet*|liste*|depart*) echo ouverture;; menu|capture|capture-*|autres|revient|revient-*|emojis|emojis-*|presse|admin|ecransS) echo racc/raccourcis;; controle*) echo ../Rust/barre/controle/controle;; suite*|vrai*|souris*) echo notif/${E%%-*};; *) echo barre;; esac).py "$S" prog/Barre.exe "$E" "$D" >> "$S/bilan.txt" 2>&1 < /dev/null; echo "code de fin : $?" >> "$S/bilan.txt"
[ -f prog/Barre.exe ] || cp prog/copie.exe prog/Barre.exe
# Remise garantie : plus aucun des nôtres, et un Explorateur.
taskkill //im Barre.exe //f > /dev/null 2>&1 < /dev/null
sleep 6; tasklist //fi "imagename eq explorer.exe" 2>/dev/null | grep -qi explorer.exe || { echo "REMISE : l'Explorateur manquait encore" >> "$S/bilan.txt"; cmd //c "start explorer.exe" > /dev/null 2>&1 < /dev/null; sleep 5; }
rm -rf donnees-barre
cat "$S/bilan.txt"; envoyer
