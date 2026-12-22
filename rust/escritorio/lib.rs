//! Lo que el escritorio, que todavía está en C (`user/apps/desktop.c`), tiene ya en Rust: se enlaza con él.
#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
extern crate alloc;
mod cara;
mod llavero;
mod marca;
