# Windows 후속 통합 · fe749bd6

`fe749bd6`에 02의 Win32 고정 후보 `c2fd60f1`를 병합했다. 최종 시험 소스는 `1667e4ebfd36cbb6f22154560cbc8a890f2dfdc1`, 제품 변경의 끝은 `fb95dac9e656be1d0279fc2220082dd6eeb04715`다.

| 범위 | 입력 | 적용 |
| --- | --- | --- |
| 내부 주 셀 분할·저장 확인·글상자 복구 | `c2fd60f1` | `b4357179` |
| A020 출시 책갈피 삭제 | `73688957` | `be6f736c` |
| G104 복구 폐기 잠금·권한 | `c5bb5d06` | `fb95dac9` |
| ASCII/Unicode 파일 경로 검사 | 이 후보의 저장 회귀 | `1667e4eb` |
| N046 문단 방향 | 기준에 포함된 `9c0e9f39` | 래퍼 재검증 |

기존 G091 글상자 복구 시험과 G104 폐기 실패·재시도 시험을 함께 유지했다. 앞선 스키마 1 원시 봉투 호환과 스키마 2 글상자 선택 검사는 저장소 도메인에서 실행한다. A018 추가 1599, A019 이름 변경 1610 및 A020 출시 삭제 1611을 구분한다. 병합 주 셀 분할은 합성 내부 승인 포트로 유지한다.

## Windows 표적 결과

격리 앱 표적 **19건 통과**. HWP·HWPX 글상자 초안 선택과 재시작, 복구 폐기 시 실제 Windows 공유 위반 32와 접근 거부 5를 두 형식에서 확인했다. 폐기에 실패해도 두 탭·dirty·선택·Undo·원본·스냅샷을 유지했고, 잠금 및 임시 ACL을 해제한 뒤 정상 폐기됐다.

A018·A019·A020 출시 메뉴와 기존 내부 삭제, N045 합성 승인·거절, 양형식 사본·Undo와 기존 내부 주 셀 분할, 혼합 자료, 저장 메뉴, 쪽 삭제와 선택 회귀가 통과했다. N046 문단 방향 래퍼 1건과 독립 레거시 저장 모듈 16건도 통과했다.

저장 readback의 같은 바이트·다른 파일 ID와 실제 쓰기 공유 잠금을 HWP/HWPX 파일명으로 검사했다. ASCII 파일명과 한글·보조 평면 문자를 포함한 Unicode 파일명을 각각 사용했다. ANSI 코드 페이지의 변환 동작은 시험하지 않았다.

일반 오프라인 릴리스 빌드와 오프라인 전체 Cargo가 모두 종료 코드 0을 반환했다. 전체 Cargo는 타깃 58개에서 445건 통과, 실패 0건, 기본 설정으로 29건 제외였다. `legacy_schema_one_with_bookmarks_opens_beside_schema_two_in_both_formats`, `draft_text_box_metadata_is_bound_to_the_verified_draft_envelope`, `a_same_byte_external_replacement_requires_an_explicit_new_binding`이 각각 통과했다. 별도 격리 Win32 결과는 전체 Cargo 집계와 중복될 수 있다.

| 로컬 로그 | SHA-256 |
| --- | --- |
| `release.log` | `5101854f340b473f1fdc7dee1724116885d7867a975eb4dbc6b01dbfdd409802` |
| `cargo.log` | `a7fe96658606044d402f7f1d6aa007784f4b76c0f50f66319a0cc39c09855c4b` |
| `win32-status.log` | `c8a8bb04408a5cb9099b8e2b97e34357bfe06ed843a9c28347cbefa396ca838b` |
| `wrapper.log` | `9de3adcb199c82f66bba8367861b38e0d7156788ac4f14f25ed92830ce513aa1` |
| `storage.log` | `50be9c4eb8666d4316deb3c09e2e7e822ca8f3d438c12d04d82363348adc0ccd` |

## 재현

Windows GNU Rust 1.93.1, LLVM-MinGW 및 준비 엔진 `51a97fdb577378f1`을 사용했다. 시험 실행 파일과 로그는 `build/rhwp-wrap/integrate-0209`에 있다.

```powershell
$qa = 'build/rhwp-wrap/integrate-0209'
foreach ($filter in Get-Content "$qa/filters.txt") {
    $case = (New-Item -ItemType Directory -Force "$qa/replay/$filter").FullName
    foreach ($name in 'LOCALAPPDATA','APPDATA','USERPROFILE','TEMP','TMP') {
        $path = (New-Item -ItemType Directory -Force "$case/$name").FullName
        Set-Item "Env:$name" $path
    }
    & "$qa/editor.exe" $filter --include-ignored --test-threads=1 --nocapture
    if ($LASTEXITCODE -ne 0) { throw "$filter failed ($LASTEXITCODE)" }
}
& "$qa/wrapper.exe" hwpx_paragraph_text_direction_round_trip_and_hwp_loss_boundary --test-threads=1 --nocapture
& "$qa/legacy-storage.exe" --test-threads=1 --nocapture
$common = '--release','--locked','--offline','--jobs','2','--manifest-path','apps/editor-native/Cargo.toml','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/native-six/cargo-target'
cargo build @common --bins
cargo test @common --all-targets --no-fail-fast -- --test-threads=1
```

필터마다 새 프로세스 및 폐기 프로필을 사용했다. 혼합 자료는 `JUEONY_PDFTOTEXT`에 검증한 로컬 Poppler 경로를 사용했다. 레거시 저장 모듈은 직접 Rust 테스트로 실행했다. Tauri 전체 빌드, 실제 고객 정책·공유 서버 ACL, 운영 모델·키, 물리 입력·IME와 독립 한컴 한글은 미실행이다.
