# NR-16 작업 01 일반 첫 저장의 Windows 경계

제품 기준은 `7ef12e8a6eeaa525d58a423970fdb0e6e5d80d36`이다. 시험 변경 `65539c59cd1c741828c6a41eef9e11ce065ab43f`은 파일 선택이 돌려주는 경로 또는 취소만 주입한다. Windows 창의 `FileCommand::Save`는 활성 업무의 초기 범위를 만들고, 선택 경로가 돌아오면 기존 업무 활성화 및 저장 경로 가드와 문서 탭·개정 확인을 거쳐 기존 세션의 저장을 호출한다. 시험은 같은 탭에서 취소 후 파일 부재·개정 보존을 확인하고, 승인 후에는 파일을 재열어 한글 본문을 대조한다.

Windows GNU 단일 잡에서 기존 `package-27e4b1bc`의 공식 준비 엔진과 릴리스 대상 디렉터리를 사용했다. 엔진 ID는 `2d33cc40da36477e`, 준비 매니페스트 SHA-256은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`다. 작업 08의 레지스트리를 전용 Cargo 홈에 복사하고 Gitoxide 계열 아카이브 43개를 잠금 파일과 대조했다. 원시 자료와 실행 스크립트는 이 작업트리의 `build/rhwp-wrap/validation-7ef12e8a-first-save`에 있다.

첫 빌드 소스에 적용한 변경 경로 586개의 Git 블롭을 시험 커밋과 모두 대조했다. 실행 명령은 `cargo test --release --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests --no-run --offline --locked --jobs 1 --target x86_64-pc-windows-gnu`이며, 이후 같은 EXE를 표적마다 `--exact --include-ignored --nocapture --test-threads=1`로 호출한다. 첫 빌드는 시험 클로저 취소 인자에서 E0282로 종료했다. `72d959f717d68e8a48358443334abc87bd88ae98`에서 `bool` 타입을 명시했으며, 첫 로그는 `build-initial-e0282.log`에 보존했다.

보정 후 재빌드 대기 중 다른 릴리스 컴파일이 계속 실행됐으며, 마지막 샘플의 가용 메모리는 1,614,616KiB였다. 대기 프로세스는 종료 코드 2로 끝났다. 보정 버전의 빌드·양형식 명령·재열기 검사는 아직 미실행이다. 대기와 메모리 원본은 `queue.log`에 있다.

`9ed0edd7`의 창 통합 시험은 격리 Shell에서 초기 폴더 콜백을 받지 못했다. 같은 기준에서 독립 API Shell 표적은 두 형식의 초기 폴더·취소 및 경로 선택을 통과했다. 원래 창 실패 기록과 당시 하니스 지문은 `validation-9ed0edd7`에 있다. 그 하니스 경로는 앞선 재시험에서 후보 EXE로 교체됐으며, 현 시점에 남은 후보는 빌드 전 별도 사본으로 지문을 대조했다. 이번 주입 시험의 검증 범위는 편집기 명령부터 저장·재열기까지다. 창에서 실제 Shell 처음 열기와 콜백은 별도 검수가 필요하다.
