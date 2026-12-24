//! Eight real actions, written against the interfaces to prove that they fit.
//! They are examples and not the shipped actions, which live in
//! `crates/actions`.
//!
//! Each file has the action's entry as it would stand in `catalog.toml`, its
//! code, and the test from its specification. `bypasses` tries to get around the
//! approval in every way that once worked, and `guard` tries every method.
//! `waiting` looks at the time that does not count.

mod a010_clean_a_link;
mod a018_test_a_regular_expression;
mod a027_lock_the_screen;
mod a033_empty_the_trash;
mod a041_create_a_file_here;
mod a062_convert_currency;
mod a071_flip_a_coin;
mod a097_hold_a_tiny_parade;
mod bypasses;
mod guard;
mod harness;
mod waiting;
