# Chaque programme en version finale, comme pour une version donnée ; l'application une seconde fois sous un numéro plus ancien.
set -euo pipefail
rustup toolchain install 1.101.0 --profile minimal --no-self-update > /dev/null; mkdir -p sorti
faire() { (cd Rust/$1 && cargo +1.101.0 build --release --locked 2>&1 | tail -3); mkdir -p sorti/$1; cp Rust/$1/target/release/*.exe sorti/$1/; }
if [ "$PART" = application ]; then
  faire application; mkdir sorti/vieux
  sed -i '0,/^version = .*/s//version = "0.8.31"/' Rust/application/Cargo.toml
  (cd Rust/application && cargo +1.101.0 build --release 2>&1 | tail -2); cp Rust/application/target/release/OptiMonorRust.exe sorti/vieux/
else for p in barre logos lecture carte explorateur melangeur taches; do faire $p; done; fi
ls -la sorti/*
