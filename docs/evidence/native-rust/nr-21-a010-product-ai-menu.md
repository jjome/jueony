# NR-21 A010 문단 스타일 생성 AI 승인

기준은 `71ab6d9a`, 고정 엔진은 `2d33cc40da36477e`(256패치)다. 정규 메뉴 1655는 활성 탭에서 현재 일반 본문 문단의 저장 스타일과 사용자가 입력한 한 줄 이름만 로컬에 묶는다. 같은 형식의 폐기용 사본을 재열어 공유 모양 ID와 기존 정의를 검증한다. N045 정책과 전송 동의에는 고정 문구를 사용한다. 지정 OpenAI 모델의 슬롯 0 호출 한 건만 받으며 편집은 별도 확인과 단회 승인 큐를 거친다. 예약 번호 1653·1654와 기존 메뉴 번호를 유지한다.

```powershell
cargo check --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/a010-target --bin jueony-editor-native --test native_r10_context_boundary
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/a010-target --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native -- native_openai_a010_style_create_release_menu a010_create_style_approval body_style_creation_and_popup_application_have_separate_history win32_menu_ids_match --include-ignored --nocapture --test-threads=1
```

GNU 캐시에 `CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_PROFILE_TEST_DEBUG=0`을 사용했다. 로그는 `build/rhwp-wrap/a010-71ab6d9a-check.log`, `build/rhwp-wrap/a010-71ab6d9a-win32.log`, `build/rhwp-wrap/a010-71ab6d9a-memory.log`다. 실제 OpenAI 계정이나 외부 주소는 사용하지 않는다.

일반 --bin과 R10 타입 검사 통과. Win32 표적 4건 통과. HWP·HWPX의 전송 취소, 별도 편집 취소, 탭 변경, 승인 재전달 차단, 사본 재열기와 한 Undo를 확인했다. 승인 사본의 새 스타일이 원본의 두 모양 ID를 공유하고 본문 스타일을 바꾸지 않았다. 256개 준비 패치의 해시를 전부 대조했고 링크 검사는 가용 2,309,836 KiB에서 시작했다.

## 369e5090 통합 후보

기준은 `369e5090901f45c98b2cfb57c43f07df29767e7b`다. 위 71ab6d9a 검사는 이전 후보 `6e5156ed532e807d549f07b062f5ea3546326228`에 해당하는 소스에서 실행했다. 새 기준에는 내부 사전 검증이 없으므로 해당 메뉴의 필수 A010 승인 모듈과 모양 ID 조회까지 함께 이식했다. 다른 기능 커밋은 포함하지 않았다.

N032 1654, A024 1653, G086 1702, 파일 메뉴 1801과 기존 스타일 진입을 기준과 대조했다. 공유 컨트롤러, 전송 어댑터, 승인 세션, Window의 충돌은 기존 분기를 유지하고 A010만 추가했다. 새 이식의 실행 증거는 같은 명령으로 수집한 `build/rhwp-wrap/a010-369e5090-check.log`, `build/rhwp-wrap/a010-369e5090-win32.log`, `build/rhwp-wrap/a010-369e5090-memory.log`다.

새 이식 소스에서 오프라인 일반 --bin 및 R10 타입 검사와 실제 격리 Win32 표적 4건을 실행해 통과했다. 내부 양형식 승인, ID 왕복, 기존 수동 스타일 생성, 정규 1655의 양형식 모의 WinHTTP 경로를 포함한다. 명시 ID 135개가 모두 고유했다. 일반 검사와 모의 경로는 256개 패치 해시 및 루트 준비 매니페스트와 일치하는 소스에서 실행했다. 가용 물리 메모리 5,033,344 KiB에서 링크 검사를 시작했다.
