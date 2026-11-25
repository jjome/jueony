# NR-11 N013 변경된 문서의 저장 번호 보호

기준 `deca2c3cd1c7616d444bedef3291340515f5f5d1`. 공식 준비 엔진 `2d33cc40da36477e`와 256개 패치 SHA-256을 대조했다. Windows GNU 오프라인 캐시 사본과 폐기용 프로필을 사용했다.

검증된 [스타일마당 참조 진단](n013-gallery-slot-reference-diagnostics.md)은 기관 선언과 현재 문서의 기본 서식·글꼴을 읽기 전용으로 비교한다. [기존 재시작 검증](n013-win32-user-style-shortcut-restart.md)은 디스크의 저장본이 바뀌었을 때 이전 번호를 중단한다. 이번 변형은 깨끗하게 연 문서가 저장 번호를 아직 복원하기 전에 창에서 변경된 경우다. 이전에는 저장 프로필 조회를 건너뛰어 같은 번호에 기본 스타일이 적용될 수 있었다.

저장하지 않은 변경이 있어도 프로필에서 현재 업무·문서의 기존 번호 점유를 읽는다. 이미 확인한 현재 세션 배정은 원래의 리비전 보호를 거친다. 현재 세션 배정이 없고 저장 배정이 해당 번호를 점유하면 만료 안내를 표시하고 기본 스타일로 넘어가지 않는다. 변경된 문서에서 저장 배정을 복원하거나 저장 파일을 갱신하지 않는다.

표적은 HWP·HWPX 각각에서 승인한 Ctrl+2가 있는 문서를 열고 세션 슬롯이 로드되기 전에 대상 스타일의 이름을 바꾼다. 실제 Win32 Ctrl+2 경로에서 만료, 문서 리비전·프로필·원본 바이트 보존과 이름 변경만 Undo 가능한지를 비교한다. 같은 표적의 기존 별도 프로세스 복원과 업무 격리도 실행한다.

```powershell
git cherry-pick --no-commit 8fa17382
cargo test --offline --locked -j 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/n013-target --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native -- n013_native_user_style_digits_require_confirmation_and_preserve_scope --nocapture --test-threads=1
```

Windows 표적 1건 통과, 실패 0건. HWP·HWPX의 변경 전 저장 번호 보호와 별도 프로세스 검사 6건을 확인했다. 정확한 기준에서 먼저 실행한 빌드는 기존 N016의 Windows Result 타입 오류로 실패했다. 이미 통합된 타입 한정 보정 8fa17382를 검증 중에만 적용했고 커밋에서 제외했다. 최초 로그는 build/rhwp-wrap/n013-baseline-blocker.log다. 통과 로그 SHA-256은 7f54e438f7228bc7f4f44fb1299b9b55511ff63f3fefd31d959f9b9694b33b99 이다.

기관 프로필의 쓰기 가져오기, 스타일 삭제, 실제 한글 앱, 전체 빌드·테스트는 범위 밖이다. 실행 로그는 `build/rhwp-wrap/n013-win32.log`에 있다.
