# NR-12 G125 둘째 쪽 반복 제목행의 글줄 넘침

기준 `1d1af597b7b68143f3a002ae5d79e9e580475cdf`. 첫 쪽에 편집 소유자가 있고 둘째 쪽에 같은 본문 표의 연속 행과 함께 나타난 반복 제목행을 검사한다. 비병합 직접 셀에서만, 모델 인덱스·구역·표·셀·문단·문자 시작 및 가시 글줄의 원문이 일치해야 한다. 머리말·꼬리말과 그 밖의 비본문 렌더 분기는 후보가 될 수 없다. 원본 글줄의 편집 투영은 기존 경로로 보존한다. 반복 표시에는 원문과 커서 주소 없이 확인된 표시 범위만 내보낸다.

기존 **표 셀 검사**에서 글줄 시작은 둘째 쪽의 본문 가시 영역과 해당 셀 안에 있고 오른쪽 끝만 셀 밖으로 넘으면 읽기 전용 경고가 생긴다. 다른 표의 가시 셀도 그 시작점을 점유하면 경고를 만들지 않는다. 경고를 선택하면 최신 쪽·탭·편집기·개정·파일 바인딩과 경고 자체를 다시 확인하고 둘째 쪽 안에서 스크롤한다. CLI `projected_cell_issues`의 `repeated_title_text_outside_cell`은 `visible_only`와 현재 쪽의 글줄 좌표를 포함한다.

## 표적 재현

합성 두 쪽 문서는 12행의 일반 표가 첫 쪽 끝에서 행 단위로 나뉘며, 첫 행의 글자는 한 글자다. 너비 1,200 HWPUNIT·반복 켬이 양성이다. 너비 16,000·반복 켬, 너비 1,200·반복 끔은 음성이다. HWP·HWPX를 각각 저장해 다시 연다. 래퍼에서 가시 셀을 머리말·꼬리말 분기로 옮기거나 쪽 절단 조각으로 표시하는 별도 음성 시험을 한다.

Windows GNU Rust 1.93.1, 고정 엔진 `2d33cc40da36477e` 256패치, 기존 오프라인 캐시와 격리 프로필을 사용한다.

```powershell
cargo test --release --locked --offline -j 1 --config profile.release.opt-level=0 `
    --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu `
    --target-dir build/rhwp-wrap/g125-caption/target `
    --features native-isolated-desktop-tests,model-loopback-tests `
    --bin jueony-editor-native --bin jueony-doc --no-run
```

GUI 바이너리의 `native_g125`, CLI 바이너리의 `g125_cli`를 `--test-threads=1 --nocapture`로 실행한다. 래퍼의 `paper_boundary_tests`는 같은 캐시의 `librhwp.rlib`, `png 0.18.1`, `serde 1.0.229`, `serde_json 1.0.151`, `sha2 0.11.0`을 명시한 `rustc --edition 2021 --test engine/rhwp-wrap/src/lib.rs --target x86_64-pc-windows-gnu`와 같은 LLVM-MinGW 링커로 실행한다.

## 범위

첫 쪽 원본 및 둘째 쪽의 단순 반복 표시 한 경계다. 병합·중첩 제목행, 글줄 일부가 세로로 잘린 경우, 다중 런, 다른 쪽 조합, 외부 한글 비교는 이 작업의 지원 범위 밖이다. 물리 입력과 사용자 파일·설정은 사용하지 않았다.

## 확인 결과

양형식에서 편집 소유자의 캐럿은 첫 쪽으로 해석됐다. 반복 글줄의 둘째 쪽 시작점은 X 123.96 · Y 137.92 DIP였고, 글줄 오른쪽 끝 X 136.92 DIP가 해당 셀 오른쪽 X 133.16 DIP를 넘었다. 격리 Win32에서 300% 화면을 아래로 스크롤한 뒤 감사 행을 선택하면 둘째 쪽을 유지하면서 글줄 시작을 드러냈다. 감사 창 동안 첫 쪽으로 바뀌거나 원본이 같은 바이트의 새 파일로 교체되면 확인 실패 안내를 표시했다. 적용 경로에는 편집 셀 포커스나 명령을 넣지 않았다. 문서 개정, Undo와 원본 바이트가 검사 전후에 같았다.

기존 Agent 셀 경고 계약은 원본 셀을 가리키므로 새 반복 표시 위치를 해당 계약에 넣지 않았다. 기존 일반 셀 조회는 Win32 회귀에서 확인했다.

로그는 이 작업트리의 `build/rhwp-wrap/g125-caption`에 있다.

| 로그 또는 바이너리 | SHA-256 |
|---|---|
| `repeated-title-build-final.log` | `87328dea149f1f4dccb2c0b7187f1ac7274dd9942484a9812d2cc7283a88cac1` |
| `repeated-title-win32.log` | `850688d7003cec56077007948c32713d4b422b6bf877219e76af57c87bea219b` |
| `repeated-title-cli.log` | `72291fa51f393dda7d371d6bad77799fa83ce34787d5baa09da32e5e9b912a8e` |
| `repeated-title-wrapper.log` | `47f0c0a6e278ca25b83172c2637695f546d0e7093d2c7de3ff242d79f95881bd` |
| `repeated-title-wrapper-tests.exe` | `441d84dc4d6bcc9604a48992adf71815b21edc9acd188abca558269c508b5c5a` |
| Win32 시험 바이너리 | `3a50a8f20ea55b323607e1189230aa34337dac1f86c41e7941c71781b91ef4bf` |
| CLI 시험 바이너리 | `b273fa8a91a0dc7f51d36e57213582edfc57ed230f0f365d5ca3c7618e3adb0e` |
| `repeated-title-layout.log` | `432943d3403d586b728df416fbf9dce25ac7e61760842353174afde6603f67f4` |

격리 Win32 5건, CLI 5건, 래퍼 4건, 라이브러리 `layout_audit::` 13건을 통과했다. 라이브러리는 위 공통 Cargo 인수에 `--lib layout_audit:: -- --test-threads=1 --nocapture`를 붙여 실행했다. 기존 일반·병합·중첩 셀, 일반·중첩 캡션 및 글상자 검사도 확인했다. 이 결과는 로컬 네이티브의 확인된 G125 핵심 경로를 마감할 근거다. 독립 한글 및 인쇄 장치, 특수 소유 영역과 임의의 복합 쪽 절단은 별도 검증 범위다.
