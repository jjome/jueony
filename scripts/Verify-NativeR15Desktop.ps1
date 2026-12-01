#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$Probe,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [Parameter(Mandatory)][string]$MingwBinDirectory,
    [switch]$ApprovedCopiesAndInputs,
    [switch]$QuestionFormattingAndRecovery,
    [switch]$BookmarkAndProtectedEditing,
    [switch]$DocumentApprovalsAndReferences
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$exe = (Resolve-Path -LiteralPath $Probe).Path
$mingw = (Resolve-Path -LiteralPath $MingwBinDirectory).Path
$binaryHash = (Get-FileHash -LiteralPath $exe).Hash
$out = (New-Item -ItemType Directory -Path $OutputDirectory).FullName
$cases = [ordered]@{
    table = @('window::window_table_pagination::tests::native_table_pagination_menu_cancels_applies_and_reopens_both_formats', '--ignored')
    sections = @('window::window_page_setup_scope::tests::all_section_page_setup_menu_cancels_and_saves_both_formats')
    new_document = @('window::window_tabs_test::new_document_defaults_leave_open_dirty_and_recovered_documents_unchanged')
    picture = @('window::window_tabs_test::window_table_caption_test::native_selected_png_resize_modal_recovers_both_formats')
    form = @('window::window_form_copy_test::native_business_form_menu_saves_only_approved_new_paths', '--ignored')
    agent = @('window::window_tabs_test::window_agent_review_test::native_agent_review_queue_integration', '--ignored')
    policy = @('window::window_model_agent_test::window_institution_policy_test::native_institution_policy_guards_model_menu_dispatch', '--ignored')
    latest_recovery = @('recovery_prompt::tests::startup_prefers_latest_valid_draft_after_a_failed_update_and_restart')
    forced_recovery = @('window::recovery_process_test::forced_editor_exit_restores_both_native_formats', '--ignored')
}
if (@($ApprovedCopiesAndInputs, $QuestionFormattingAndRecovery, $BookmarkAndProtectedEditing, $DocumentApprovalsAndReferences).Where({ $_ }).Count -gt 1) {
    throw 'Choose one targeted regression suite.'
}
if ($ApprovedCopiesAndInputs) {
    $cases = [ordered]@{
        form_copy = @('window::window_form_copy_test::native_business_form_menu_saves_only_approved_new_paths', '--ignored')
        approved_edit = @('window::window_model_agent_test::window_agent_delete_test::native_openai_body_range_deletion', '--ignored')
        bookmark_tab = @('window::window_bookmark_test::native_point_bookmark_edits_reject_stale_tab_selection_and_document_end')
        credentials = @('window::window_model_agent_test::provider_credential_test::native_provider_credential_round_trip', '--ignored')
        reference_picker = @('window::window_model_agent_test::temporary_reference_test::native_folderless_reference_dispatch', '--ignored')
        reference_drop = @('window::window_model_agent_test::temporary_reference_test::native_dropped_reference_dispatch', '--ignored')
        reference_synthetic_clipboard = @('window::window_model_agent_test::temporary_reference_test::native_synthetic_pasted_reference_dispatch', '--ignored')
        reference_clipboard = @('window::window_model_agent_test::temporary_reference_test::native_pasted_reference_dispatch', '--ignored')
        institution_policy = @('window::window_model_agent_test::window_institution_policy_test::native_institution_policy_guards_model_menu_dispatch', '--ignored')
    }
}
if ($QuestionFormattingAndRecovery) {
    $cases = [ordered]@{
        question = @('window::window_model_agent_test::temporary_reference_test::native_question_reference_dispatch', '--ignored')
        table_padding = @('window::window_table_cell_padding::tests::native_table_default_padding_reflows_only_inheriting_cells')
        gradient = @('window::window_page_gradient::tests::native_two_color_background_menu_renders_and_reopens')
        story_center = @('window::window_inherited_story_test::center_story_from_direct_and_inherited_pages_roundtrips_both_formats')
        story_delete = @('window::window_inherited_story_test::direct_story_delete_preserves_inherited_scope_and_neighbors_in_both_formats')
        story_focus = @('window::window_inherited_story_test::inherited_story_edits_restore_win32_body_focus_in_both_formats')
        chat_pane = @('window::window_chat_pane::tests::native_chat_pane_width_keyboard_mouse_and_restart')
        chat_history_approval = @('window::window_model_agent_test::native_response_history_requires_separate_save_confirmation', '--ignored')
        footnote = @('window::window_footnote_test::native_body_footnote_modal_restores_owner_and_caret_in_both_formats')
        footnote_restart = @('window::window_footnote_test::footnote_view_win32_preserves_directed_selection_and_caret_after_restart')
        recovery_readback = @('agent_review::tests::g068_readable_recovery_bytes_do_not_verify_the_new_edit')
        recovery_preview = @('preview::tests::g068_recovery_render_cannot_authorize_a_new_document_or_revision')
        approved_copy_failure = @('agent_review::tests::checked_approval_preserves_workspace_and_undo_on_copy_failure_in_both_formats')
        institution_policy = @('window::window_model_agent_test::window_institution_policy_test::native_institution_policy_guards_model_menu_dispatch', '--ignored')
    }
}
if ($BookmarkAndProtectedEditing) {
    $cases = [ordered]@{
        bookmark_release_menu = @('window::window_model_agent_test::window_agent_bookmark_test::menu_test::native_openai_bookmark_release_menu', '--ignored')
        bookmark_wire = @('window::window_model_agent_test::window_agent_bookmark_test::wire_test::native_openai_bookmark_loopback_approval', '--ignored')
        bookmark_tab_guard = @('window::window_bookmark_test::native_point_bookmark_edits_reject_stale_tab_selection_and_document_end')
        agent_render_rollback = @('preview::tests::g067_agent_render_failure_keeps_dirty_view_and_both_history_stacks')
        table_delete = @('window::window_table_cell_size::tests::native_delete_table_strips_preserves_survivors_and_history_in_both_formats')
        png_cut = @('window::window_tabs_test::window_table_caption_test::native_inline_png_cut_requires_confirmed_publication_in_both_formats')
        png_publication = @('clipboard::tests::png_publication_requires_the_same_handle_and_bytes')
        png_background = @('window::window_page_background_png::tests::native_first_page_png_background_approval_repaints_and_reopens')
        png_picker = @('window::window_page_background_png::tests::native_background_png_picker_selects_and_cancels_on_private_desktop')
        png_print_raster = @('window::window_page_background_png::tests::native_png_windows_print_raster', '--ignored')
        institution_policy = @('window::window_model_agent_test::window_institution_policy_test::native_institution_policy_guards_model_menu_dispatch', '--ignored')
    }
    $pngArtifacts = (New-Item -ItemType Directory -Path (Join-Path $out 'png-artifacts')).FullName
}
if ($DocumentApprovalsAndReferences) {
    $cases = [ordered]@{
        bookmark_add_menu = @('window::window_model_agent_test::window_agent_bookmark_test::menu_test::native_openai_bookmark_release_menu', '--ignored')
        bookmark_rename_menu = @('window::window_model_agent_test::window_agent_bookmark_test::rename_test::wire_test::native_openai_bookmark_rename_release_menu', '--ignored')
        bookmark_delete_internal = @('window::window_model_agent_test::window_agent_bookmark_test::delete_test::native_agent_point_bookmark_delete_approval')
        bookmark_delete_wire = @('window::window_model_agent_test::window_agent_bookmark_test::delete_test::wire_test::native_openai_bookmark_delete_release_menu', '--ignored')
        body_page_delete = @('window::window_remove_body_page::tests::native_body_page_menu_checks_display_caret_and_stale_confirmation')
        paragraph_border = @('window::window_tabs_test::native_paragraph_solid_border_preserves_fill_and_direct2d_pixels')
        reference_refresh = @('window::window_model_agent_test::reference_evidence_test::native_linked_reference_refresh_dispatch', '--ignored')
        reference_profile = @('reference_selection_dialog::native::tests::linked_restart_rechecks_selected_local_copies_and_profile_before_approval')
        reference_order = @('reference_selection_dialog::native::tests::linked_native_refresh_withdraws_and_restores_in_selection_order')
        reference_source = @('reference_approval::tests::approved_workspace_source_is_rechecked_for_external_changes')
        institution_policy = @('window::window_model_agent_test::window_institution_policy_test::native_institution_policy_guards_model_menu_dispatch', '--ignored')
    }
}
$results = foreach ($entry in $cases.GetEnumerator()) {
    $scratch = (New-Item -ItemType Directory -Path (Join-Path $out $entry.Key)).FullName
    $start = [Diagnostics.ProcessStartInfo]::new($exe)
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $start.StandardOutputEncoding = [Text.Encoding]::UTF8
    $start.StandardErrorEncoding = [Text.Encoding]::UTF8
    $start.WorkingDirectory = $scratch
    foreach ($argument in (@('--exact', '--nocapture', '--test-threads=1') + $entry.Value)) {
        $start.ArgumentList.Add($argument)
    }
    $start.Environment.Clear()
    $start.Environment['SystemRoot'] = $env:SystemRoot
    $start.Environment['WINDIR'] = $env:SystemRoot
    $start.Environment['PATH'] = "$mingw;$env:SystemRoot/System32;$env:SystemRoot"
    foreach ($name in 'TMP', 'TEMP', 'LOCALAPPDATA', 'APPDATA', 'USERPROFILE') {
        $start.Environment[$name] = $scratch
    }
    if ($BookmarkAndProtectedEditing -and $entry.Key -in 'png_background', 'png_print_raster') {
        $start.Environment['JUEONY_G055_VISUAL_OUTPUT'] = $pngArtifacts
    }
    if ($BookmarkAndProtectedEditing -and $entry.Key -eq 'png_cut') {
        $start.Environment['JUEONY_TABLE_CAPTION_DESKTOP_TEST_CHILD'] = '1'
    }
    $child = [Diagnostics.Process]::Start($start)
    try {
        $stdout = $child.StandardOutput.ReadToEndAsync()
        $stderr = $child.StandardError.ReadToEndAsync()
        $timedOut = !$child.WaitForExit(120000)
        if ($timedOut) { $child.Kill($true); $child.WaitForExit() }
        $log = $stdout.GetAwaiter().GetResult() + $stderr.GetAwaiter().GetResult()
        $path = Join-Path $out "$($entry.Key).log"
        Set-Content -LiteralPath $path -Encoding utf8 -NoNewline -Value $log
        [ordered]@{
            case = $entry.Key
            test = $entry.Value[0]
            exitCode = $child.ExitCode
            timedOut = $timedOut
            passed = !$timedOut -and $child.ExitCode -eq 0 -and $log -match '(?m)^test result: ok[.] 1 passed; 0 failed;'
            logSha256 = (Get-FileHash -LiteralPath $path).Hash
        }
    } finally { $child.Dispose() }
}
if ((Get-FileHash -LiteralPath $exe).Hash -ne $binaryHash) { throw 'Test executable changed.' }
[ordered]@{ probeSha256 = $binaryHash; cases = @($results) } |
    ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $out 'result.json') -Encoding utf8
if ($BookmarkAndProtectedEditing) {
    $pdfs = @(Get-ChildItem -LiteralPath $pngArtifacts -Filter '*.pdf' -File | Sort-Object Name | ForEach-Object {
        [ordered]@{ name = $_.Name; sha256 = (Get-FileHash -LiteralPath $_.FullName).Hash }
    })
    ConvertTo-Json -InputObject $pdfs | Set-Content -LiteralPath (Join-Path $out 'png-artifacts.json') -Encoding utf8
    if ($pdfs.Count -ne 8) { throw 'Expected four synthetic PDFs for each native format.' }
}
if (@($results | Where-Object { !$_.passed }).Count) { throw 'One or more Win32 cases failed.' }
