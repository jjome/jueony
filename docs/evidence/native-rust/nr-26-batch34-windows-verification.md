# NR-26 34차 Windows 통합 검수

기준 local main `f0ac24292`. Excel→예산 셀 `78909cf57 9079ae4ff`, R04 PNG `d86c9416a 4466b9737`, R14 `78d078a39`, R12 `086fa4bc9 d61b063ee 3f632fe1c fe6fec5de 9ed7e2731 96849e441 8ce0ea803`를 적용했다. Excel C2 의존은 기준에 이미 포함됐다. 고정 소스 `5f7d057ea574912b06e592977c56856e6bf2621f`, 트리 `82ec24feb2dc61185e0a57d03d64d7cabb96492f`, 아카이브 SHA-256 `3ffccfb149974450944c90d2bdda08ae4080a2c92d920c494bfb2cdd160a6c53`.

공식 257 엔진 `ccf528d99a449241`, 준비 매니페스트 SHA-256 `51a72caca05a4f5c6cc8eb43a2b6fb249e511aba24df3d6eb08b49efb11f0390`. 메뉴 enum 자동 증가 포함 295개 중복 0, 1853은 ModelSimpleCellTextWithExcel이다. 공식 105823e5 ZIP과 영수증은 이전 결과와 함께 1436개 보존 목록에 넣었다. ZIP SHA-256 `d77abd9048d39efe46e035adc57545f73f49930890ca939c0d30d6a671eb871d`, 영수증 `82de5f06d336d8df1e50b86df4fd426fa6321cd1dbf3b6a3786913ee9034965d`.

`build/nr26/batch34/run-core.ps1 -IsolatedSlotConfirmed`를 통해 Windows GNU `--release --locked --offline --jobs 1` 일반·격리 타입 끝까지 종료 0. 격리 타입과 앱 링크는 `native-isolated-desktop-tests,model-loopback-tests`를 함께 설정했다. 정규 앱 패키지 링크나 사용자 설치 없이 합성 폐기 프로필과 localhost 모델 대조만 사용했다. 외부 `native_inline_picture`와 `native_workspace_import`는 소스가 `cfg(windows)`이며 별도 기본 feature 실행으로 준비했다. `native_inline_picture_highlight_restores_only_exact_saved_files`는 앱에 등록되어 있고, 외부 PNG의 대응 표적은 `stored_picture_selection_requires_the_exact_file_workspace_and_owner`다.

## 실제 검사 결과

격리 앱 단일 링크 종료 0. 앱 `--list`에서 이름을 확정하고 `--exact --include-ignored --test-threads=1 --nocapture`로 폐기 프로필마다 한 건씩 확인했다. Win32 8건 중 7건이 통과했다. 외부 파일 2건은 별도 기본 feature 빌드·등록·실행이 모두 종료 0이었다.

| 표적 | 결과 |
| --- | --- |
| Excel C2 예산 셀 적용, Excel 인용 대조, A032 대조 | 3/3 통과 |
| AI 승인 뒤 명명 이력 비교와 예산 셀 이동 | 양형식 통과 |
| PNG 정확 저장 파일 선택 및 마지막 명시 소유자 재열기 | 앱 2/2 통과 |
| R12 종료 취소 뒤 채팅 포커스 복원 | 통과 |
| R12 잠긴 파일 저장 실패 뒤 채팅 포커스 복원 | 실패 |
| PNG façade 정확 파일·업무·소유자 파일 시험 | 통과 |
| R14 혼합 레거시 반입·선택 재시작·자격증명 격리 | 통과 |

R12는 HWP 미저장 시료, 읽기 가능 및 delete 공유 거절, `WM_CLOSE` 전송, HWND가 소유한 저장 확인창 식별까지 도달했다. 이후 `WM_CLOSE`가 15초 안에 반환되지 않아 격리 자식 124, 표적 101이었다. 파일 오류창, 포커스 복원 및 HWPX는 미검증이다. 33차의 90초 결과와 별도 로그다. 숫자 원본, 외부 모델 및 운영 사용자 환경은 이 검사에 사용하지 않았다.

앱 및 파일 시험 뒤 기존 1436개 경로와 SHA-256을 각각 전후 대조해 차이 0이었다. 아래 경로는 `build/nr26/batch34` 기준이다.

| 산출물 | SHA-256 |
| --- | --- |
| isolated-app-tests.exe | 7c5457712095c5459a551a160dfe62038e78713d648ad75c671fc6d6d80602bb |
| optional-inline-picture.exe | fffd550a472740a0014d0135f1652d9fa5ec7e64db23dac80ba2b29e86fee1d5 |
| optional-workspace-import.exe | d793efa61d04b6842245a9acb28b78b5ab74401a2fe631c698f05d5005667336 |
| approved-hwnd/r12_failed_save_on_window_close_restores_chat_focus_with_parked_dirty_tab.stderr.log | 94ef533ed42b5c9b1287a94aa20ce2c1780fa4c52dd9c93d938b742cb5d1e054 |
| stored_picture_selection_requires_the_exact_file_workspace_and_owner.log | 84694c8739bccbc569a9b59f135800d2f24f65d90e173fae36245cf1d2e17253 |
| mixed_legacy_imports_preserve_workspace_and_document_selection_after_restart.log | 6a89788fa3f99850ef29d5053550c32ba61b6c28be1864c776ab2b6fc579be1e |
