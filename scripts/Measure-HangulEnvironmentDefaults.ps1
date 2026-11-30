#requires -Version 7.0
<#
.SYNOPSIS
N017 measurement sheet for Hancom Office Hangul 2024 environment defaults and lifetimes.

.DESCRIPTION
Prepare (default): reads the native setting list from `jueony-workspace environment-defaults`
and writes a new CSV sheet with one row per setting. Each row carries the native default and
lifetime, what the repository documents for Hangul, and the parity-plan transitions
(docs/25-hangul-parity-and-state-plan.md, section 8) to perform in Hangul. A tester fills the
`hangul_*` and `observed_*` columns while operating an installed Hangul 2024 on a synthetic
document. Nothing in this script starts, reads or changes Hangul, its registry or its templates.

Compare (-Compare): reads a filled sheet and reports, per setting, whether the observed Hangul
default and lifetime match the native ones. It exits with 1 when any row is unfilled or differs.
The filled sheet is never modified.

.EXAMPLE
pwsh scripts/Measure-HangulEnvironmentDefaults.ps1 -Executable build/<kit>/jueony-workspace.exe
pwsh scripts/Measure-HangulEnvironmentDefaults.ps1 -Compare build/n017/hangul-environment-filled.csv
#>
param(
    [string]$Executable,
    [string]$Sheet,
    [string]$Compare,
    [string]$HangulPath
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$repository = Split-Path -Parent $PSScriptRoot

$transitions = [ordered]@{
    T01 = '변경 → 같은 창의 다른 문서 탭 → 원래 탭: 문서별/전역 범위, 포커스'
    T02 = '현재 문서 설정 변경 → 새 문서 만들기: 현재 문서 값과 새 문서 기본값 분리'
    T03 = '새 문서 기본값 변경 → 기존 문서 → 새 문서: 기존 문서 불변, 새 문서만 적용'
    T04 = '저장 → 닫기 → 원본 다시 열기: 문서 환경·보기 상태'
    T05 = '정상 종료 → 앱 재실행: 설정·최근 문서·보기의 기준 수명'
    T06 = '미저장 변경 → 닫기 취소/저장/버리기'
    T07 = '복구 시점 전후 강제 종료: 보존 시점, 문서 복구'
    T08 = '다른 이름/형식 저장 → 양쪽 재열기'
    T09 = '외부에서 파일 수정·이름 변경·삭제: 최근 문서와 재연결'
    T10 = '저장 중 편집·중복 저장'
    T11 = '설정·파일 쓰기 실패'
    T12 = '두 창에서 공통 설정 변경'
    T13 = '창·DPI·모니터 변경: 배율·맞춤 모드'
    T14 = '앱 업데이트·설정 형식 변경'
    T15 = '새 사용자 프로필·초기화·설정 가져오기'
    T16 = '편집 → AI 변경 → 되돌리기'
}
$lifetimes = @('profile', 'document', 'window', 'unknown')

if ($Compare) {
    $rows = @(Import-Csv -LiteralPath (Get-Item -LiteralPath $Compare).FullName -Encoding utf8)
    if ($rows.Count -eq 0) { throw 'The sheet has no rows.' }
    $failed = $false
    $report = foreach ($row in $rows) {
        $observedLifetime = "$($row.hangul_lifetime_observed)".Trim().ToLowerInvariant()
        $observedDefault = "$($row.hangul_default_observed)".Trim()
        $state = if (!$observedLifetime -or !$observedDefault -or !"$($row.observed_at)".Trim()) {
            'not filled'
        } elseif ($lifetimes -notcontains $observedLifetime) {
            'invalid lifetime'
        } elseif ($observedLifetime -ne $row.jueony_lifetime) {
            'lifetime differs'
        } elseif ($observedDefault -ne $row.jueony_default) {
            'default differs'
        } else {
            'same'
        }
        if ($state -ne 'same') { $failed = $true }
        [pscustomobject]@{
            Key = $row.key
            Native = "$($row.jueony_default) / $($row.jueony_lifetime)"
            Hangul = "$observedDefault / $observedLifetime"
            Result = $state
        }
    }
    $report | Format-Table -AutoSize
    if ($failed) {
        Write-Output 'Some settings are unfilled or differ. Record each difference as a parity item; do not edit the native list to match without a decision.'
        exit 1
    }
    Write-Output 'Every measured Hangul default and lifetime matches the native setting.'
    return
}

if (!$IsWindows) { throw 'Preparing the sheet requires the Windows jueony-workspace executable.' }
if (!$Executable) { throw 'Pass -Executable <jueony-workspace.exe> to prepare a sheet, or -Compare <filled.csv>.' }
$cli = (Get-Item -LiteralPath $Executable).FullName
$output = & $cli environment-defaults
if ($LASTEXITCODE -ne 0) { throw "jueony-workspace environment-defaults failed with $LASTEXITCODE." }
$list = ($output -join "`n") | ConvertFrom-Json
if ($list.version -ne 1) { throw "Unsupported environment list version $($list.version)." }

$hangulVersion = ''
if ($HangulPath) {
    # Only the file version resource is read; the program is not started.
    $hangulVersion = (Get-Item -LiteralPath $HangulPath).VersionInfo.ProductVersion
}

if (!$Sheet) {
    $directory = Join-Path $repository 'build/n017'
    New-Item -ItemType Directory -Force -Path $directory | Out-Null
    $Sheet = Join-Path $directory "hangul-environment-sheet-$(Get-Date -Format 'yyyyMMdd-HHmmss').csv"
}
if (Test-Path -LiteralPath $Sheet) { throw 'The sheet already exists. Choose a new path so earlier observations are kept.' }

$rows = foreach ($setting in $list.settings) {
    $procedure = @($setting.transitions | ForEach-Object { "$_ $($transitions[$_])" }) -join ' | '
    [pscustomobject][ordered]@{
        key = $setting.key
        label = $setting.label
        jueony_file = $setting.file
        jueony_default = $setting.default
        jueony_lifetime = $setting.lifetime
        hangul_status = $setting.hangul.status
        hangul_documented_lifetime = $setting.hangul.lifetime
        hangul_source = $setting.hangul.source
        procedure = $procedure
        hangul_build = $hangulVersion
        hangul_default_observed = ''
        hangul_lifetime_observed = ''
        observed_at = ''
        evidence_file = ''
        notes = ''
    }
}
$rows | Export-Csv -LiteralPath $Sheet -Encoding utf8 -NoTypeInformation
$rows | Select-Object key, jueony_default, jueony_lifetime, hangul_status | Format-Table -AutoSize
Write-Output "Sheet: $Sheet"
Write-Output "Fill hangul_default_observed, hangul_lifetime_observed ($($lifetimes -join '/')), observed_at and evidence_file in Hangul 2024 with a synthetic document, then run -Compare on the filled copy."
