# NR-21/NR-24 XLSX 인용으로 선택 본문 바꾸기

기준은 로컬 main `beaf970296edda94f052271f17cb963eb040cc54`이다. 기존 메뉴 1677에서 연결된 XLSX의 검색 결과를 고르면 시트와 셀을 고정하고 그 한 셀의 값 전체를 기존 전송 검토에 표시한다. 승인된 값과 시트·셀만 인용 데이터로 전달한다. 검색어에 맞은 일부 문자열과 다른 셀은 전송 대상에 포함하지 않는다. 일반 읽기 전용 메뉴의 검색 결과와 전송 규칙은 기존대로 유지된다.

기존 공용 `WindowAgentReview`가 인용 증명을 소유한다. 제안 비교와 실제 적용에서 등록/폴더 연결과 업무·채팅 상태, 정확한 셀 좌표, 원본 파일 식별자 및 SHA-256을 확인한다. 일반 모델 확인에서 앱이 직접 저장한 개정만 인계받는다. 적용 중에는 원본과 업무 개정의 가드를 유지한다. 공용 승인 경로가 대상 탭·선택·문서 개정, 동일 형식 사본, 편집 전후 이력 및 단일 Undo를 처리한다. 시험 전용 별도 편집 도메인을 제거했다.

## 재현

Windows의 기존 오프라인 Rust 캐시를 사용했다. 이 작업트리의 무시 경로 `build/nr21-citation-approval`에서 `excel-bin-metadata.ps1`로 일반 앱 진입점의 rustc 메타데이터 검사를 실행했다. 앱은 일반 cfg로 검사하고 라이브러리는 루프백 시험과 공유하는 로컬 RLIB를 사용했다.

`excel-r10.ps1`로 시험 바이너리를 준비하고 `excel-citation-r10.exe --exact approved_excel_citation_edit_records_git_only_on_apply --nocapture --test-threads=1` 및 `--exact approved_citation_body_edit_rejects_stale_source_before_mutating --nocapture --test-threads=1`를 실행했다. 기준의 앱 전용 문단 탭 테스트가 R10 스텁에 없는 모듈을 요구하므로 준비용 R10 미러의 해당 테스트만 비활성화했다. 제품 소스와 제출한 시험 소스에는 그 보정이 없다.

XLSX 표적은 HWP/HWPX 각각 취소, 동일 바이트 교체, 동일 파일의 SHA-256 변경, 폴더 해제, 직접 등록 해제, 정상 승인, 직접 등록 정상 승인을 통과했다. 실패한 적용은 기준 Git 사건 하나와 원문을 보존하고 Undo를 생성하지 않았다. 정상 경로에서 실제 Git 저장소의 AI 전후 바이트를 편집기의 동일 형식 인코딩과 비교했다. 별도 일반 저장의 새 Git 사건은 디스크 바이트와 같았고 AI 전 상태를 포함하지 않았다. 한 번의 Undo로 원래 본문을 복구했다. 기존 HWP/HWPX 인용 승인 표적은 각 형식 8건을 통과했다. 원시 로그는 각각 `excel-r10-final.log`, `excel-r10-native-final.log`다.

`excel-win32.ps1`은 기존 캐시를 사용해 별도 Win32 데스크톱의 시험 앱을 준비하고 아래 표적을 실행한다. 같은 EXE의 기존 HWP/HWPX 인용 메뉴 회귀에는 마지막 시험 이름을 `native_openai_citation_rewrite_menu`로 바꾼다. 두 실행은 각각 폐기 프로필과 루프백 WinHTTP를 사용했다.

```powershell
.\excel-citation-app-test.exe --exact window::window_model_agent_test::window_citation_rewrite_test::native_openai_excel_citation_rewrite_menu --include-ignored --nocapture --test-threads=1
```

XLSX 메뉴 표적은 대상 형식마다 요청 취소, 전송 취소, 별도 편집 승인 취소, 승인 후 동일 바이트 원본 교체, 승인 후 폴더 연결 해제, 정상 적용을 통과했다. 루프백에서 인용 배열 하나, `현행!B1`, 값 `48000.00`을 확인했다. 부정 사례에서 대상 파일·개정과 Git 사건을 그대로 유지했다. 정상에서 AI 전후 기록 재열기, 별도 일반 저장 사건과 디스크 바이트의 일치 및 한 번의 Undo를 확인했다. 기존 HWP/HWPX 출처 메뉴 표적도 두 형식에서 각각 5건 통과했다.

| 파일 | SHA-256 |
| --- | --- |
| `excel-citation-app-test.exe` | `FB1162B51A3CC31B264C7D814701567881593E67BDAF2AFA3E35DD9669153B27` |
| `win32-excel-citation.log` | `72BE0ED7B27B38C0A0B5ED0FD38AC035A401A6670EFE3800D0EE14C0C18B4949` |
| `win32-native-regression.log` | `75EA062B1A8D2AD09FB40279DBC536481CEC5172877CB71933F3A3E7A2BE4CF5` |
| `excel-r10-final.log` | `3784F3E71F993609FFEE71C464B6543A118ACA8195BC9470F3C15675DA6DBACC` |
| `excel-r10-native-final.log` | `8D1F294AC203C9D07D79B6FC43CA8E34A1823C0F3AB9CFA9482FA1AAD306FFAE` |

