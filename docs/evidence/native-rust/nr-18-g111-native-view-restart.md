# NR-18 G111 네이티브 보기 상태 재실행

기준은 `5f6299c328b4a347d81962e79bc8bc2669e50e1b`다. 기존 네이티브 보기 메뉴에서 실제 화면을 바꾸는 쪽 맞춤과 실제 크기를 검증 대상으로 사용했다. 시작 보기 저장·백업·가져오기와 업무별 문서 탭의 배율 저장은 기존 경로를 재사용했다. 가져온 시작 보기는 새 문서·아직 저장된 보기가 없는 문서에 사용하며 열린 탭에 즉시 적용하지 않는다.

백업의 형식 식별자와 버전을 먼저 검사한다. 이후 버전이 현재에 없는 필드나 보기 모드를 사용해도 지원되지 않는 버전으로 거절한다. 버전 1에서는 알 수 없는 필드를 계속 거절한다. 기존 버전 1의 백업 형식은 유지된다.

검사 실행에는 Windows GNU Rust 1.93.1, 고정 Cargo 잠금 파일, 준비된 엔진과 작업 트리의 무시 경로 내 TEMP·출력을 사용했다. 기준의 패치 목록에 변경이 없고 페이지 캐시 패치 역적용 검사가 통과했다.

```powershell
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-r14 --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --bin jueony-editor-native startup_view
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-r14 --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --lib startup_backup
```

격리 Win32 검사 3건이 통과했다. 두 문서를 동시에 연 상태에서 메뉴로 HWP의 쪽 맞춤과 HWPX의 실제 크기를 지정했다. 미래 백업 거절과 유효 백업 가져오기 후에도 열린 두 탭의 배율 및 문서 리비전이 유지됐다. `WM_CLOSE`로 정상 종료한 뒤 새 테스트 프로세스에서 같은 합성 프로필로 두 탭을 열어 실제 배치 배율과 새 탭의 시작 보기를 확인했다. 문서 두 개와 백업의 원본 바이트를 비교했다. 기존 백업 파일 선택 취소와 덮어쓰기 방지 회귀도 함께 통과했다. 파일 선택은 테스트 경로 주입을 사용했다.

증거 로그는 `build/rhwp-wrap/nr18-g111-startup_view.log`와 `build/rhwp-wrap/nr18-g111-startup_backup.log`에 있다. 이 후보의 가시 상태는 페이지 보기 두 모드다. 전용 스타일 작업 창, 웹 리본, 제품 설치 UI, 강제 종료 및 실제 사용자 프로필 검사는 실행 범위 밖이다.

저장소 검사 1건도 통과했다. 현재와 다른 구조의 미래 파일은 `UnsupportedSchema(2)`, 알 수 없는 필드를 넣은 버전 1은 `CorruptSnapshot`이었다. stale 가져오기와 손상 파일에서 대상 스냅샷을, 정상 가져오기에서 업무·문서별 스냅샷을 바이트 단위로 보존했다.
