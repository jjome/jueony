# NR-16 G014 업무 창 구분선 복원

기준은 `5b760944360da43226e7d679076ad52da3036cc8`다. G014 기능 문서와 이전 Chrome 재열기 근거에 맞춰 업무 창의 구분선 비율을 프로필 단위로 복원한다. % 대신 0–1000의 정수 비율을 기존 업무 스냅샷에 선택 필드로 저장한다. 업무 목록 전체에 적용되는 설정이며 채팅 또는 문서 개정과 연결하지 않는다. 필드가 없으면 종전 기본 비율 570을 사용한다.

정상 대화상자 닫기에서 마지막으로 확정한 드래그 또는 키보드 값만 저장한다. Escape·캡처 손실은 드래그 시작 값으로 돌아간다. 첫 실행에서 업무 파일이 아직 없으면 보기 설정만으로 스냅샷을 만들지 않아 이전 프로필 가져오기가 계속 가능하다. 잘못된 필드는 기본값으로 표시하되 기존 값을 보존한다. 업무 스냅샷의 기존 잠금, 원자적 게시와 바이트 충돌 검사를 재사용한다. 실패 시 기존 스냅샷을 유지하며 보기 변경만으로 업무 개정을 올리지 않는다.

## 검증

Windows GNU 캐시를 사용해 3,878,468 KiB, CPU 15%, 경쟁 링크 0개에서 소형 표적 하나를 링크했다. 기존 대화상자 템플릿, 제품 스플리터와 업무 저장소 모듈을 연결했다. 별도 Win32 데스크톱의 합성 HWND 세 개를 연속으로 열며 `570 → 0` 키보드 저장, `0 → 1000` 마우스 저장, `1000 → 1000` Escape 취소가 복원되는 것을 확인했다. 기본·최소·복원 크기, 목록 선택과 스크롤, 포커스, 캡처 손실, 필드 없는 스냅샷, 첫 실행의 파일 미생성, 잠긴/오래된 스냅샷 보존, null·문자열·범위 밖 숫자 거절을 확인했다. 실행 종료 0, stderr 없음.

하니스는 실제 스플리터와 저장소를 실행하고 업무 창 컨트롤을 합성 행으로 채운다. 전체 앱의 업무 메뉴 진입과 실제 모니터 DPI 전환은 여기서 실행하지 않았다. 전체 경로와 소형 재현 명령은 아래와 같다.

```powershell
cargo test --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests --bin jueony-editor-native workspace_dialog::tests::workspace_folder_split_preserves_native_lists_and_sources -- --exact
cargo test --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --lib workspace_dialog_split_preserves_legacy_and_rejects_overwrites
& build/nr16-g014/reopen-5b7609443/run.ps1
```

| `build/nr16-g014/reopen-5b7609443` 산출물 | SHA-256 |
| --- | --- |
| `probe.exe` | `27675dffbf1b74f7cfd9038e8481e1f43e115545587ddd037ae35cf3dd01f33a` |
| `normal.log` | `405739a8428d80a9535403d710e55804d9f007235fbce8223cba84e5ef0bf7b4` |
| `link-preflight.log` | `ba0b2d86c2a2d7f67c84716c30fc012237cc232262cfb53fc808d5f9701272b7` |
