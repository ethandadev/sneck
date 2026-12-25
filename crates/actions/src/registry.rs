use std::collections::BTreeMap;

use serde::Deserialize;
use sneck_contracts::action::{ActionHandlers, ActionSpec};

const CATALOG: &str = include_str!("../catalog.toml");

/// One action: its entry in the catalog and the code of its operations.
pub struct Action {
    pub spec: ActionSpec,
    pub handlers: ActionHandlers,
}

/// Every action in the order of the catalog. The launcher asks for this once and
/// keeps the answer, because a handler holds what is kept in memory only.
pub fn actions() -> Vec<Action> {
    let specs = catalog(CATALOG).expect("tests/registry reads the same catalog");
    let mut code: BTreeMap<_, _> = handlers()
        .into_iter()
        .map(|handlers| (handlers.action.clone(), handlers))
        .collect();
    let join = |spec: ActionSpec| {
        let handlers = code.remove(&spec.id);
        Action {
            handlers: handlers.expect("tests/registry looks for the code of each entry"),
            spec,
        }
    };
    specs.into_iter().map(join).collect()
}

/// Reads the entries of a catalog. An unknown key is an error.
pub fn catalog(text: &str) -> Result<Vec<ActionSpec>, toml::de::Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Catalog {
        action: Vec<ActionSpec>,
    }

    toml::from_str::<Catalog>(text).map(|catalog| catalog.action)
}

