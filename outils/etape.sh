# etape.sh <programme> <nom> <délai en secondes> : une partie de l'essai, puis son journal envoyé sur cette branche d'essai, quoi qu'il arrive.
P=$1; E=$2; D=$3; S=sortie/$E; mkdir -p "$S"
envoyer() {
  for i in 1 2 3 4 5 6; do
    rm -rf ../envoi; git worktree prune; git fetch -q origin essai-depart && git worktree add -q -f --detach ../envoi origin/essai-depart || { sleep 3; continue; }
    mkdir -p "../envoi/resultats/$M/$P-$E"; rm -f "../envoi/resultats/$M/$P-$E"/*; cp -r "$S"/* "../envoi/resultats/$M/$P-$E/"
    (cd ../envoi && git add -A resultats && { git diff --cached --quiet || git commit -qm "résultat $M, $P-$E, essai $GITHUB_RUN_NUMBER"; } && git push -q origin HEAD:essai-depart) && return 0
    sleep $((RANDOM % 5 + 2))
  done
}
git config --global user.name essai; git config --global user.email essai@users.noreply.github.com
echo "début $P $E, essai $GITHUB_RUN_NUMBER" > "$S/bilan.txt"
timeout -k 5 $((D + 20)) python -u outils/$P.py "$S" prog $E "$D" >> "$S/bilan.txt" 2>&1 < /dev/null; echo "code de fin : $?" >> "$S/bilan.txt"
cat "$S/bilan.txt"; envoyer
