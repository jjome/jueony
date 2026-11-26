# NR-12 G125 본문 글상자와 종이 오른쪽 경계

기준 `a338d18a99d5b972c3a710f279510f4f6b3c574a`. 기존 **표 셀 검사** 메뉴와 CLI `audit`에 본문의 단순 사각 글상자에서 종이 오른쪽으로 넘어간 글줄을 추가했다. 쪽의 본문 분기와 종이 기준 본문 도형 레이어에서 기존 글상자 투영의 모델 소유자와 사각형을 사용한다. 원본 문단과 가시 글줄의 구역, 소유 문단, 컨트롤, 글상자 내부 문단, 시작 문자와 전체 텍스트가 일치해야 한다. 원래 사각형과 글줄의 오른쪽 끝이 종이 경계를 지나고 글줄 시작점이 종이 안에 남아 있어야 한다. 같은 쪽에서 같은 본문 소유자가 중복되면 좌표를 내보내지 않는다.

글상자 행을 선택하면 현재 탭과 편집기, 문서 개정, 쪽, 파일 경로와 실제 파일 바인딩을 재확인한다. 같은 항목을 다시 투영한 뒤 화면을 시작점으로 스크롤한다. 탭이나 파일이 바뀌었거나 좌표를 재확인할 수 없으면 안내를 표시한다. CLI의 `right_body_text_box_issues`는 쪽, 모델 주소, 첫 가시 런의 범위를 내보낸다.

## 합성 시료

저장소의 `object-stories.hwpx`에서 기존 본문 사각 글상자를 종이에 상대적으로 배치한다. 글상자 본문은 합성 문자열 하나이고 기존 본문과 일반 표·캡션을 유지한다. 종이 기준 X 오프셋을 45,000, 53,000, 56,800 또는 60,500 HWPUNIT으로 지정한다. 각각 상자와 글줄이 종이 안, 사각형만 종이 밖, 시작점만 종이 안, 글줄 전체가 종이 밖인 경우다. HWP와 HWPX를 각각 저장하고 새 파일로 연다. 두 번째 쪽은 감사 창이 열린 상태에서 현재 쪽 변경을 재현한다.

고정 설치 키트 `release-3316c2aa`의 CLI와 준비된 Poppler로 첫째 쪽의 종이 좌표를 별도로 대조했다. HWP·HWPX 모두 오른쪽 종이 경계는 595.28pt였다. X 45,000의 마지막 단어는 X 504.08pt에서 끝났다. X 53,000에서는 사각형 오른쪽 끝이 종이 밖에 있지만 마지막 단어는 X 584.08pt에서 끝났다. X 56,800에서는 첫 단어가 X 573.66–591.01pt에 남고 뒷단어는 페이지 텍스트에서 제외됐다. X 60,500에서는 두 단어 모두 페이지 텍스트에서 제외됐다. 여덟 원본 SHA-256은 전후 동일했다.

## 표적 재현

Windows GNU Rust 1.93.1과 준비 엔진 `2d33cc40da36477e` 256패치, LLVM-MinGW, 기존 오프라인 캐시와 격리 프로필을 사용한다.

```powershell
$target = 'x86_64-pc-windows-gnu'
cargo test --release --locked --offline -j 1 --config profile.release.opt-level=0 `
    --manifest-path apps/editor-native/Cargo.toml --target $target `
    --target-dir build/rhwp-wrap/g125-caption/target `
    --features native-isolated-desktop-tests,model-loopback-tests `
    --bin jueony-editor-native --bin jueony-doc --no-run
```

GUI 테스트 바이너리에서 `native_g125`를, CLI 테스트 바이너리에서 `g125_cli`를 각각 `--test-threads=1 --nocapture`로 실행한다. 래퍼 시험은 동일 캐시의 `librhwp.rlib`와 `png`, `serde`, `serde_json`, `sha2`를 사용해 `rustc --edition 2021 --test engine/rhwp-wrap/src/lib.rs --target x86_64-pc-windows-gnu`로 링크하고 `paper_boundary_tests`를 실행한다.

## 확인 범위

복수 문단·혼합 글자 모양·다중 런, 변형 또는 그룹 글상자, 보호 글상자, 표 안 글상자, 시작점이 종이나 글상자의 가시 영역 밖인 경우에는 이동 좌표를 만들지 않는다. 머리말·꼬리말은 본문 분기와 구분한다. 물리 입력, 한글 2024와 전체 Windows 릴리스는 이 검수 범위에 포함하지 않았다.

## 결과

최종 Windows 오프라인 단일 작업 빌드와 격리 Win32 `native_g125` 3건, CLI `g125_cli` 3건, 래퍼 `paper_boundary_tests` 2건이 통과했다. HWP·HWPX 모두 56,800에서만 경고가 1건이었다. 실제 **표 셀 검사** 창에서 경고 행을 확정하면 300% 화면에서 첫 글자 위치로 스크롤했다. 화면 쪽 변경, 현재 파일 재열기, 동일 바이트의 새 파일로 교체한 경우에는 위치 확인 실패 안내를 표시했다. 정상 이동 전후 문서 개정과 Undo 명령 결과가 같았으며 모든 원본 바이트가 유지됐다. 기존 일반 셀 1·2쪽 이동, Agent 셀 읽기, 오른쪽 표 캡션 경고도 함께 통과했다.

래퍼 시험은 양형식의 렌더된 본문 글상자에 대해 같은 주소를 머리말·꼬리말 분기에 두거나 같은 본문 소유자를 복제하거나 가시 글줄의 컨트롤 주소를 바꾼 경우를 별도로 재현했다. 이 경우의 텍스트와 좌표는 모두 합성 자료다.

로그 위치는 `build/rhwp-wrap/g125-caption`이다.

| 근거 | SHA-256 |
|---|---|
| `textbox-build-final.log` | `e8e542436c143e9fe46a190df7ea8ee15a8245865431c1b73f79f32d1734e31c` |
| `textbox-win32.log` | `459edee094bdbade1d7544e2e94407a0759975204a438963b97e0c288628f6e8` |
| `textbox-cli.log` | `0e4bc76e1867dc8e14ac0670b4f6e3a13d2047f9de61aef640f9b217f712cbf5` |
| `textbox-wrapper.log` | `c52dd6a591ad74396d97e7aa6c5fd3b13a9898abd3cf148f1f94884e8ac8aa21` |
| `textbox-paper-geometry.log` | `342747a42cf1ccdbc14d4b1dc05b4488d91794e97ac1447c2fe677d0827b1272` |
| `textbox-paper-frame-only-geometry.log` | `a9566800cfedb16f6120793deba944ba8c7e41d783aa571fd8ffa1d79a511e33` |
| GUI 테스트 바이너리 | `bd6aae8d977581e4e614750b8a718ed2fa7f1208d66410ae7fd7a6df0fc2daed` |
| CLI 테스트 바이너리 | `bbff433cd1585819572360c129d1d36d6bd22c996fce78c00c7cdf6c76d7de00` |
| 래퍼 테스트 바이너리 | `b410a06e88208377141e2d29b90786ccd8fe49d7f6851b5fdfc6d4a8ec606626` |
