# NR-26 28차 Windows 통합 검수 준비

로컬 main c12e60998c3ada7d1bb25b7a4294e7c9279cb479에 R03 faf5943aad68397ac097b824492b36b028f89498을 충돌 없이 적용했다. 고정 후보 cb29d1b2db655d0628d1b85bd91b616c5bbdc8e3, 트리 43dff4058cb6433de8fd13b47ef0eb667e710168. git diff --check 통과. #11 AI 이력과 #05 각주 후보는 다음 순번 결정 대기다.

공식 257패치 ccf528d99a449241과 준비 매니페스트 SHA-256 51a72caca05a4f5c6cc8eb43a2b6fb249e511aba24df3d6eb08b49efb11f0390을 확인했다. 27차 대비 공식 패치·Prepare 스크립트·앱 Cargo.lock이 같다. 메뉴 ID 294개 중복 0. 27차 보존 영수증 709개를 재대조하고 EXE·실행 로그·시료를 포함한 762개를 새 지문 목록에 기록했다. 새 합성 시료 4개도 기존 SHA-256과 일치하며 읽기 전용이다.

| build/nr26/batch28 입력 | SHA-256 |
| --- | --- |
| product.tar | 324df21130826d17a18cb75bacf1edad3dbb1fa9af0a02242c3ed2cb4b67678c |
| preserved-before.json | 7b5246563da32678316e2af555e6dd1ec220d5e34c9192e876a445f25b0c665d |
| fixture-before.json | 552aab6577433e7a1a21722db49f1886b5cf78d7d0dfcebe0b258a5c6e7d6b73 |
| run-core.ps1 | aa48adcf2b28446b02c65c256e468eacfe5f0be565883824943469b9cf529c5f |
| run-hwnd.ps1 | f8a0e7b571cd5baa8cd22f9ced2083c0d5b81a38619931872ba914b5a62a43bc |

소스에서 확인한 표적은 closing_window_retires_its_request_before_owner_drop, failed_first_frame_allows_startup_retry_with_the_same_profile, partial_window_startup_releases_owned_menu_without_posting_quit, n032_regular_menu_reads_and_replans_without_document_edits다. 새 R03은 HWND 파괴 시 합성 요청·타이머 정리, 기존 두 시작 시험은 첫 프레임 실패 뒤 재시도와 소유 메뉴 해제를 확인한다. N032는 기존 지연 합성 응답과 업무 왕복 거절을 포함한다.

기존 오프라인 Windows GNU release 일반·격리 cargo check --locked --offline --jobs 1과 동일 257 그래프의 단일 저메모리 앱 링크를 준비했다. 실행 시 --list로 정확한 모듈 경로를 확정해 각 별도 폐기 프로세스에서 1개씩 실행한다. 두 PowerShell 구문 검사는 통과했다. 이 준비 시점에서 타입·링크·실제 등록 및 HWND는 미실행이다.

## 배율 표적 포함 최종 결과

기존 cb29d1b2 후보의 링크가 시작되기 전 전용 Cargo 타입 프로세스만 중단했다. 이전 정규 타입의 종료 -1은 이 중단이며 제품 오류로 집계하지 않는다. 이전 격리 타입은 종료 0. 기존 경로를 복원하고 aa949a8e6f1d2e96e7511259a4f6cf093291153b를 추가한 f3e836f2670be236bd3d7c30e2df5349d7f3fc09에서 격리 타입 검사가 model_job.rs:753:46 E0308로 실패했다. 합성 shutdown probe의 Text(String)이 기존 GenerationOutcome 형식과 어긋났다. 실패 로그 SHA-256 3d0a8104489c8430f4b73b4620785aa978d61d7e404ac283c0329446b3aed947. 해당 후보는 링크하지 않았다.

시험 전용 작업자가 합성 InvalidResponse를 반환하도록 한 줄만 고친 최종 소스 5ff80cbbf1a3ee14166c192d397bde41cd7954fa, 트리 5aaff541e5040e2cf3b185e9fd4ed9c55eae9c0d에서 공식 257 일반·격리 타입, 잠긴 오프라인 단일 앱 링크, --list가 모두 종료 0이었다. 링크 시작 가용 물리 4,258,353,152바이트, 커밋 여유 32,681,209,856바이트, 경합 컴파일러 0. 등록 851개 중 정확 HWND 5개를 독립 합성 폐기 프로세스에서 각 1개씩 실행했다.

| 정확 표적 | 실제 결과 |
| --- | --- |
| closing_window_retires_its_request_before_owner_drop | 통과 |
| failed_first_frame_allows_startup_retry_with_the_same_profile | 통과 |
| partial_window_startup_releases_owned_menu_without_posting_quit | 통과 |
| n032_regular_menu_reads_and_replans_without_document_edits | 통과 |
| s014_s015_native_zoom_limits_and_corrupt_document_view | 실패 101 |

R03은 타이머를 등록한 합성 요청이 있는 HWND를 닫아 창 파괴, 취소 토큰, 빈 요청 슬롯, 이전 요청 완료 불가와 새 창의 정상 생성 및 이전 요청 결과 무시를 확인했다. WM_NCDESTROY의 해당 요청 ID KillTimer 호출도 소스로 대조했다. 별도의 타이머 큐 계측은 하지 않았다. N032는 HWP/HWPX의 stale-workspace verified를 포함했다. 배율의 최초 실패는 window_tabs_test.rs:1964:13의 Ctrl+1 직후 상태가 ActualSize 대신 FitPage였다는 단언이다. 15–300% 한계와 손상 복귀에는 도달하지 않았다. 전체 4/5, 미등록·시간 초과 0.

| build/nr26/batch28-final 산출물 | SHA-256 |
| --- | --- |
| product.tar | cf7b019736c33aa30ad6f66c605d403dbe2feb22e13c9cf6abd9781927216e8b |
| isolated-app-tests.exe | 349191098bf946b528bbcf9106f91bebb15abacc7f761f495bc6c852c7e7f084 |
| type-regular.log | a267ee3630a5d7706a4bbc423f638968cee55322d80950553c6fcd81debd9da6 |
| type-isolated.log | 4da38a220e3e654ab6f0d6214623c87ae9df649cd0b4fd663ff985af4510bacd |
| cargo-test.jsonl | ce32631df70197a4d095d857266e6a3e944a74f9f40eccef76f49d103535127a |
| hwnd-driver.log | e27d96f3634a76026740b8505876f20374aca870f77adddcf5e426ab2b56baa6 |
| 배율 표적 stderr | b7e80433dd94a6c61a0e9c87ed5da29472f8e10a9010c7544990142e87540c0c |
| preserved-before / after.json | 1701b4995defaf9d0fbbc701dda86221462723ce94f63825414eb0606ff5800d |
| fixture-before / after.json | 46f147400ceafed89e6b27a56106444c2cb7d5acffa46980c3a47933f127e6dc |

준비 영수증 762개 및 두 이전 후보 기록을 포함한 793개와 합성 시료 네 파일의 실행 전후 SHA-256이 일치했다. #11 AI 이력, #05 각주, 정규 설치, 한글 2024, 실계정·외부 모델 및 물리 장치는 미실행이다.
