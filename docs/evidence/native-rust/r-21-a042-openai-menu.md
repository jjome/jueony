# NR-13·21 A042 구역 기본 탭 제안 메뉴

기준 `9680bcf6955b762907f22df6515585ff404b41ae`. 기존 ID 139개를 대조했고 신규 ID는 `1659` 하나다. 수동 구역 기본 탭과 공용 명령 `1653–1658`, `1702`, `1801–1802`를 보존했다.

현재 일반 본문에 캐럿을 둔 파일 연결 문서에서 사용자가 구역과 간격을 확인한다. 앱이 탭·편집기·리비전·구역·원래값·목표값 및 원본 지문을 보유한다. N045 및 사용자 전송 동의 이후 고정 문자열과 단건 슬롯 0의 도구 스키마만 보낸다. 응답은 추가 좌표·간격 및 중복이 없는 슬롯 0이어야 한다. 별도 편집 승인 이후 기존 포트로 같은 형식 사본 사전 검증과 단일 적용을 수행한다.

공식 준비 엔진 `2d33cc40da36477e`의 256개 패치와 소스 파일 2,117개를 기존 준비본과 대조했다. Windows GNU 오프라인 `cargo check --release --locked --offline --bin jueony-editor-native --test native_r10_context_boundary` 통과. 명령은 `--manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu`를 사용한다. 로그는 작업트리의 `build/rhwp-wrap/a042-ai`에 있다.

Win32 재현은 같은 타깃을 `cargo test --release --locked --offline --config profile.release.opt-level=0 --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native --no-run`으로 링크한다. 테스트 플래그와 최적화 설정은 표적 실행에만 사용했다. 실행 파일에서 `native_openai_a042_section_tabs_menu`, `native_section_default_tab_dialog_preserves_selection_and_neighbor`, `win32_menu_ids_match_only_genuine_menu_commands`를 각각 `--include-ignored --nocapture --test-threads=1`로 실행한다. 실제 외부 키·모델·운영 문서는 범위 밖이다.

Win32 표적 4/4 통과. A042에서 HWP·HWPX 모두 기관 정책·전송 취소·별도 편집 취소, 위조·중복 응답, 탭·구역·리비전·원본 교체 거절, 사본 재열기, 명시 문단 탭·이웃 구역·원본 바이트 보존과 단일 Undo를 확인했다. 수동 A042, A025 메뉴, 메뉴 ID 검사도 통과했다. Win32 실행 파일 SHA-256은 `fd472fc14dae8e9ac0513fd729bc239cb2f152b516c528f04ce7a8807e7a8c33`이다. 동일 타깃과 최적화 설정으로 기능 플래그 없이 `cargo test --test native_r10_context_boundary -- --test-threads=1`을 실행해 R10 54/54가 통과했다.