직접 등록한 XLSX의 적용·해제 검증은 R10 포트에서 수행했다. Win32 루프백은 연결 폴더 경로를 사용했다. 운영 계정, 실사용 프로필, 외부 네트워크와 릴리스 패키징은 검증 범위 밖이다.

## 연결 XLSX의 C2 승인과 업무 왕복

기준 `57d1b548fd5c08208ad7d02de56b01f710daa942`. 본문 1677은 `ExcelReference::capture_review` → `consume_approval` → `CitationEditProof::hold`를 사용한다. 후자의 가드는 정확한 원본 핸들과 업무 개정을 적용까지 확인한다. 1811 `ModelSimpleCellText`는 선택한 문서 셀 값과 셀 편집 승인만 사용한다. 연결 XLSX 인용 패킷이나 `CitationEditProof`를 1811에 넘기는 연결은 현재 없다. 32차 #11의 메뉴와 전송 범위에는 변경이 없다.

폴더로 연결한 XLSX의 승인 소비는 현재 업무·채팅 ID와 원본 파일 식별·내용 지문을 검사했지만, 승인 뒤 업무 A→B→A로 왕복하면 이전 토큰으로 패킷을 만들 수 있었다. 좁은 변경으로 검토 시의 업무 저장 개정을 토큰에 보관하고 소비 시 셀·원본 검증 전후에 다시 검사한다. 동일 업무의 정상 새 승인은 `현행!C2` 값 한 개만 내보내며, 업무 왕복 뒤 이전 승인은 `WrongChat`, 동일 바이트의 새 원본은 `SourceChanged`로 거절한다.

고정 257패치 Windows 캐시의 공개 포트로 기존 결함을 재현했다. 합성 C2의 승인 토큰 두 개 중 다른 업무에서 소비한 것은 거절됐고, 원래 업무로 돌아간 뒤 두 번째 토큰은 기존 코드에서 승인 패킷으로 소비됐다. 이 결함을 확인하는 하니스 표적 1건은 0.07초에 통과했다. 비교한 `7942101f`와 기준의 XLSX·업무 저장·패킷 소스가 일치했다. 링크한 제품 RLIB SHA-256 `ff9d732d86edd4a85578c2888660587347285e0da0d74b62f9ca47cae37432d4`, 로그 SHA-256 `3293fb004c39f7057260268545a83ca2bd05a9c71b0802883ce1469488091e82`다. 작업트리의 `build/rhwp-wrap/excel-c2-57d1b548/run-baseline.ps1`와 `baseline.log`에 기록했다.

변경된 소스 SHA-256은 `temporary_excel_reference.rs` `05698a119ef3fa461de09d072f5c015be2b6553c9a947b4f7c4b69de1d1b411a`, `excel_reference_data_tests.rs` `662a44216fd2cbec923965cf1042419c771ff358e3bd2368a13af1e77ee4b350`이다. 새 단위 회귀는 업무 전환·왕복·원본 교체의 거절과 새 C2 승인의 정확한 JSON을 검사한다. 변경 후 실행 및 셀 UI에서의 별도 인용 연결은 검증 대기다.

```powershell
cargo test --offline --locked --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --lib linked_excel_c2_approval_is_scoped_to_the_workspace_generation
```

### 33차 Windows 실행 순서

각 실행 파일에서 `--exact <이름> --nocapture --test-threads=1`을 사용한다. Win32의 두 행에만 `--include-ignored`를 추가한다.

| 실행 파일 | 정확 표적 | 기본 ignored |
| --- | --- | --- |
| `--lib` | `model_runtime::reference_data::excel_tests::linked_excel_c2_approval_is_scoped_to_the_workspace_generation` | 아니오 |
| `--lib` | `model_runtime::reference_data::excel_tests::registered_excel_reference_preserves_selected_cell_and_rejects_old_approval` | 아니오 |
| `--lib` | `model_runtime::reference_data::excel_tests::excel_reference_reads_exact_sheets_and_approves_only_one_stored_cell_value` | 아니오 |
| `--test native_r10_context_boundary` | `approved_excel_citation_edit_records_git_only_on_apply` | 아니오 |
| `--test native_r10_context_boundary` | `approved_citation_body_edit_rejects_stale_source_before_mutating` | 아니오 |
| 격리 앱 | `window::window_model_agent_test::window_citation_rewrite_test::native_openai_excel_citation_rewrite_menu` | 예 |
| 격리 앱 | `window::window_model_agent_test::window_citation_rewrite_test::native_openai_citation_rewrite_menu` | 예 |

새 표적은 저장소의 `tests/support/excel_fixture.rs`에서 `ranked_fixture("이전")`으로 합성 XLSX를 생성한다. fixture 소스 SHA-256 `d4c959db1b980da441e200f6bb7da0a0e865a416606c266b6118c728aeb6b67e`이며 대상은 `현행!C2`다. 선택 셀 메뉴와 Excel 인용 결합은 별도 범위다.

후속 확인에서 후보 `b61ded9b799817453068511c346ba61fbced505a`의 Windows GNU 라이브러리 시험 소스를 공식 257패치의 기존 오프라인 캐시로 `rustc --test --emit=metadata` 검사했다. 종료 0, 경고 6건이었다. `build/rhwp-wrap/excel-c2-57d1b548/check.ps1`과 `typecheck.log`에 재현과 로그가 있다. 새 링크 없이 타입만 확인했으며 수정 후 런타임은 위 33차 큐에 남는다.
