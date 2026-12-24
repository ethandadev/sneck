//! Which way of locking the screen works. Runs last, after the owner agreed. What
//! the result means is in `locked.rs`.

use crate::cards;
use crate::desk::Desk;
use crate::guide::Press;
use crate::locked;
use crate::native::{keys, lock};
use crate::outcome::Outcome;
use crate::plan::Test;

pub fn run(desk: &Desk) -> Outcome {
    desk.show(cards::working(Test::Lock));
    let layout = desk.on_main(keys::Layout::read);
    let has_function = lock::has_function();
    let way = lock::lock(layout);
    locked::judge(way, || {
        desk.ask_button(cards::has_it_locked()) == Press::Yes
    })
    .with("function there", has_function)
}
