# NR-03 A003 본문 범위 교체

기준 `d5d51b57af48e79d791e2d4211367c6ce59a120d`. 본문 교체의 전송 동의와 편집 검토 사이에 같은 문서가 다른 업무에서 계속 활성 상태일 수 있다. 정규 교체 메뉴가 캡처한 업무 리비전과 탭을 전송 직전, 편집 검토 전, 승인 적용 직전에 재검증한다. 편집 시 기존 선택·문서 리비전·원본 지문 및 TSF 보호도 유지한다.

Windows에서 기존 오프라인 Rlib와 Rust 1.93.1을 사용해 `pwsh -NoProfile -File build/a003-d5d51b57a/build.ps1`로 표적 테스트 바이너리를 빌드했다. 종료 코드 0. 기존 `selection_read.rs` 미사용 import 경고 1건. 빌드 로그 `build/a003-d5d51b57a/build.log` SHA-256 `fec2a858d29f4066de19eadd15352ac0b36973419416ef6062b0d3e6e0d657ce`.

`pwsh -NoProfile -File build/a003-d5d51b57a/test.ps1`에서 `harness.exe --exact window::window_model_agent_test::window_agent_a003_wire_test::native_openai_a003_variable_length_menu --nocapture --test-threads=1`을 실행했다. 종료 코드 0, 표적 1개 통과, 670개 제외. 테스트 로그 `build/a003-d5d51b57a/test.log` SHA-256 `c3745c881df152d836d0d2462c4cdb60ab52176eb8706f8141c54c6d93d9eb2d`.

- 합성 HWP·HWPX에서 형식별 10개 시나리오를 실제 Win32 메뉴와 localhost WinHTTP로 실행했다. 한글·보조 평면 문자를 포함한 정방향 축소와 역방향 확대에서 선택 바이트 경계, 전송 범위, 직접 서식과 밖의 텍스트, 같은 형식 저장·재열기, 원본 파일 바이트 및 단일 Undo를 확인했다.
- 전송 취소, 편집 취소, 서로 다른 서식 경계의 선택을 확인했다. 편집 승인 메시지를 큐에 넣은 뒤 탭, 업무, 디스크 원본을 각각 바꾸거나 합성 TSF 조합·쓰기 잠금을 활성화해 재생했다. 각 거절에서 문서 편집과 Undo 이력 추가가 없었고, 교체된 디스크 원본은 그 상태로 남았다.
- 테스트 스레드는 별도 데스크톱으로 전환했다. 프로필, 키, 문서, 모델 응답은 모두 폐기용 합성 입력이다. 실제 공급자, 설치판, 실제 IME 키 입력, 전체 테스트는 미실행이다.
