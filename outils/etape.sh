# etape.sh <nom> <délai en secondes> : une partie de l'essai, puis l'Explorateur remis et le journal envoyé, quoi qu'il arrive.
E=$1; D=$2; S=sortie/$E; mkdir -p "$S"
envoyer() {
  for i in 1 2 3 4 5 6; do
    rm -rf ../envoi; git worktree prune; git fetch -q origin essai-corbeille && git worktree add -q -f --detach ../envoi origin/essai-corbeille || { sleep 3; continue; }
    mkdir -p "../envoi/resultats/$M/$E"; cp -r "$S"/* "../envoi/resultats/$M/$E/"
    (cd ../envoi && git add -A resultats && { git diff --cached --quiet || git commit -qm "résultat $M, $E, essai $GITHUB_RUN_NUMBER"; } && git push -q origin HEAD:essai-corbeille) && return 0
    sleep $((RANDOM % 5 + 2))
  done
}
git config --global user.name essai; git config --global user.email essai@users.noreply.github.com
echo "début $E" > "$S/bilan.txt"
timeout -k 5 $((D + 20)) python -u outils/essai.py "$S" "$E" "$D" >> "$S/bilan.txt" 2>&1 < /dev/null; echo "code de fin : $?" >> "$S/bilan.txt"

# Un Explorateur, quoi qu'il arrive.
taskkill //im Dossiers.exe //f > /dev/null 2>&1 < /dev/null
sleep 6; tasklist //fi "imagename eq explorer.exe" 2>/dev/null | grep -qi explorer.exe || { echo "REMISE : l'Explorateur manquait encore" >> "$S/bilan.txt"; cmd //c "start explorer.exe" > /dev/null 2>&1 < /dev/null; sleep 5; }

cat "$S/bilan.txt"; envoyer
