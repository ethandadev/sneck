//! Which way of locking the screen works. Runs last, after the owner agreed.

use crate::cards;
use crate::desk::Desk;
use crate::native::{keys, lock};
use crate::outcome::Outcome;
use crate::plan::Test;

pub fn run(desk: &Desk) -> Outcome {
    desk.show(cards::working(Test::Lock));
    let layout = desk.on_main(keys::Layout::read);
    let has_function = lock::has_function();
    let way = lock::lock(layout);
    Outcome::passed_if(way.is_some())
        .with("locked by", way.unwrap_or("nothing"))
        .with("function there", has_function)
}
