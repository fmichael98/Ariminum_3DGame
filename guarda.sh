exec > uscita.txt 2>&1
rustup toolchain install 1.100.1 --profile minimal; rustup default 1.100.1
cargo new prova; cd prova
cargo add rapier3d --no-default-features --features dim3,f32,std,enhanced-determinism >/dev/null 2>&1
cargo add glam@0.33 >/dev/null 2>&1
cp ../prova.rs src/main.rs; cargo run 2>&1 | grep -v "Compiling\|Download"
