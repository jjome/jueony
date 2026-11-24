# NR-18 G032 본문 각주 모달 선택 복원

기준은 `0ea4457290a90c97f492ae1c6594e3fefe8bf67f`다. 사용자가 각주 표시에 본문 캐럿을 놓고 기존 편집 명령을 호출했을 때, 같은 파일에서 이전에 닫은 각주 모달의 선택 또는 캐럿을 복원한다. 본문 탭을 열 때 모달을 자동으로 열거나 본문 캐럿을 별도로 이동하지 않는다.

저장은 본문에 직접 소유된 단일 각주의 한 문단에 한정한다. 엔진에서 문단·컨트롤·본문 표시 위치와 지원되는 텍스트 구조를 확인하고, 파일 바이트와 업무/경로에서 계산한 지문을 비교한다. 미주, 같은 문단에 각주/미주가 여럿 있는 경우, 여러 문단 각주, 각주 내부 개체와 중첩 문맥, 원본 변경 및 미저장 문서는 복원 후보에서 제외한다. 모달을 닫을 때 입력이 원래 텍스트와 일치하는 경우만 저장하고, 선택 양끝을 UTF-16에서 유효한 UTF-8 바이트 위치로 변환한다. 방향을 확정할 수 없으면 선택을 기록하지 않는다.

버전 1의 각주 선택 스냅샷은 기존 업무별 문서 보기와 다른 파일을 사용한다. 파일은 전용 문서 보기 잠금, 원래 바이트 비교 및 동기화된 임시 파일로 갱신한다. 본문 선택, 복구 및 머리말·꼬리말 보기 파일과 별개다.

```powershell
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-r14 --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --lib --bin jueony-editor-native footnote_view
```

Windows GNU Rust 1.93.1과 격리 TEMP 및 빌드 출력을 사용했다. 엔진 원본 대신 기존 준비 엔진과 래퍼를 사용했으며 페이지 캐시 패치 역적용 검사를 통과했다.

`footnote_view`의 저장소/엔진 1건과 Win32 2건이 통과했다. Win32는 동시에 열린 합성 HWP의 한글·이모지 역방향 선택과 HWPX의 접힌 캐럿을 구분했고, 탭 전환과 정상 종료 후 독립 프로세스의 편집 모달에서 다시 확인했다. 본문 캐럿·문서 리비전·입력 파일 바이트는 그대로였다. 엔진/저장소에서 양형식의 다른 업무·파일 지문·컨트롤·미주·오래된 리비전·같은 문단 복합 각주/미주·잘못된 UTF-8 경계 및 동시 저장 충돌을 거절했다.

`native_body_` 4건과 `native_story_range` 1건도 통과했다. 원시 로그는 작업 트리의 `build/rhwp-wrap/nr18-g032-footnote_view.log`, `build/rhwp-wrap/nr18-g032-native_body_.log`, `build/rhwp-wrap/nr18-g032-native_story_range.log`에 있다. 한글 2024 비교, 물리 입력, 전용 중첩 각주 Win32 픽스처는 미실행이다. 실제 사용자 파일과 프로필은 사용하지 않았다.
