# NR-16 작업 01 일반 첫 저장의 Windows 경계

제품 기준은 `7ef12e8a6eeaa525d58a423970fdb0e6e5d80d36`이다. 시험 변경 `65539c59cd1c741828c6a41eef9e11ce065ab43f`은 파일 선택이 돌려주는 경로 또는 취소만 주입한다. Windows 창의 `FileCommand::Save`는 활성 업무의 초기 범위를 만들고, 선택 경로가 돌아오면 기존 업무 활성화 및 저장 경로 가드와 문서 탭·개정 확인을 거쳐 기존 세션의 저장을 호출한다. 시험은 같은 탭에서 취소 후 파일 부재·개정 보존을 확인하고, 승인 후에는 파일을 재열어 한글 본문을 대조한다.

Windows GNU 단일 잡에서 기존 `package-27e4b1bc`의 공식 준비 엔진과 릴리스 대상 디렉터리를 사용했다. 엔진 ID는 `2d33cc40da36477e`, 준비 매니페스트 SHA-256은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`다. 작업 08의 레지스트리를 전용 Cargo 홈에 복사하고 Gitoxide 계열 아카이브 43개를 잠금 파일과 대조했다. 원시 자료와 실행 스크립트는 이 작업트리의 `build/rhwp-wrap/validation-7ef12e8a-first-save`에 있다.

첫 빌드 소스에 적용한 변경 경로 586개의 Git 블롭을 시험 커밋과 모두 대조했다. 실행 명령은 `cargo test --release --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests --no-run --offline --locked --jobs 1 --target x86_64-pc-windows-gnu`이며, 이후 같은 EXE를 표적마다 `--exact --include-ignored --nocapture --test-threads=1`로 호출한다. 첫 빌드는 시험 클로저 취소 인자에서 E0282로 종료했다. `72d959f717d68e8a48358443334abc87bd88ae98`에서 `bool` 타입을 명시했으며, 첫 로그는 `build-initial-e0282.log`에 보존했다.

첫 재빌드 대기는 다른 컴파일과 가용 메모리 1,614,616KiB에서 종료 코드 2로 끝났다. 다음 순번에서 메모리 5,534,568KiB를 확인하고 보정본의 변경 경로 586개를 재대조했다. 빌드 가드가 의존 크레이트 재컴파일을 차단한 상태에서 시험 앱만 링크했다. `build.log`에는 컴파일 대상 한 개, 6분 18초 및 종료 코드 0이 기록됐다. 하니스 `jueony_editor_native-558657f5f2533bd5.exe`의 SHA-256은 `1008ac4a2b8d674ad593e7c4debf0190112569fde3db3f1268900c9e7f30fe30`이다.

- `native_first_general_save_uses_active_workspace_root_and_cancel_preserves_tab` 종료 0. 격리 데스크톱 자식에서 HWP·HWPX 각각 취소 시 무출력·탭·개정을 확인하고, 승인 후 첫 저장 파일을 재열어 한글 본문을 대조했다. 부모와 자식이 같은 표적의 결과를 각각 기록했다.
- `first_workspace_save_rejects_changed_work_and_moved_root_before_write` 종료 0. 업무 전환 및 루트 이동 뒤 쓰기 콜백 미호출을 확인했다.

두 독립 표적의 종료 코드는 `test-exits.log`에 있다. 이전 `validation-9ed0edd7` 근거 파일 20개의 해시가 모두 그대로였다.

`9ed0edd7`의 창 통합 시험은 격리 Shell에서 초기 폴더 콜백을 받지 못했다. 같은 기준에서 독립 API Shell 표적은 두 형식의 초기 폴더·취소 및 경로 선택을 통과했다. 원래 창 실패 기록과 당시 하니스 지문은 `validation-9ed0edd7`에 있다. 그 하니스 경로는 앞선 재시험에서 후보 EXE로 교체됐으며, 현 시점에 남은 후보는 빌드 전 별도 사본으로 지문을 대조했다. 이번 주입 시험의 검증 범위는 편집기 명령부터 저장·재열기까지다. 창에서 실제 Shell 처음 열기와 콜백은 별도 검수가 필요하다.
