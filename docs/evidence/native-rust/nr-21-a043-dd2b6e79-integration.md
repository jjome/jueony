# A043과 A049 Windows 합류 검증

기준 dd2b6e79be4f8e855d78541e0b787e6bb6ecafbe. 검증 소스 67fe7ec9c5c99e987bfdfad715882e062efc9c4b. 이전 A043 후보 fe2ce799의 제품 변경을 이식했다. A049의 작업·출력·승인 등록과 고정 프롬프트 계약을 모두 유지했다. 메뉴 차이는 A043 1639 추가뿐이다. A049 1798, 수동 줄 번호 1566, 선택 읽기 1700, 사용자 스타일 1637을 유지했다.

준비 엔진 14adbbf83c779371의 패치 255개 해시를 대조해 불일치 0건을 확인했다. 동일 오프라인 Windows GNU 캐시와 폐기 프로필로 다음 명령을 한 번 실행했다.

    cargo test --release --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/native-six/cargo-target --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native --no-run

build/rhwp-wrap/a043-dd2b6e79/run-targets.ps1은 위 빌드 로그의 동일 바이너리를 사용한다. 각 필터를 새 프로세스에서 --include-ignored --nocapture --test-threads=1로 실행했다.

- native_openai_a043_release_menu
- native_openai_a043_line_numbers_winhttp
- native_line_number_menu_cancels_rejects_and_saves_to_hwpx
- win32_menu_ids_match_only_genuine_menu_commands
- native_institution_policy_guards_model_menu_dispatch
- native_openai_a049_join_release_menu
- native_a049_menu_confirms_cancels_and_reopens

7개 필터 통과, 실패 0개. A043 전송·편집 승인 분리, 취소·N045·탭/리비전 변경 거절, HWPX 재열기·정확한 Undo를 확인했다. A049의 정규 OpenAI 및 수동 Win32 경로도 통과했다. 이 기준에서 일반 릴리스와 전체 Cargo를 다시 실행하지 않았다. 운영 키·외부망·실사용 데이터는 사용하지 않았다.
