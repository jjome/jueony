#requires -Version 7.0
param(
    [Parameter(Mandatory)][string]$Probe,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [Parameter(Mandatory)][string]$MingwBinDirectory,
    [switch]$ApprovedCopiesAndInputs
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
if (@($results | Where-Object { !$_.passed }).Count) { throw 'One or more Win32 cases failed.' }
