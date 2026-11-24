#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$TestExecutable,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [switch]$OpenAiPdf,
    [switch]$ClaudeWord,
    [switch]$EditingCheckpoint,
    [switch]$GeminiExcel,
    [switch]$LayoutObjects,
    [switch]$FourProviders,
    [switch]$KeyboardEvidence,
    [switch]$CalculationLayout,
    [switch]$NotesEquations,
    [switch]$StyleBackgroundStory,
    [switch]$PageTextboxAudit,
    [switch]$ReleaseDesktop,
    [switch]$ParityNumberingFields,
    [switch]$MemoViewBackup,
    [switch]$BulletMemoDelete,
    [string]$AuditFixtures,
    [switch]$MacroStyle,
    [string]$PdfToText,
    [string]$PdfFixture
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (@(@($OpenAiPdf, $ClaudeWord, $EditingCheckpoint, $GeminiExcel, $LayoutObjects, $FourProviders, $MacroStyle, $KeyboardEvidence, $CalculationLayout, $NotesEquations, $StyleBackgroundStory, $PageTextboxAudit, $ReleaseDesktop, $ParityNumberingFields, $MemoViewBackup, $BulletMemoDelete) | Where-Object { $_ }).Count -gt 1) {
    throw 'Choose one verification suite.'
}
$executable = (Resolve-Path -LiteralPath $TestExecutable).ProviderPath
if (Test-Path -LiteralPath $OutputDirectory) { throw 'Choose a new output directory.' }
$output = (New-Item -ItemType Directory -Path $OutputDirectory).FullName
$before = (Get-FileHash -LiteralPath $executable).Hash
$pdfInputs = @()
$auditInputs = @()
if ($PageTextboxAudit) {
    $AuditFixtures = (Resolve-Path -LiteralPath $AuditFixtures).ProviderPath
    $auditInputs = Get-FileHash -LiteralPath (Join-Path $AuditFixtures 'merged-overflow-hwp.hwp'), (Join-Path $AuditFixtures 'merged-overflow-hwpx.hwpx')
}
if ($FourProviders -or $KeyboardEvidence) {
    $PdfToText = (Resolve-Path -LiteralPath $PdfToText).ProviderPath
    $pdfInputs = @(Get-FileHash -LiteralPath $PdfToText)
}
if ($OpenAiPdf) {
    $PdfToText = (Resolve-Path -LiteralPath $PdfToText).ProviderPath
    $PdfFixture = (Resolve-Path -LiteralPath $PdfFixture).ProviderPath
    $pdfInputs = Get-FileHash -LiteralPath $PdfToText, $PdfFixture
}

