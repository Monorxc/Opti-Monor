# etape.sh <nom> <délai en secondes> : une partie de l'essai, puis l'Explorateur remis et le résultat envoyé, quoi qu'il arrive.
E=$1; D=$2; S=sortie/$E; mkdir -p "$S"
envoyer() {
  for i in 1 2 3 4 5 6; do
    rm -rf ../envoi; git worktree prune; git fetch -q origin essai-parametres && git worktree add -q -f --detach ../envoi origin/essai-parametres || { sleep 3; continue; }
    rm -rf "../envoi/resultats/$M/$E"; mkdir -p "../envoi/resultats/$M/$E"; cp -r "$S"/* "../envoi/resultats/$M/$E/"
    (cd ../envoi && git add -A resultats && { git diff --cached --quiet || git commit -qm "résultat $M, $E, essai $GITHUB_RUN_NUMBER"; } && git push -q origin HEAD:essai-parametres) && return 0
    sleep $((RANDOM % 5 + 2))
  done
}
git config --global user.name essai; git config --global user.email essai@users.noreply.github.com
echo "début $E, essai $GITHUB_RUN_NUMBER" > "$S/bilan.txt"
case $E in chaud*|froid*|cas*|fondu*|croise*|tiers*) set -- outils/preuve.py "$S" Barre.exe ${E%%-*} $((D-90));; b-*|ref-*) n=${E#*-}; export BUDGET=$((D-80)); set -- outils/bureaux/endurance.py "$S" Barre.exe ${n%-*} ${n##*-};; controle) set -- Rust/barre/controle/controle.py "$S" Barre.exe parametres calculatrice place_rendue bureaux;; *) set -- outils/$E.py "$S";; esac
timeout -k 5 $D python -u "$@" >> "$S/bilan.txt" 2>&1 < /dev/null; code=$?; echo "code de fin : $code" >> "$S/bilan.txt"
taskkill //im Barre.exe //f > /dev/null 2>&1 < /dev/null; taskkill //im ShellAppRuntime.exe //f > /dev/null 2>&1 < /dev/null
sleep 3; tasklist //fi "imagename eq explorer.exe" 2>/dev/null | grep -qi explorer.exe || { echo "REMISE : l'Explorateur manquait encore" >> "$S/bilan.txt"; cmd //c "start explorer.exe" > /dev/null 2>&1 < /dev/null; sleep 5; }
cat "$S/bilan.txt"; envoyer; exit $code
