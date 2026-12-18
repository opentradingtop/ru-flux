#!/bin/bash
# Compila core y compiler_builtins desde las fuentes que trae rustup (rust-src), sin descargar nada.
# Uso: tools/rust_base.sh DESTINO.  Deja un "sysroot" con dos objetivos: el nucleo (sin coma flotante) y los programas (SSE2, con alloc).
set -e
D="$1"; V="${RU_RUST:-1.100.0}"; RC="rustup run $V rustc"; L="$($RC --print sysroot)/lib/rustlib/src/rust/library"
[ -f "$L/core/src/lib.rs" ] || { echo "falta rust-src: rustup component add rust-src --toolchain $V"; exit 1; }
export RUSTC_BOOTSTRAP=1   # solo aqui: core se compila con funciones internas del compilador; el codigo propio no las usa
for T in x86_64-unknown-none x86_64-unknown-linux-gnu; do
  O="$D/lib/rustlib/$T/lib"; rm -rf "$O"; mkdir -p "$O"; M=small; [ $T = x86_64-unknown-none ] && M=kernel
  F=(--edition 2024 --crate-type rlib --target $T --sysroot "$D" --out-dir "$O" --cap-lints allow -C opt-level=2 -C panic=abort -C relocation-model=static -C code-model=$M -C force-unwind-tables=no -C codegen-units=1)
  $RC --crate-name core "${F[@]}" "$L/core/src/lib.rs"
  $RC --crate-name compiler_builtins "${F[@]}" -C overflow-checks=off --cfg 'feature="compiler-builtins"' --cfg 'feature="unmangled-names"' --cfg 'feature="arch"' --extern core="$O/libcore.rlib" "$L/compiler-builtins/compiler-builtins/src/lib.rs"
  # los programas tienen ademas memoria dinamica (Vec, String): la da malloc de user/lib, a traves de ru_programa
  if [ $T = x86_64-unknown-linux-gnu ]; then $RC --crate-name alloc "${F[@]}" --extern core="$O/libcore.rlib" --extern compiler_builtins="$O/libcompiler_builtins.rlib" "$L/alloc/src/lib.rs"; fi
done
touch "$D/listo"