function Invoke-Scenario([string]$Id, [string]$Test, [string]$Format = '', [string]$Scenario = '', [string]$Marker = '', [switch]$Unignored) {
    $scratch = (New-Item -ItemType Directory -Path (Join-Path $output "$Id-tmp")).FullName
    $start = [Diagnostics.ProcessStartInfo]::new($executable)
    $start.CreateNoWindow = $true
    $start.UseShellExecute = $false
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $start.StandardOutputEncoding = [Text.Encoding]::UTF8
    $start.StandardErrorEncoding = [Text.Encoding]::UTF8
    foreach ($argument in '--exact', $Test, '--nocapture', '--test-threads=1') {
        $start.ArgumentList.Add($argument)
    }
    if (!$Unignored) { $start.ArgumentList.Add('--ignored') }
    $start.Environment['TEMP'] = $scratch
    $start.Environment['TMP'] = $scratch
    if ($ParityNumberingFields -or $MemoViewBackup -or $BulletMemoDelete) {
        $start.Environment['LOCALAPPDATA'] = $scratch
        $start.Environment['APPDATA'] = $scratch
    }
    if ($MemoViewBackup) { $start.Environment['JUEONY_TABLE_CAPTION_DESKTOP_TEST_CHILD'] = '1' }
    if ($ReleaseDesktop) {
        $start.Environment['LOCALAPPDATA'] = $scratch
        $start.Environment['APPDATA'] = $scratch
        foreach ($key in @($start.Environment.Keys)) {
            if ($key.StartsWith('JUEONY_RECOVERY_PROCESS_TEST_')) { $null = $start.Environment.Remove($key) }
        }
    }
    if ($PageTextboxAudit) {
        $start.Environment['LOCALAPPDATA'] = $scratch
        $start.Environment['APPDATA'] = $scratch
        $start.Environment['JUEONY_TABLE_CAPTION_DESKTOP_TEST_CHILD'] = '1'
        $start.Environment['JUEONY_AUDIT_FIXTURES'] = $AuditFixtures
    }
    if ($EditingCheckpoint -or $GeminiExcel -or $LayoutObjects -or $FourProviders -or $MacroStyle -or $KeyboardEvidence -or $CalculationLayout -or $NotesEquations -or $StyleBackgroundStory) {
        $start.Environment['LOCALAPPDATA'] = $scratch
        $start.Environment['APPDATA'] = $scratch
    }
    if ($LayoutObjects) { $start.Environment['JUEONY_TABLE_CAPTION_DESKTOP_TEST_CHILD'] = '1' }
    if ($NotesEquations) { $start.Environment['JUEONY_TABLE_CAPTION_DESKTOP_TEST_CHILD'] = '1' }
    if ($CalculationLayout) {
        $start.Environment['JUEONY_CALCULATION_MODAL_TEST_WORKER'] = '1'
        $start.Environment['JUEONY_TABLE_CAPTION_DESKTOP_TEST_CHILD'] = '1'
    }
    $start.Environment['JUEONY_VERIFY_FORMAT'] = $Format
    $start.Environment['JUEONY_VERIFY_SCENARIO'] = $Scenario
    if ($OpenAiPdf) {
        $start.Environment['JUEONY_PDFTOTEXT'] = $PdfToText
        $start.Environment['JUEONY_PDF_UI_FIXTURE'] = $PdfFixture
    }
    if ($FourProviders -or $KeyboardEvidence) { $start.Environment['JUEONY_PDFTOTEXT'] = $PdfToText }
    $child = [Diagnostics.Process]::Start($start)
    try {
        $stdout = $child.StandardOutput.ReadToEndAsync()
        $stderr = $child.StandardError.ReadToEndAsync()
        $timeout = if ($ReleaseDesktop) { 180000 } elseif ($FourProviders -or $KeyboardEvidence -or $CalculationLayout -or $NotesEquations -or $StyleBackgroundStory -or $PageTextboxAudit -or $ParityNumberingFields -or $MemoViewBackup) { 75000 } else { 30000 }
        $finished = $child.WaitForExit($timeout)
        if (!$finished) {
            $child.Kill($true)
            $child.WaitForExit()
        }
        $log = $stdout.GetAwaiter().GetResult() + $stderr.GetAwaiter().GetResult()
        $logPath = Join-Path $output "$Id.log"
        Set-Content -LiteralPath $logPath -Value $log -NoNewline -Encoding utf8
        $passed = $finished -and $child.ExitCode -eq 0 -and $log -match '(?m)^test result: ok[.] 1 passed;'
        if ($Format) { $passed = $passed -and $log.Contains(("${Format}: $Scenario" + ', original preserved')) }
        if ($Marker) { $passed = $passed -and $log.Contains($Marker) }
        @{
            id = $Id
            status = if ($passed) { 'PASS' } elseif (!$finished) { 'TIMEOUT' } else { 'FAIL' }
            exitCode = $child.ExitCode
            logSha256 = (Get-FileHash -LiteralPath $logPath).Hash
        }
    } finally {
        $child.Dispose()
    }
}

