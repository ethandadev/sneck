//! The 100 built-in actions and the catalog that describes them.
//!
//! `catalog.toml` has one entry for each action, and each action has a file of its
//! own here with the code of its operations. `spec/` holds what each one has to do.

#![forbid(unsafe_code)]
// clippy.toml says what goes past the Context. Nothing here can allow it again.
#![cfg_attr(
    not(test),
    forbid(clippy::disallowed_methods, clippy::disallowed_types)
)]
#![cfg_attr(test, allow(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod logic;
mod registry;

pub use registry::{Action, actions, catalog, handlers};

mod a001_change_case;
mod a002_count_words;
mod a003_clean_up_spacing;
mod a004_sort_lines;
mod a005_remove_duplicate_lines;
mod a006_paste_as_plain_text;
mod a007_compare_two_texts;
mod a008_find_and_replace;
mod a009_extract_links_and_emails;
mod a010_clean_a_link;
mod a011_format_json;
mod a012_encode_or_decode_base64;
mod a013_encode_or_decode_a_url;
mod a014_decode_a_jwt;
mod a015_generate_uuids;
mod a016_hash_text_or_a_file;
mod a017_convert_a_timestamp;
mod a018_test_a_regular_expression;
mod a019_explain_a_cron_schedule;
mod a020_convert_a_color;
mod a021_check_color_contrast;
mod a022_convert_number_bases;
mod a023_look_up_an_http_status_code;
mod a024_find_what_is_using_a_port;
mod a025_convert_json_yaml_or_toml;
mod a026_keep_the_computer_awake;
mod a027_lock_the_screen;
mod a028_put_the_computer_to_sleep;
mod a029_turn_dark_mode_on_or_off;
mod a030_set_the_volume_or_mute;
mod a031_restart_shut_down_or_log_out;
mod a032_mute_or_unmute_the_microphone;
mod a033_empty_the_trash_or_recycle_bin;
mod a034_eject_external_drives;
mod a035_quit_an_app;
mod a036_quit_all_other_apps;
mod a037_show_computer_details;
mod a038_show_the_busiest_apps;
mod a039_show_network_details;
mod a040_restart_finder_or_file_explorer;
mod a041_create_a_file_here;
mod a042_remove_hidden_photo_details;
mod a043_rename_several_files;
mod a044_compress_files;
mod a045_resize_images;
mod a046_convert_images;
mod a047_merge_pdfs;
mod a048_find_large_files;
mod a049_find_duplicate_files;
mod a050_open_a_terminal_here;
mod a051_start_a_timer;
mod a052_start_a_stopwatch;
mod a053_alternate_work_and_breaks;
mod a054_set_a_reminder;
mod a055_convert_time_zones;
mod a056_count_days_between_dates;
mod a057_open_my_to_do_list;
mod a058_capture_a_note;
mod a059_track_time_on_a_task;
mod a060_show_a_month_calendar;
mod a061_convert_units;
mod a062_convert_currency;
mod a063_split_a_bill;
mod a064_read_text_aloud;
mod a065_make_a_qr_code;
mod a066_read_a_qr_code_on_the_screen;
mod a067_pick_a_color_from_the_screen;
mod a068_copy_text_from_the_screen;
mod a069_generate_a_password;
mod a070_check_the_weather;
mod a071_flip_a_coin;
mod a072_roll_dice;
mod a073_ask_the_oracle;
mod a074_pick_for_me;
mod a075_play_rock_paper_scissors;
mod a076_look_after_a_desk_plant;
mod a077_guess_the_number;
mod a078_test_my_reaction_time;
mod a079_test_my_typing_speed;
mod a080_settle_an_argument;
mod a081_invent_a_meeting_excuse;
mod a082_give_myself_a_promotion;
mod a083_translate_to_office_speak;
mod a084_price_this_meeting;
mod a085_estimate_a_project_honestly;
mod a086_assign_blame;
mod a087_write_an_honest_commit_message;
mod a088_play_meeting_bingo;
mod a089_look_busy;
mod a090_resign_from_something_small;
mod a091_make_text_sarcastic;
mod a092_flip_text_upside_down;
mod a093_rewrite_as_a_pirate;
mod a094_translate_to_or_from_morse_code;
mod a095_curse_this_text;
mod a096_ask_the_rubber_duck;
mod a097_hold_a_tiny_parade;
mod a098_race_a_glacier;
mod a099_play_a_tiny_trombone;
mod a100_do_nothing;
