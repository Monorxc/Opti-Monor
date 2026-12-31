# etape.sh <lot> : une partie de l'essai, puis le journal envoyé, quoi qu'il arrive.
E=$1; S=sortie/$E; mkdir -p "$S"
envoyer() {
  for i in 1 2 3 4 5 6; do
    rm -rf ../envoi; git worktree prune; git fetch -q origin essai-taches && git worktree add -q -f --detach ../envoi origin/essai-taches || { sleep 3; continue; }
    rm -rf "../envoi/resultats/$M/$E"; mkdir -p "../envoi/resultats/$M/$E"; cp -r "$S"/* "../envoi/resultats/$M/$E/"
    (cd ../envoi && git add -A resultats && { git diff --cached --quiet || git commit -qm "résultat $M, $E, essai $GITHUB_RUN_NUMBER"; } && git push -q origin HEAD:essai-taches) && return 0
    sleep $((RANDOM % 5 + 2))
  done
}
git config --global user.name essai; git config --global user.email essai@users.noreply.github.com
echo "début $E" > "$S/bilan.txt"
if [ $E = unites ]; then
  (cd Rust/taches && cargo test --profile essai -- --nocapture --test-threads 1) > "$S/essais.txt" 2>&1; grep -aE "^error|test result|FAILED|panicked|^warning: unused" -A5 "$S/essais.txt" >> "$S/bilan.txt"
elif [ ! -f prog/Taches.exe ]; then cp sortie/fabrication.txt "$S/"; grep -aE "^error" -A8 sortie/fabrication.txt | head -80 >> "$S/bilan.txt"
else timeout -k 5 800 python -u outils/taches.py "$S" $E >> "$S/bilan.txt" 2>&1 < /dev/null; echo "code de fin : $?" >> "$S/bilan.txt"; fi
cat "$S/bilan.txt"; envoyer
