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
    let specs = catalog(CATALOG).expect("tests/registry.rs reads the same catalog");
    let mut code: BTreeMap<_, _> = handlers()
        .into_iter()
        .map(|handlers| (handlers.action.clone(), handlers))
        .collect();
    let join = |spec: ActionSpec| {
        let handlers = code.remove(&spec.id);
        Action {
            handlers: handlers.expect("tests/registry.rs looks for the code of each entry"),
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