$results = @()
if (!$LayoutObjects -and !$MacroStyle -and !$KeyboardEvidence -and !$CalculationLayout -and !$NotesEquations -and !$StyleBackgroundStory -and !$PageTextboxAudit -and !$ReleaseDesktop -and !$ParityNumberingFields -and !$MemoViewBackup -and !$BulletMemoDelete) {
    $results += Invoke-Scenario 'chat-model-menu' 'window::window_model_agent_test::native_model_agent_menu_integration'
}
if ($BulletMemoDelete) {
    $results += Invoke-Scenario 'character-bullet' 'window::window_tabs_test::native_character_bullet_popup_preserves_numbering_styles_and_history' -Unignored
    $results += Invoke-Scenario 'point-memo-delete' 'window::window_point_memo_test::native_point_memo_delete_roundtrips_both_formats' -Unignored -Marker 'hwpx: memo undone reopened, original preserved'
} elseif ($MemoViewBackup) {
    $results += Invoke-Scenario 'point-memo' 'window::window_point_memo_test::native_point_memo_modal_roundtrips_both_formats' -Unignored -Marker 'hwpx: memo undone reopened, original preserved'
    $results += Invoke-Scenario 'startup-view-backup' 'window::window_tabs_test::native_startup_view_backup_menu_preserves_cancelled_existing_and_damaged_files' -Unignored -Marker 'startup view: Shell cancel, backup, import and both document originals preserved'
} elseif ($ParityNumberingFields) {
    $results += Invoke-Scenario 'parity-background' 'window::window_solid_background_test::solid_background_menu_preserves_master_and_neighbor_in_both_formats' -Unignored
    foreach ($extension in 'hwp', 'hwpx') {
        $results += Invoke-Scenario "numbering-$extension" 'window::window_tabs_test::native_paragraph_numbering_dialog_applies_and_clears_in_both_formats' -Unignored -Scenario $extension -Marker "${extension}: numbering apply, clear, Undo and original preserved"
    }
    $results += Invoke-Scenario 'input-field' 'window::window_input_field_test::native_body_input_field_modal_roundtrips_both_formats' -Unignored -Marker 'hwpx: field undone reopened, original preserved'
} elseif ($ReleaseDesktop) {
    $results += Invoke-Scenario 'cross-page-selection' 'window::body_span_paste_test::native_shift_selection_across_a_paginated_body_and_undo' -Unignored -Marker 'pages.hwpx: keyboard selection crossed'
    foreach ($action in 'add', 'rename', 'delete') {
        $results += Invoke-Scenario "bookmark-$action" "window::window_bookmark_test::native_point_bookmark_${action}_roundtrips_both_formats" -Unignored
    }
    $results += Invoke-Scenario 'forced-recovery' 'window::recovery_process_test::forced_editor_exit_restores_both_native_formats'
} elseif ($PageTextboxAudit) {
    $results += Invoke-Scenario 'cross-page-selection' 'window::body_span_paste_test::native_shift_selection_across_a_paginated_body_and_undo' -Unignored -Marker 'pages.hwpx: keyboard selection crossed'
    $results += Invoke-Scenario 'textbox' 'window::window_tabs_test::window_table_caption_test::native_selected_textbox_modal_recovers_both_formats' -Unignored
    $results += Invoke-Scenario 'audit-navigation' 'window::window_tabs_test::audit_menu_selects_second_actual_warning_in_both_formats' -Marker 'hwpx: warning cancel, second-row navigation, stale binding and original preserved'
} elseif ($StyleBackgroundStory) {
    $results += Invoke-Scenario 'style-import' 'window::window_body_style::tests::import_body_style_menu_preserves_source_and_target_history' -Unignored -Marker 'hwpx to hwp: imported=false; source and target originals unchanged'
    $results += Invoke-Scenario 'solid-background' 'window::window_solid_background_test::solid_background_menu_preserves_master_and_neighbor_in_both_formats' -Unignored
    $results += Invoke-Scenario 'story-selection' 'window::window_tabs_test::native_story_range_and_body_return_restore_in_both_formats' -Unignored
} elseif ($NotesEquations) {
    $notes = 'window::window_footnote_test'
    $equations = 'window::window_tabs_test::window_table_caption_test'
    $results += Invoke-Scenario 'footnote' "${notes}::native_body_footnote_modal_restores_owner_and_caret_in_both_formats" -Unignored -Marker 'hwpx: note cancel, apply, reopen, Undo and original preserved'
    $results += Invoke-Scenario 'endnote' "${notes}::native_body_endnote_modal_restores_owner_and_caret_in_both_formats" -Unignored -Marker 'hwpx: note cancel, apply, reopen, Undo and original preserved'
    $results += Invoke-Scenario 'endnote-navigation' "${notes}::native_endnote_navigation_moves_body_caret_across_pages_in_both_formats" -Unignored
    $results += Invoke-Scenario 'equation-inspector' "${equations}::native_equation_inspector_picks_visible_body_bounds_and_preserves_both_formats" -Unignored
    $results += Invoke-Scenario 'fraction-ink' "${equations}::native_numeric_fraction_ink_matches_in_hwp_and_hwpx_hwnds" -Unignored
    $results += Invoke-Scenario 'radical-ink' "${equations}::native_single_digit_radical_ink_matches_in_hwp_and_hwpx_hwnds" -Unignored
    $results += Invoke-Scenario 'form-copy' 'window::window_form_copy_test::native_business_form_menu_saves_only_approved_new_paths'
} elseif ($CalculationLayout) {
    $results += Invoke-Scenario 'calculation-matrix' 'window::window_table_calculation::tests::native_table_calculation_modal_round_trip'
    $results += Invoke-Scenario 'uniform-columns' 'window::window_section_columns_test::section_columns_dialog_discovers_current_values_and_validates_or_cancels' -Unignored
    $results += Invoke-Scenario 'master-page' 'window::window_master_page_test::master_page_menu_edits_and_removes_one_line_in_both_formats' -Unignored
    $results += Invoke-Scenario 'picture-selection' 'window::window_tabs_test::native_inline_picture_highlight_restores_only_exact_saved_files' -Unignored
    $results += Invoke-Scenario 'picture-undo' 'window::window_tabs_test::window_table_caption_test::native_selected_png_resize_modal_recovers_both_formats' -Unignored
} elseif ($KeyboardEvidence) {
    $results += Invoke-Scenario 'keyboard-span' 'window::body_span_paste_test::native_reverse_body_span_paste_and_focus_loss_roundtrip_both_formats' -Unignored -Marker 'focus.hwpx: Shift+arrow selection spans paragraphs'
    $results += Invoke-Scenario 'provider-media' 'window::window_model_agent_test::window_agent_error_test::native_structured_errors_preserve_document_and_approved_chat'
    $results += Invoke-Scenario 'version-evidence' 'window::window_model_agent_test::reference_evidence_test::native_version_conflict_and_insufficient_evidence'
} elseif ($MacroStyle) {
    $results += Invoke-Scenario 'body-macro' 'window::independent_macro_test::native_body_macro_cancel_approve_reopen_and_undo' -Unignored -Marker 'hwpx: Win32 cancel, approval, reopen, Undo and original bytes'
    $results += Invoke-Scenario 'one-column' 'window::window_section_columns_test::hidden_win32_equal_columns_menu_round_trips_both_formats' -Unignored -Marker 'hwpx: one column reopened and original preserved'
    foreach ($extension in 'hwp', 'hwpx') {
        $results += Invoke-Scenario "create-style-$extension" 'window::window_body_style::tests::body_style_creation_dialog_preserves_formatting_and_history' -Unignored -Scenario $extension -Marker "${extension}: style creation, cancel, Undo/Redo and original bytes"
    }
} elseif ($LayoutObjects) {
    $results += Invoke-Scenario 'section-columns' 'window::window_section_columns_test::hidden_win32_equal_columns_menu_round_trips_both_formats' -Unignored -Marker 'hwpx: two columns reopened and original preserved'
    $results += Invoke-Scenario 'body-spacing' 'window::window_body_spacing_test::body_spacing_moves_next_paragraph_and_roundtrips' -Unignored -Marker 'hwpx: spacing, Undo/Redo, reopen and original preserved'
    $results += Invoke-Scenario 'inherited-story' 'window::window_inherited_story_test::inherited_story_edits_restore_win32_body_focus_in_both_formats' -Unignored -Marker 'hwpx Footer: inherited edit, focus, reopen, Undo and original preserved'
    $objects = 'window::window_tabs_test::window_table_caption_test'
    $results += Invoke-Scenario 'table-caption' "${objects}::native_selected_table_caption_modal_recovers_both_formats" -Unignored
    $results += Invoke-Scenario 'picture-caption' "${objects}::native_selected_picture_caption_modal_recovers_both_formats" -Unignored
    $results += Invoke-Scenario 'png-resize' "${objects}::native_selected_png_resize_modal_recovers_both_formats" -Unignored
    $results += Invoke-Scenario 'png-placement' "${objects}::native_selected_png_placement_modal_recovers_both_formats" -Unignored
} elseif ($OpenAiPdf) {
    $wire = 'window::window_model_agent_test::native_openai_rewrite_wire_integration'
    foreach ($case in 'decline', 'stale', 'cancel', 'partial', 'unsupported', 'scope', 'apply') {
        $results += Invoke-Scenario "wire-$case" $wire -Scenario $case -Marker "wire ${case}: tool contract and source bytes verified"
    }
    $pdf = 'window::window_model_agent_test::native_pdf_chat_model_dispatch'
    foreach ($case in 'Approved', 'Cancelled', 'OtherChat', 'ChangedModel', 'ChangedDestination', 'ReplacedSource') {
        $results += Invoke-Scenario "pdf-$case" $pdf -Scenario $case -Marker "pdf ${case}: scope, dispatch and source bytes verified"
    }
} elseif ($ClaudeWord) {
    $results += Invoke-Scenario 'claude-wire' 'window::window_model_agent_test::window_claude_agent_test::native_claude_rewrite_winhttp_integration'
    $results += Invoke-Scenario 'word-reference' 'window::window_model_agent_test::native_word_reference_dispatch'
    $results += Invoke-Scenario 'workspace-import' 'workspace_dialog::tests::legacy_import_native_preview_cancel_approve_and_conflict'
} elseif ($FourProviders) {
    $prefix = 'window::window_model_agent_test'
    $results += Invoke-Scenario 'openai-wire' "${prefix}::native_openai_rewrite_wire_integration"
    foreach ($provider in 'claude', 'gemini', 'hyperclova') {
        $results += Invoke-Scenario "$provider-wire" "${prefix}::window_${provider}_agent_test::native_${provider}_rewrite_winhttp_integration"
    }
    $results += Invoke-Scenario 'mixed-reference' "${prefix}::office_reference_test::native_ranked_office_reference_dispatch"
} elseif ($GeminiExcel) {
    $results += Invoke-Scenario 'gemini-wire' 'window::window_model_agent_test::window_gemini_agent_test::native_gemini_rewrite_winhttp_integration' -Marker 'Gemini apply: tool contract and source bytes verified'
    $results += Invoke-Scenario 'excel-reference' 'window::window_model_agent_test::excel_reference_test::native_excel_reference_dispatch' -Marker 'Excel InvalidWorkbook: rejected and workbook bytes verified'
    $results += Invoke-Scenario 'openai-wire' 'window::window_model_agent_test::native_openai_rewrite_wire_integration'
    $results += Invoke-Scenario 'claude-wire' 'window::window_model_agent_test::window_claude_agent_test::native_claude_rewrite_winhttp_integration'
} elseif ($EditingCheckpoint) {
    $results += Invoke-Scenario 'section-merge' 'window::window_section_merge_test::hidden_win32_section_merge_keeps_the_page_break_and_neighbor_in_both_formats' -Unignored
    foreach ($extension in 'hwp', 'hwpx') {
        $results += Invoke-Scenario "body-style-$extension" 'window::window_body_style::tests::body_style_menu_applies_and_cancels_through_win32' -Unignored -Scenario $extension -Marker "${extension}: style cancel, stale selection, apply, undo and redo, original preserved"
    }
    $results += Invoke-Scenario 'formula-fill' 'window::window_table_calculation::tests::native_formula_fill_menu_opens_and_saves_both_formats' -Unignored
    $results += Invoke-Scenario 'span-delete' 'window::window_tabs_test::native_directed_body_drag_delete_roundtrips_both_formats' -Unignored
    $results += Invoke-Scenario 'loss-notice' 'window::recovery_process_test::loss_notice_explains_the_rejection_and_same_format_save_as_works' -Unignored
} else {
    $review = 'window::window_tabs_test::window_agent_review_test::native_agent_review_queue_integration'
    foreach ($format in 'hwp', 'hwpx') {
        foreach ($scenario in 'Escape', 'Close', 'Stale', 'Apply', 'OwnerClose') {
            $results += Invoke-Scenario "$format-$scenario" $review $format $scenario
        }
    }
}
foreach ($file in $pdfInputs) {
    if ((Get-FileHash -LiteralPath $file.Path).Hash -ne $file.Hash) { throw 'PDF input or extractor changed.' }
}
foreach ($file in $auditInputs) {
    if ((Get-FileHash -LiteralPath $file.Path).Hash -ne $file.Hash) { throw 'Audit fixture changed.' }
}
if ((Get-FileHash -LiteralPath $executable).Hash -ne $before) { throw 'Test executable changed.' }
$failed = @($results | Where-Object status -ne 'PASS')
[ordered]@{
    status = if ($failed.Count) { 'AUTOMATED_FAIL' } else { 'AUTOMATED_PASS' }
    testExecutableSha256 = $before
    scenarios = $results
    pdfFixtureSha256 = if ($OpenAiPdf) { $pdfInputs[1].Hash }
    auditFixtureSha256 = if ($PageTextboxAudit) { @($auditInputs.Hash) }
    manualChecks = @{ realAccounts = 'NOT_RUN'; hancom2024 = 'NOT_RUN'; physicalPrint = 'NOT_RUN' }
} | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $output 'agent-children.json') -Encoding utf8
if ($failed.Count) { throw "Isolated child checks failed: $($failed.id -join ', ')." }
