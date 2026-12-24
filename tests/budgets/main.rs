//! The budgets of the specs, on the real chip with the real engine and fonts. They mean something only in a
//! release build: `cargo test --release --test budgets -- --test-threads 1 --nocapture`.

#[cfg(all(test, not(debug_assertions)))]
#[path = "../whole/support/chip.rs"]
mod chip;
#[cfg(all(test, not(debug_assertions)))]
mod live;
#[cfg(all(test, not(debug_assertions)))]
mod speed;