/// What each file of an action returns, in the order of the numbers.
pub fn handlers() -> Vec<ActionHandlers> {
    vec![
        crate::a001_change_case::handlers(),
        crate::a002_count_words::handlers(),
        crate::a003_clean_up_spacing::handlers(),
        crate::a004_sort_lines::handlers(),
        crate::a005_remove_duplicate_lines::handlers(),
        crate::a006_paste_as_plain_text::handlers(),
        crate::a007_compare_two_texts::handlers(),
        crate::a008_find_and_replace::handlers(),
        crate::a009_extract_links_and_emails::handlers(),
        crate::a010_clean_a_link::handlers(),
        crate::a011_format_json::handlers(),
        crate::a012_encode_or_decode_base64::handlers(),
        crate::a013_encode_or_decode_a_url::handlers(),
        crate::a014_decode_a_jwt::handlers(),
        crate::a015_generate_uuids::handlers(),
        crate::a016_hash_text_or_a_file::handlers(),
        crate::a017_convert_a_timestamp::handlers(),
        crate::a018_test_a_regular_expression::handlers(),
        crate::a019_explain_a_cron_schedule::handlers(),
        crate::a020_convert_a_color::handlers(),
        crate::a021_check_color_contrast::handlers(),
        crate::a022_convert_number_bases::handlers(),
        crate::a023_look_up_an_http_status_code::handlers(),
        crate::a024_find_what_is_using_a_port::handlers(),
        crate::a025_convert_json_yaml_or_toml::handlers(),
        crate::a026_keep_the_computer_awake::handlers(),
        crate::a027_lock_the_screen::handlers(),
        crate::a028_put_the_computer_to_sleep::handlers(),
        crate::a029_turn_dark_mode_on_or_off::handlers(),
        crate::a030_set_the_volume_or_mute::handlers(),
        crate::a031_restart_shut_down_or_log_out::handlers(),
        crate::a032_mute_or_unmute_the_microphone::handlers(),
        crate::a033_empty_the_trash_or_recycle_bin::handlers(),
        crate::a034_eject_external_drives::handlers(),
        crate::a035_quit_an_app::handlers(),
        crate::a036_quit_all_other_apps::handlers(),
        crate::a037_show_computer_details::handlers(),
        crate::a038_show_the_busiest_apps::handlers(),
        crate::a039_show_network_details::handlers(),
        crate::a040_restart_finder_or_file_explorer::handlers(),
        crate::a041_create_a_file_here::handlers(),
        crate::a042_remove_hidden_photo_details::handlers(),
        crate::a043_rename_several_files::handlers(),
        crate::a044_compress_files::handlers(),
        crate::a045_resize_images::handlers(),
        crate::a046_convert_images::handlers(),
        crate::a047_merge_pdfs::handlers(),
        crate::a048_find_large_files::handlers(),
        crate::a049_find_duplicate_files::handlers(),
        crate::a050_open_a_terminal_here::handlers(),
        crate::a051_start_a_timer::handlers(),
        crate::a052_start_a_stopwatch::handlers(),
        crate::a053_alternate_work_and_breaks::handlers(),
        crate::a054_set_a_reminder::handlers(),
        crate::a055_convert_time_zones::handlers(),
        crate::a056_count_days_between_dates::handlers(),
        crate::a057_open_my_to_do_list::handlers(),
        crate::a058_capture_a_note::handlers(),
        crate::a059_track_time_on_a_task::handlers(),
        crate::a060_show_a_month_calendar::handlers(),
        crate::a061_convert_units::handlers(),
        crate::a062_convert_currency::handlers(),
        crate::a063_split_a_bill::handlers(),
        crate::a064_read_text_aloud::handlers(),
        crate::a065_make_a_qr_code::handlers(),
        crate::a066_read_a_qr_code_on_the_screen::handlers(),
        crate::a067_pick_a_color_from_the_screen::handlers(),
        crate::a068_copy_text_from_the_screen::handlers(),
        crate::a069_generate_a_password::handlers(),
        crate::a070_check_the_weather::handlers(),
        crate::a071_flip_a_coin::handlers(),
        crate::a072_roll_dice::handlers(),
        crate::a073_ask_the_oracle::handlers(),
        crate::a074_pick_for_me::handlers(),
        crate::a075_play_rock_paper_scissors::handlers(),
        crate::a076_look_after_a_desk_plant::handlers(),
        crate::a077_guess_the_number::handlers(),
        crate::a078_test_my_reaction_time::handlers(),
        crate::a079_test_my_typing_speed::handlers(),
        crate::a080_settle_an_argument::handlers(),
        crate::a081_invent_a_meeting_excuse::handlers(),
        crate::a082_give_myself_a_promotion::handlers(),
        crate::a083_translate_to_office_speak::handlers(),
        crate::a084_price_this_meeting::handlers(),
        crate::a085_estimate_a_project_honestly::handlers(),
        crate::a086_assign_blame::handlers(),
        crate::a087_write_an_honest_commit_message::handlers(),
        crate::a088_play_meeting_bingo::handlers(),
        crate::a089_look_busy::handlers(),
        crate::a090_resign_from_something_small::handlers(),
        crate::a091_make_text_sarcastic::handlers(),
        crate::a092_flip_text_upside_down::handlers(),
        crate::a093_rewrite_as_a_pirate::handlers(),
        crate::a094_translate_to_or_from_morse_code::handlers(),
        crate::a095_curse_this_text::handlers(),
        crate::a096_ask_the_rubber_duck::handlers(),
        crate::a097_hold_a_tiny_parade::handlers(),
        crate::a098_race_a_glacier::handlers(),
        crate::a099_play_a_tiny_trombone::handlers(),
        crate::a100_do_nothing::handlers(),
    ]
}

