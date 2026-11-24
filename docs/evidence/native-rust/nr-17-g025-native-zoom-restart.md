# G025 네이티브 배율과 맞춤 복원

기준은 `52d5d8d5b12ee9f84ad47994c47e72da32e0d8f9`다. 이전에는 네이티브 쪽 맞춤, 실제 크기와 숫자 배율을 저장할 수 있었다. 폭 맞춤을 보기 메뉴와 보기 상태에 추가했다. 기존 쪽 맞춤은 가로·세로 여유 안에 들어오며 최대 100%다. 폭 맞춤은 가로 여유에서 계산하며 최대 300%다. 숫자 배율은 창 크기와 DPI에 관계없이 DIP 기준 배율을 유지한다.

격리 Win32 시나리오는 합성 HWP와 HWPX 탭으로 쪽 맞춤, 폭 맞춤, 85%와 175%를 대조한다. 1000×550px/96 DPI와 750×550px/144 DPI를 레이아웃 입력으로 사용하고 폭 맞춤 페이지의 실제 계산 너비를 각각 952 DIP와 452 DIP로 확인한다. 실제 모니터 설정 변경은 사용하지 않는다.

같은 업무에서 외부 교체한 동일 경로는 새 HWP 내용을 열면서 기존 경로의 보기 모드를 유지한다. 다른 업무에서는 그 경로의 보기 상태를 공유하지 않아 설정된 시작 전역 쪽 맞춤을 사용한다. 잘못된 백업 버전은 기존 전역 값을 바꾸지 않는다. 기존 G034 파일 및 가져오기 경로는 이 범위에서 직접 수정하지 않았다. 보기 상태의 공용 `fit_width` 값은 기존 모드를 그대로 읽으면서 새 모드를 저장한다. 이 새 모드를 모르는 이전 제품에서의 역방향 열기는 검증 범위 밖이다.

```powershell
$env:CARGO_PROFILE_TEST_DEBUG = '0'
cargo test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/g034/target --features native-isolated-desktop-tests --bin jueony-editor-native g025_ -- --nocapture
```

준비 엔진 `51a97fdb577378f1`과 기존 오프라인 타깃을 사용했다. `TEMP`와 `TMP`는 `build/g025/profiles`로 격리했다. 최종 Win32 필터는 실제 재시작을 포함한 시나리오와 프로브 항목 2건이 통과했다. 같은 EXE의 `page::tests`와 `startup_view` 필터도 각각 3건 통과했다. 로그는 `build/g025/ui-final.log`, `build/g025/page.log`, `build/g025/startup-regression.log`다. 실제 모니터 이동과 독립 한글 대조는 실행하지 않았다.
