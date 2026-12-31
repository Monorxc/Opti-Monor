# Copie le code de la barre dans l'essai, sans rien de personnel.
cd "$(dirname "$0")"; P=../../../pub/bureaux2; rm -rf Rust; mkdir -p Rust
git -C $P archive HEAD Rust/barre Rust/briques | tar x
grep -rIl "Users.PC\|Melv" Rust outils | head