/// A test in here counts only if this program would run it. The other rules are
/// in `tests/registry`, which cannot see the tests of this crate.
#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::process::Command;

    use sneck_contracts::action::State;

    use super::*;

    /// What `cargo test -- --list` prints. With `--ignored`, the ones that wait
    /// for somebody to ask for them.
    fn listed(arguments: &[&str]) -> BTreeSet<String> {
        let program = std::env::current_exe().unwrap();
        let all = ["--list", "--format", "terse"].iter().chain(arguments);
        let output = Command::new(program).args(all).output().unwrap();
        assert!(output.status.success(), "{output:?}");
        let text = String::from_utf8(output.stdout).unwrap();
        let names = text.lines().filter_map(|line| line.strip_suffix(": test"));
        names.map(str::to_owned).collect()
    }

    fn run_every_time() -> BTreeSet<String> {
        &listed(&[]) - &listed(&["--ignored"])
    }

    /// Every ready operation without a test. A test belongs to the operation
    /// whose id its name starts with, such as `hash_file_reads_in_pieces` to
    /// `hash-file`, and it is in the file of the action.
    fn untested(specs: &[ActionSpec], tests: &BTreeSet<String>) -> Vec<String> {
        let snake = |id: &str| id.replace('-', "_");
        let mut untested = Vec::new();
        for spec in specs {
            let number = spec.number.unwrap_or_default();
            let file = format!("a{number:03}_{}", snake(spec.id.as_str()));
            let ids = || {
                spec.operations
                    .iter()
                    .map(|operation| operation.id.as_str())
            };
            let owner = |test: &String| {
                let name = test
                    .strip_prefix(&format!("{file}::"))?
                    .rsplit("::")
                    .next()?;
                let fits = |id: &&str| format!("{name}_").starts_with(&format!("{}_", snake(id)));
                ids().filter(fits).max_by_key(|id| id.len())
            };
            let tested: BTreeSet<_> = tests.iter().filter_map(owner).collect();
            for operation in &spec.operations {
                let id = operation.id.as_str();
                if operation.state == State::Ready && !tested.contains(id) {
                    let name = snake(id);
                    untested.push(format!(
                        "{id} is ready but no test in {file}.rs starts with {name}"
                    ));
                }
            }
        }
        untested
    }

    #[test]
    fn every_ready_operation_has_a_test() {
        let specs = catalog(CATALOG).unwrap();
        assert_eq!(untested(&specs, &run_every_time()), Vec::<String>::new());
    }

    /// The next test looks for this one and must not find it.
    #[ignore = "it shows that an ignored test does not count"]
    #[test]
    fn ignored_above() {}

    #[test]
    #[ignore = "it shows that an ignored test does not count"]
    fn ignored_below() {}

    /*
    #[test]
    fn commented_out() {}
    */

    #[test]
    fn a_test_that_never_runs_does_not_count() {
        let start = "registry::tests::";
        let names = run_every_time();
        let mut here = names.iter().filter_map(|name| name.strip_prefix(start));
        assert!(
            here.clone()
                .any(|name| name == "a_test_that_never_runs_does_not_count")
        );
        assert!(!here.any(|name| name.contains("ignored") || name.contains("commented")));
        assert!(listed(&["--ignored"]).contains(&format!("{start}ignored_above")));
    }

    #[test]
    fn a_test_counts_for_one_operation_of_its_own_file() {
        let mut specs = catalog(CATALOG).unwrap();
        let spec = &mut specs[15];
        assert_eq!(spec.id.as_str(), "hash-text-or-a-file");
        let file = spec
            .operations
            .iter_mut()
            .find(|one| one.id.as_str() == "hash-file");
        file.unwrap().state = State::Ready;
        let is_tested = |test: &str| {
            let faults = untested(&specs, &BTreeSet::from([test.to_owned()]));
            assert!(faults.len() <= 1, "{faults:?}");
            faults.is_empty()
        };
        assert!(is_tested(
            "a016_hash_text_or_a_file::tests::hash_file_reads_in_pieces"
        ));
        assert!(is_tested("a016_hash_text_or_a_file::tests::hash_file"));
        for test in [
            "a016_hash_text_or_a_file::tests::hash_text_works",
            "a016_hash_text_or_a_file::tests::hash_files",
            "a016_hash_text_or_a_file::tests::the_hash_file_works",
            "a044_compress_files::tests::hash_file_reads_in_pieces",
            "logic::a016_hash_text_or_a_file::tests::hash_file_reads_in_pieces",
        ] {
            assert!(!is_tested(test), "{test}");
        }
    }

    /// `show` is not tested by the test of `show-lists`.
    #[test]
    fn a_test_counts_for_the_longest_name_that_fits() {
        let mut specs = catalog(CATALOG).unwrap();
        let operations = &mut specs[87].operations;
        operations[0].id = sneck_contracts::names::OperationId::fixed("show");
        operations[0].state = State::Ready;
        operations[1].id = sneck_contracts::names::OperationId::fixed("show-lists");
        let test = "a088_play_meeting_bingo::tests::show_lists_works".to_owned();
        let faults = untested(&specs, &BTreeSet::from([test]));
        assert_eq!(
            faults,
            ["show is ready but no test in a088_play_meeting_bingo.rs starts with show"]
        );
    }
}
