#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

#[cfg(windows)]
mod label_dialog;
mod section_dialogs;
mod column_dialog;
mod cell_menu;
mod cell_look_dialog;
mod margin_dialog;
mod table_look_dialog;
mod manuscript_dialog;
mod accessibility;
#[cfg(windows)]
mod agent_review;
#[cfg(windows)]
mod agent_edit_controller;
#[cfg(windows)]
mod auto_recovery;
#[cfg(windows)]
mod chat_record;
#[cfg(windows)]
mod clipboard;
#[cfg(windows)]
mod comparison_text;
#[cfg(windows)]
mod credential_session;
#[cfg(windows)]
mod hangul_chrome;
#[cfg(windows)]
mod hangul_dialog;
#[cfg(windows)]
mod character_shape_dialog;
#[cfg(windows)]
mod symbol_table_dialog;
#[cfg(windows)]
mod hangul_print_dialog;
#[cfg(windows)]
mod style_dialog;
#[cfg(windows)]
mod page_number_dialog;
#[cfg(windows)]
mod header_footer_dialog;
mod hyperlink_dialog;
mod field_input_dialog;
mod color_palette;
mod new_number_dialog;
#[cfg(windows)]
mod master_page_dialog;
mod note_shape_dialog;
mod page_border_dialog;
mod dialog_presets;
mod table_conversion_dialog;
mod section_settings_dialog;
mod text_direction_dialog;
mod control_codes_dialog;
mod quick_dialog;
mod contents_field;
mod loanword;
#[cfg(windows)]
mod long_work;
mod roman_dialog;
mod find_formats;
mod find_format_dialog;
mod character_conversion_dialog;
mod edit_box_conversion;
mod chinese_conversion;
mod hangul_conversion;
mod hangul_conversion_dialog;
mod hanja;
mod hanja_dialog;
mod equation_editor;
mod chart_designs;
mod chart_dialog;
mod drawn_dialog;
mod text_art_dialog;
mod hanja_dictionary;
mod hanja_input_dialogs;
mod hanja_word_dialog;
mod hanja_words;
mod mail_merge_contacts;
mod mail_merge_outlook;
mod mail_merge_data;
mod mail_merge_dbf;
mod mail_merge_mail;
mod mail_merge_dialog;
mod formula_dialog;
mod mail_merge_pick_dialog;
mod mail_merge_records;
mod ole_insert;
mod keyboard_macro;
mod key_macro_dialog;
mod macro_code_dialog;
mod macro_script;
mod document_info;
mod document_info_dialog;
mod ole_property_dialog;
#[cfg(windows)]
mod object_property_dialog;
#[cfg(windows)]
mod object_commands;
#[cfg(windows)]
mod object_copy_dialog;
mod madang_dialog;
mod romanize;
mod phrases;
mod phrases_dialog;
mod phrase_register_dialog;
mod char_code;
mod privacy;
mod privacy_dialog;
mod privacy_password;
mod sealed_text;
mod security_level;
mod security_password_dialog;
mod proof_mark_dialog;
mod contents_dialog;
mod cross_reference_dialog;
mod citations;
mod citations_dialog;
mod index_dialog;
#[cfg(windows)]
mod chart_image;
#[cfg(windows)]
mod inplace_editor;
#[cfg(windows)]
mod paragraph_shape_dialog;
#[cfg(windows)]
mod dictionary_dialog;
#[cfg(windows)]
mod hancom_dictionary_dialog;
#[cfg(windows)]
mod hanja_lookup_dialog;
mod gradient_presets;
#[cfg(windows)]
mod keyboard_layout;
#[cfg(windows)]
mod presentation;
#[cfg(windows)]
mod presentation_dialog;
mod presentation_range_dialog;
mod translation;
mod translation_dialog;
mod font_search_dialog;
mod font_list_dialog;
mod xml_schema;
mod xml_pattern;
mod xml_form;
mod xml_form_store;
mod braille;
mod daisy;
mod reading_dialogs;
mod document_link_dialog;
mod compatible_document_dialog;
mod bookmark_dialog;
mod bullet_dialog;
mod numbering_define_dialog;
mod style_madang_dialog;
mod table_grid_popup;
mod ccl_dialog;
mod document_find_dialog;
mod kogl_dialog;
mod ruby_dialog;
mod custom_skin;
mod format_copy_dialog;
mod paste_special_dialog;
mod go_to_dialog;
mod table_property_dialog;
mod object_grid;
mod object_shape_dialog;
mod object_shapes;
mod table_flip_dialog;
mod look_dialogs;
mod memo_boxes;
mod form_list_draw;
mod form_property_dialog;
mod preference_dialog;
mod outline_number_dialog;
mod track_display_dialog;
mod page_hide_dialog;
mod overlap_dialog;
mod sort_dialog;
mod table_sort_dialog;
mod table_strip_dialog;
mod auto_fill;
mod auto_fill_dialog;
mod block_sum;
mod document_menu;
#[cfg(windows)]
mod document_tabs;
#[cfg(windows)]
mod file_dialog;
#[cfg(windows)]
mod find_dialog;
#[cfg(windows)]
mod folder_picker;
#[cfg(windows)]
mod hangul_command_map;
#[cfg(windows)]
mod image_file_dialog;
#[cfg(windows)]
mod insert_table_dialog;
#[cfg(windows)]
mod launch_arguments;
#[cfg(windows)]
mod legacy_documents;
#[cfg(windows)]
mod macro_dialog;
#[cfg(windows)]
mod macro_library_dialog;
#[cfg(windows)]
mod modal_activation;
#[cfg(windows)]
mod model_dialog;
#[cfg(windows)]
mod n_up;
#[cfg(windows)]
mod model_job;
#[cfg(windows)]
mod model_launch;
#[cfg(windows)]
mod model_session;
#[cfg(windows)]
mod page;
mod page_arrangement;
mod clipboard_history;
mod customize;
mod customize_dialog;
mod hanja_reading;
mod keyboard_mistype;
mod own_keyboard;
mod keyboard_choice_dialog;
mod optional_modules;
mod simple_dialog;
mod view_layout;
mod zoom_dialog;
#[cfg(windows)]
mod page_setup_dialog;
#[cfg(windows)]
mod new_document_fonts_dialog;
#[cfg(windows)]
mod common_snippet_dialog;
#[cfg(windows)]
mod picture_input;
mod picture_files;
mod picture_form;
mod picture_info_dialog;
mod picture_reduce;
mod drawing_gallery;
mod licence_mark;
mod object_image;
mod ole_link_dialog;
mod screen_shot;
mod send_documents;
mod sound_recorder;
mod video_insert;
#[cfg(windows)]
mod pointer;
#[cfg(windows)]
mod preference_session;
#[cfg(windows)]
mod preview;
#[cfg(windows)]
mod print_dialog;
#[cfg(windows)]
mod print_preview;
#[cfg(windows)]
mod print_extras;
mod form_dialog;
mod pdf_save_dialog;
mod page_picture_dialog;
mod save_settings_dialog;
mod start_dialog;
mod own_templates;
mod help_dialog;
mod help_pages;
mod about_dialog;
mod print_watermark;
mod own_settings;
mod pdf_finish;
mod pdf_lock;
mod wic_encode;
mod page_grid_dialog;
mod proof_marks;
#[cfg(windows)]
mod review_notes;
#[cfg(windows)]
mod review_dialogs;
#[cfg(windows)]
mod kept_versions_dialog;
#[cfg(windows)]
mod compare_window;
mod text_import;
mod font_category;
mod font_check;
mod print_page_picker;
mod print_raster;
#[cfg(windows)]
mod pdf_ocr_copy_dialog;
#[cfg(windows)]
mod print_sink;
#[cfg(windows)]
mod print_workflow;
#[cfg(windows)]
mod profile_directory;
#[cfg(windows)]
mod quick_bookmarks;
#[cfg(windows)]
mod recent_documents;
#[cfg(windows)]
mod recovery_manager;
#[cfg(windows)]
mod recovery_prompt;
#[cfg(windows)]
mod reference_approval;
#[cfg(windows)]
mod reference_citation_edit;
#[cfg(windows)]
mod reference_review_dialog;
#[cfg(windows)]
mod reference_selection_dialog;
#[cfg(windows)]
mod reference_source;
#[cfg(windows)]
mod license_notices;
#[cfg(windows)]
mod render;
#[cfg(windows)]
mod review_structure;
#[cfg(windows)]
mod screen_fit;
#[cfg(windows)]
mod selection;
#[cfg(windows)]
mod shortcut_matrix;
#[cfg(windows)]
mod story_dialog;
#[cfg(windows)]
// The earlier list dialog, kept for its desktop tests; 문자표 (symbol_table_dialog) replaced it.
#[cfg_attr(not(test), allow(dead_code))]
mod symbol_dialog;
#[cfg(windows)]
mod text_store;
#[cfg(windows)]
mod tsf;
#[cfg(windows)]
mod window;
#[cfg(windows)]
mod workspace_chat_view;
#[cfg(windows)]
mod workspace_dialog;
mod work_document_tree;
#[cfg(windows)]
mod workspace_session;
#[cfg(all(windows, test))]
mod r12_boundary_test;

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
    use windows::core::{PCWSTR, w};

    let launch = match launch_arguments::parse_launch_arguments(std::env::args_os().skip(1)) {
        Ok(launch) => launch,
        Err(error) => {
            let message: Vec<_> = error.to_string().encode_utf16().chain([0]).collect();
            unsafe { MessageBoxW(None, PCWSTR(message.as_ptr()), w!("Jueony"), MB_OK | MB_ICONERROR) };
            return std::process::ExitCode::FAILURE;
        }
    };
    // Copies made for 보내기 and recordings that earlier runs left behind.
    std::thread::spawn(send_documents::clean_left_behind);
    // The engine lays out letters its width tables lack (Greek, Cyrillic, …) as wide as the page
    // draws them, before any document is opened.
    rhwp_wrap::set_glyph_measurer(render::measure_glyph_em);
    let ended = window::run(launch);
    send_documents::wait_for_letters();
    match ended {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            let message: Vec<_> = format!("Jueony 창을 열 수 없습니다.\n{error}")
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            unsafe {
                MessageBoxW(None, PCWSTR(message.as_ptr()), w!("Jueony"), MB_OK | MB_ICONERROR);
            }
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(not(windows))]
fn main() -> std::process::ExitCode {
    eprintln!("Jueony native editor requires Windows.");
    std::process::ExitCode::FAILURE
}
