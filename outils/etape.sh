# etape.sh <programme> <nom> <délai en secondes> : une partie de l'essai, puis son journal envoyé sur cette branche d'essai, quoi qu'il arrive.
P=$1; E=$2; case $E in g_*) P=g;; esac; D=$3; S=sortie/$E; mkdir -p "$S"
envoyer() {
  for i in 1 2 3 4 5 6; do
    rm -rf ../envoi; git worktree prune; git fetch -q origin essai-v1 && git worktree add -q -f --detach ../envoi origin/essai-v1 || { sleep 3; continue; }
    mkdir -p "../envoi/resultats/$M/$P-$E"; rm -f "../envoi/resultats/$M/$P-$E"/*; cp -r "$S"/* "../envoi/resultats/$M/$P-$E/"
    (cd ../envoi && git add -A resultats && { git diff --cached --quiet || git commit -qm "résultat $M, $P-$E, essai $GITHUB_RUN_NUMBER"; } && git push -q origin HEAD:essai-v1) && return 0
    sleep $((RANDOM % 5 + 2))
  done
}
git config --global user.name essai; git config --global user.email essai@users.noreply.github.com
echo "début $P $E, essai $GITHUB_RUN_NUMBER" > "$S/bilan.txt"
timeout -k 5 $((D + 20)) python -u outils/$P.py "$S" prog $E "$D" >> "$S/bilan.txt" 2>&1 < /dev/null; echo "code de fin : $?" >> "$S/bilan.txt"
cat "$S/bilan.txt"; envoyer
# Ce qui a raté, lisible sur la page sans se connecter.
python - "$S/bilan.txt" "$E" <<'P'
import sys
t=open(sys.argv[1],encoding='utf-8',errors='replace').read().splitlines(); v=[l for l in t if ' OK    ' in l or ' ECHEC ' in l]; r=[l[:420] for l in v if ' ECHEC ' in l]; fini='===== BILAN' in '\n'.join(t)
s='\n'.join([f'{len(v)-len(r)}/{len(v)} réussis'+('' if fini else ', ARRÊTÉ EN ROUTE')]+r+([] if fini else t[-25:]))
print(f"::{'error' if r or not fini else 'notice'} title={sys.argv[2]}::"+s[:3800].replace('%','%25').replace('\r','').replace('\n','%0A')); sys.exit(bool(r) or not fini)
P
