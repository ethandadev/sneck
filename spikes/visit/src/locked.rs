//! What the lock test may say. The app reads from an entry that Apple does not
//! document whether the screen is locked. So if it sees no lock, it asks the owner.

use crate::outcome::Outcome;

/// `way` locked the screen as far as the app can see. `asked` asks the owner whether
/// it was locked.
pub fn judge(way: Option<&'static str>, asked: impl FnOnce() -> bool) -> Outcome {
    match way {
        Some(way) => Outcome::passed_if(true).with("locked by", way),
        None if asked() => Outcome::not_proved("only the owner saw the lock"),
        None => Outcome::passed_if(false).with("locked by", "nothing"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::outcome::Verdict;

    #[test]
    fn a_lock_that_the_app_did_not_see_is_no_failure() {
        let seen = judge(Some("keys"), || panic!("nobody has to be asked"));
        assert_eq!(seen.verdict, Verdict::Pass);
        assert_eq!(seen.facts(), ["locked by keys"]);
        assert_eq!(judge(None, || true).verdict, Verdict::NotProved);
        assert_eq!(judge(None, || false).verdict, Verdict::Fail);
    }
}
