#!/bin/bash
# Compila tools/pruebas/modelo/intel.c con el motor de LUMEN para Intel. Uso: intel.sh CARPETA   (deja CARPETA/intel; necesita Rosetta para ejecutarlo)
set -e; cd "$(dirname "$0")/../../.."; O=$1; V="${RU_RUST:-1.100.0}"; RC="rustup run $V rustc"; T=x86_64-apple-darwin; B=$O/base/lib/rustlib/$T/lib; mkdir -p "$B"
if [ ! -f "$O/base/listo" ]; then
  L="$($RC --print sysroot)/lib/rustlib/src/rust/library"; F=(--edition 2024 --crate-type rlib --target $T --sysroot "$O/base" --out-dir "$B" --cap-lints allow -C opt-level=2 -C panic=abort -C codegen-units=1)
  export RUSTC_BOOTSTRAP=1
  $RC --crate-name core "${F[@]}" "$L/core/src/lib.rs"
  $RC --crate-name compiler_builtins "${F[@]}" -C overflow-checks=off --cfg 'feature="compiler-builtins"' --cfg 'feature="unmangled-names"' --cfg 'feature="arch"' --extern core="$B/libcore.rlib" "$L/compiler-builtins/compiler-builtins/src/lib.rs"
  $RC --crate-name alloc "${F[@]}" --extern core="$B/libcore.rlib" --extern compiler_builtins="$B/libcompiler_builtins.rlib" "$L/alloc/src/lib.rs"; unset RUSTC_BOOTSTRAP; touch "$O/base/listo"
fi
F=(--edition 2024 --target $T --sysroot "$O/base" -C opt-level=3 -C panic=abort -C overflow-checks=on -D warnings)
$RC "${F[@]}" --crate-type rlib --crate-name ru_modelo --out-dir "$O" rust/modelo/lib.rs
cat > "$O/todo.rs" <<R
#![no_std]
#![allow(unexpected_cfgs)]
extern crate alloc;
#[path = "$PWD/rust/modelo/c.rs"] mod c; pub use c::*;
#[path = "$PWD/tools/pruebas/modelo/iguales.rs"] mod iguales; pub use iguales::*;
unsafe extern "C" { fn malloc(n: usize) -> *mut u8; fn free(p: *mut u8); fn abort() -> !; }
struct M; unsafe impl core::alloc::GlobalAlloc for M { unsafe fn alloc(&self, l: core::alloc::Layout) -> *mut u8 { unsafe { malloc(l.size()) } } unsafe fn dealloc(&self, p: *mut u8, _: core::alloc::Layout) { unsafe { free(p) } } }
#[global_allocator] static A: M = M;
#[panic_handler] fn p(_: &core::panic::PanicInfo) -> ! { unsafe { abort() } }
R
$RC "${F[@]}" --cfg prueba_mac -A unused_attributes --crate-type staticlib --crate-name todo --extern ru_modelo="$O/libru_modelo.rlib" -o "$O/libtodo.a" "$O/todo.rs"
clang -arch x86_64 -O2 -w -o "$O/intel" tools/pruebas/modelo/intel.c "$O/libtodo.a"
