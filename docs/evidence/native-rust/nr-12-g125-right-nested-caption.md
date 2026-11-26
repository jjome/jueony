# NR-12 G125 깊이 1 중첩 표의 오른쪽 캡션 감사

기준 `17e5067cce61747a9564baf8d1cb7d1adc1f4427`. 기존 **표 셀 검사**와 CLI 감사에서 양형식의 일반 본문 표 아래 깊이 1인 오른쪽 캡션을 확인한다. 같은 물리적 부모 셀 아래의 중첩 표와 캡션이 형제 노드여야 한다. 바깥 표·셀·문단과 안쪽 표 컨트롤을 따라 해석한 모델 주소, 캡션 태그, 렌더 글줄의 셀 경로와 캡션 원문이 모두 일치해야 한다. 바깥과 안쪽 표는 한 쪽에 완전히 투영된 비병합 격자여야 한다.

글줄 끝이 종이와 부모 셀의 교차 영역 오른쪽을 넘고 첫 글자 좌표가 부모 셀 및 본문 가시 범위 안에 남았을 때만 이동 단서를 제공한다. 해당 좌표로 스크롤할 때 현재 쪽·탭·편집기·개정·파일 바인딩 및 같은 경고를 확인한다. CLI `right_table_caption_issues`에서 깊이 1은 `table_caption_outside_parent_cell`과 `ancestors`의 부모 컨트롤·셀·문단으로 구분한다. 캡션 원문은 출력에 포함하지 않는다.

## 표적과 재현

`tests/fixtures/g132-nested-span.hwpx`를 바탕으로 단일 캡션의 간격을 0, 5,300, 10,500 HWPUNIT으로 지정해 각각 셀 안, 보이는 시작점과 오른쪽 넘침, 완전히 바깥인 위치를 만든다. 별도 시료에는 부모 표의 셀 쪽 나눔을 지정하고 높이를 100,000 HWPUNIT으로 늘린다. 이 부동 표는 시험 엔진에서 한 쪽으로 남았지만 실제 레이아웃이 용지 아래쪽을 벗어났다. 실제 분할 조각의 거절은 래퍼에서 조각 표시를 주입해 별도로 검증한다. 각 시료를 HWP와 HWPX로 저장하고 제품 감사에서 재열어 판정한다. 래퍼 시험은 렌더 트리의 동일 캡션 태그를 이웃 부모 셀과 머리말·꼬리말에 옮겨 주소 충돌을 재현하고 잘린 셀 투영을 별도로 검사한다.

공식 고정 엔진 `2d33cc40da36477e` 256패치, Windows GNU Rust 1.93.1, 기존 LLVM-MinGW·오프라인 캐시·격리 프로필을 사용했다.

```powershell
cargo test --release --locked --offline -j 1 --config profile.release.opt-level=0 `
    --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu `
    --target-dir build/rhwp-wrap/g125-caption/target `
    --features native-isolated-desktop-tests,model-loopback-tests `
    --bin jueony-editor-native --bin jueony-doc --no-run
```

GUI 바이너리에서 `native_g125`, CLI 바이너리에서 `g125_cli`를 `--test-threads=1 --nocapture`로 실행한다. 래퍼는 같은 캐시의 `librhwp.rlib`와 `png 0.18.1`, `serde 1.0.229`, `serde_json 1.0.151`, `sha2 0.11.0`을 명시해 `rustc --edition 2021 --test engine/rhwp-wrap/src/lib.rs --target x86_64-pc-windows-gnu`로 링크하고 `paper_boundary_tests`를 실행한다. 재현과 로그 위치는 해당 작업트리의 `build/rhwp-wrap/g125-caption`이다.

## 범위

다중 런·문단, 2단계 이상 중첩, 복합 격자, 캡션 시작점이 잘리거나 부모를 확인할 수 없는 경우는 이동 범위 밖이다. 실제 사용자 자료, 물리 입력과 한글 2024는 사용하지 않았다.

## 검사 결과

Windows 오프라인 빌드(`-j 1`), 격리 Win32 4건, CLI 4건, 래퍼 3건과 `git diff --check`가 통과했다. 양형식의 일반 본문 캡션, 일반 셀 경고와 Agent 셀 읽기, 본문 글상자 감사도 같은 후보에서 통과했다.

양형식에서 양성 캡션의 주소는 구역 0·본문 문단 0·바깥 컨트롤 2·셀 0·셀 문단 1·안쪽 컨트롤 0이었다. 글줄 X는 478.40–563.23 DIP였고 부모 셀은 오른쪽 X 497.16 DIP까지였다. 실제 감사 창에서 해당 행을 선택해 300% 화면을 시작점으로 스크롤했다. 감사 창이 열린 동안 같은 바이트인 새 파일로 교체했을 때는 위치를 확인할 수 없다는 안내가 표시되고 화면을 움직이지 않았다. 두 형식의 문서 개정, Undo 상태와 원본 바이트가 유지됐다.

| 로그 또는 바이너리 | SHA-256 |
|---|---|
| `nested-caption-build.log` | `f53953bf85969796a252fc4388b2706ed161fddf01d3bb78630d69a3bef2aaab` |
| `nested-caption-cli-rebuild.log` | `f20526d8d30f14337daaf00fab07f8a778c9db6425a0e771ee2a553d6198aac5` |
| `nested-caption-win32.log` | `f42c9bf072c65f269f263e668110f9bb043608411c76f24f2ab3015934860f52` |
| `nested-caption-cli.log` | `545786664311a6ec4f7669cf2de792bcbe448854e62017881f3f00c8869f7f47` |
| `nested-caption-wrapper.log` | `37d515504e661230095d9091e763ee0e46e27ba51a35bf34011501dd1065b156` |
| `nested-caption-wrapper-tests.exe` | `d1304d105051a13fb48c96d2b648a4fe215abe64a1693ca1bf7888bbabb00cdd` |
| Win32 시험 바이너리 | `c0774ceb9e0e63d5f5ccd8cd56ae02e755542a2a0061f36bbe020ea67bfd2b2f` |
| CLI 시험 바이너리 | `4eb6a68169e0c00e3033b3a31fc06acbd711bee84398762dcba3cd3b397a186f` |
