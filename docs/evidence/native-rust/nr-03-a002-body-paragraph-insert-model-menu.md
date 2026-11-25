# NR-03 A002 Win32 본문 여러 문단 삽입 제안

최초 기준은 로컬 `70f4c73f499842b3462e7d1936c6d77f0884ffa4`다. A001 합류 뒤 `36a8907b391a4d7d53bd67341fdc45fbf83b2da1`에 A002 변경만 충돌 없이 이식했고, 실행 검증은 이식 소스 `79b73c721fdd7ac66701400b329dddb4374f2a50`에서 수행했다. 기준의 A002 내부 승인 포트와 공식 엔진 `2d33cc40da36477e`의 256개 패치를 사용했다. 패치 SHA-256을 모두 대조했다.

기존 AI 메뉴의 명령 `1664`가 본문 한 캐럿을 고정하고 로컬 여러 줄 입력을 연다. N045 승인 이후에는 고정 지시와 `insert_body_paragraphs` 도구의 슬롯 0 스키마를 보낸다. 본문, 사용자가 입력한 문구, 위치와 리비전은 앱에 남는다. 모델 제안은 별도 편집 승인에 전달한다. 응답과 편집 승인 소비에서 활성 탭, 현재 편집기·리비전·캐럿과 파일 원본을 다시 검증하며, 승인된 편집은 기존 같은 형식 사본 검증과 한 번의 PasteBody를 재사용한다.

Windows GNU에서 기존 오프라인 캐시와 합성 문서·키·정책·격리 프로필을 사용했다. 표적은 실제 Win32 메뉴의 WM_COMMAND, 입력·전송·적용 모달, 로컬 WinHTTP, 전달받은 적용 메시지의 단회 소비를 사용한다. 두 형식에서 입력 취소, 전송 취소, 적용 취소, 슬롯 1, 다른 탭, 승인 뒤 리비전 변경, 2문단·3문단 성공과 서식·같은 형식 재열기·Undo·파일 원본을 검사한다.

```powershell
cargo metadata --offline --locked --no-deps --format-version 1 --manifest-path apps/editor-native/Cargo.toml
cargo check --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/a002-model-target --bin jueony-editor-native --test native_r10_context_boundary
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/a002-model-target --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native -- native_openai_a002_body_paragraph_insert_menu --include-ignored --nocapture --test-threads=1
```

Win32 A002 표적 1건 통과. HWP와 HWPX에서 각각 8개 시나리오를 완료했다. 같은 테스트 바이너리에서 기존 A001 Win32 표적 1건 및 정규 메뉴 ID roundtrip 1건도 통과했다. A001 `1663`을 포함한 기존 명령 ID 222개를 대조했고 새 `1664`의 고유성을 확인했다. 첫 A002 실행에서는 고정 지시에도 들어 있는 단어를 비공개 원문의 표지로 사용한 단언이 실패했다. 실제 원문 조각과 입력 문구를 검사하도록 보완한 뒤 통과했다.

오프라인 메타데이터와 일반 바이너리·R10 타입 검사도 종료 코드 0으로 완료했다. Win32 A002 로그 SHA-256은 68ad9d5f22ddb318a0c0b49b1194c9d77c80b4aac5721eae05ce05a72092ae9a 이다.

실행 로그는 `build/rhwp-wrap/a002-model-*.log`에 있다. 정상 제품 공급자, 전체 테스트와 릴리스 빌드는 범위 밖이다.
