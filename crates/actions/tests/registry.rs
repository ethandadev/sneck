//! Holds the whole registry to its rules.

#[test]
fn every_entry_fits_its_code() {
    let mut faults = Vec::new();
    for action in sneck_actions::actions() {
        faults.extend(action.spec.faults());
        faults.extend(action.handlers.faults(&action.spec));
    }
    assert_eq!(faults, Vec::<String>::new());
}
