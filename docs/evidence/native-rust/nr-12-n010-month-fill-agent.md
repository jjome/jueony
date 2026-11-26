# NR-12 N010 Agent 한 달 간격 날짜 채우기

기준 `3ab5d598113bd44918cd58594197f9110927915b`. Win32 메뉴 1824는 이미 선택한 일반 본문 표의 직선 셀 범위를 읽고 수동 G121의 날짜 미리보기와 적용 포트를 사용한다. 시작값은 `YYYY-MM-DD`이고 한 달씩 증가한다. 선택이 있는 한 쪽 문서의 표 하나, 비병합·비중첩 범위와 최대 24개 대상 셀로 제한한다.

시작 날짜와 주소, 각 대상의 전후 문자열은 로컬 확인창에 표시한다. 모델에는 고정 요청과 `fill_month_dates` 도구의 단일 슬롯 0만 전달한다. 기존 전송 동의와 별도 편집 승인을 거친다. 적용 전에 탭·편집기·개정·선택·형식과 현재 바인딩을 다시 대조한다. 동형식 격리 사본에 먼저 적용하고 저장해 다시 읽은 뒤에만 실제 편집 서비스에 넘긴다. 표나 셀 보호, 파일 읽기 전용 또는 늦은 파일 교체로 확인할 수 없는 원본을 거절한다.

## 표적 재현

Windows GNU Rust 1.93.1, LLVM-MinGW와 릴리스 영수증 `release-38f3b91a7/receipt.json`에 기록된 준비 엔진 `2d33cc40da36477e` 256패치를 사용한다. 작업트리 안에 검증된 준비 소스, 오프라인 Cargo 캐시, 합성 프로필과 출력 타깃을 분리한다. 실제 OpenAI 요청·키와 사용자 자료를 사용하지 않는다.

```powershell
cargo test --release --offline --locked -j 1 --config profile.release.opt-level=0 `
    --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu `
    --target-dir build/n010/target --features native-isolated-desktop-tests,model-loopback-tests `
    --bin jueony-editor-native --no-run
```

격리 시험 바이너리에서 `native_openai_n010_month_fill_menu_uses_a_local_plan --ignored --test-threads=1 --nocapture`를 실행한다. 이 시험은 Win32 메뉴와 승인창, 로컬 WinHTTP 응답, HWP/HWPX 합성 표를 사용한다. 기존 수동 메뉴는 `date_fill_menu_flow`, `integer_fill_menu_flow`, `native_table_fill_modals_cancel_and_apply_in_both_formats`, `native_date_fill_rejections_preserve_files_and_table_history_in_both_formats`로 확인한다.

## 결과

오프라인 Windows 단일 작업 빌드, 실제 Win32 메뉴와 합성 WinHTTP의 양형식 26개 경우, 수동 흐름 및 메뉴 ID 회귀를 포함한 표적 시험 10건이 통과했다. 1월 31일에서 2024년 2월 29일과 3월 31일이 채워졌다. 원래 날짜와 이웃 셀을 유지하고 한 번 Undo·Redo한 뒤 같은 형식으로 저장해 재열었다. 이미 승인된 메시지를 다시 전달해도 두 번째 편집은 실행되지 않았다.

보호된 셀, 읽기 전용 파일, 잘못된 날짜, 월 범위 초과와 사각형 선택에서는 모델 요청이 발생하지 않았다. 전송 취소, 편집 취소, 슬롯 외 날짜·좌표 주입 및 중복 호출을 거절했다. 승인 메시지 대기 중 탭·셀 선택이나 같은 바이트의 새 파일로 변경하면 적용하지 않았다. 원본 바이트와 거절 경로의 편집 이력은 유지됐다. 실제 공급자와 전체 정규 설치 키트 검증은 제외했다.

릴리스 영수증 SHA-256은 `9870368daa3ec302b8862006a5e715ec8eacca04b163931aeb127c3f2ebc4848`이고, 준비 매니페스트는 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`다. 로그는 작업트리의 `build/n010`에 있다.

| 로그 또는 바이너리 | SHA-256 |
|---|---|
| `build-final.log` | `c3f69f04de4a033d21c5d71032831995131f2d3ab39b8a551adfdb362d60669e` |
| `native_openai_n010_month_fill_menu_uses_a_local_plan.log` | `bfb83b33754f47945b01f7d23b3abe3a16df01e5df7d0ba37e3e2ee9957ae0db` |
| `date_fill_menu_flow.log` | `db2be691eb97b6d6a084bbf86e62be4dcde256ea5f04b7802b54f5024044529c` |
| `integer_fill_menu_flow.log` | `723f41168eebe12281e03bfd97b8963c6782dc89841b0b72a8a95796f6679343` |
| `native_table_fill_modals_cancel_and_apply_in_both_formats.log` | `5f53a713ee31a42124a72d99e0880552c079e419d015cbc1a80cd0c4b5021d1d` |
| `native_date_fill_rejections_preserve_files_and_table_history_in_both_formats.log` | `5560d92766ad4ef1b1c5a95a58b3949030c9caeeaa6baa8ff92d0b18e9839b7e` |
| `formula_fill_menu_flow.log` | `30e2bfa5facf1fe619a610d1a192b1ffa20491927ef31c68f21b91069fd0d083` |
| `native_formula_fill_menu_opens_and_saves_both_formats.log` | `edf2102a351ce99eee946fe37acbd791e2842f6acda463803a1286573bbf9f1d` |
| `win32_menu_ids_match_only_genuine_menu_commands.log` | `02a205966ddc4f589ebb23831d27523d542e1a79ef8736c3484895f1cc3ffefc` |
| Win32 시험 바이너리 | `7d58652b26ffd127979958eab74890d6112ea289d3ba7819f367b3f6b1ceb1e4` |

## 업무 및 TSF 경계 보완

`4a5357649511aa01bbba28efe96b06c52d4fe5bd`의 후속 후보는 기존 반복 행이 사용하는 업무 저장소 위치·활성 업무·리비전을 보존한다. 모델 전송 직전, 결과 수신 뒤 편집 확인창 표시 전, 그리고 대기 중인 적용 메시지를 처리할 때 스냅샷이 같아야 한다. 각 경계에서 같은 저장소를 열어 최신 원본 보호 상태를 확인하고 TSF 조합·대기·잠금을 검사한다. 적용 메시지에서 거절한 승인도 소비된다. 기존 문서·탭·개정·셀 선택·파일 신원과 실제 편집 정책 검사는 계속 적용된다.

Win32 표적에 전송 확인 중 업무 변경, 모델 응답 뒤 업무 변경, 승인 뒤 업무 변경, 활성 업무로 돌아왔지만 리비전이 바뀐 경우, 업무 리비전이 유지된 외부 원본 보호 변경, TSF 쓰기 잠금, TSF 커밋 대기를 추가했다. 이전의 양형식 정상 채우기, 원본·Undo/Redo, 고정 슬롯 검사는 같은 실행에 포함한다.

### 보완 후보 실행 결과

제품 및 시험 커밋 `09d83312c9c1742b1f25896e7a5531bf45c966d8`을 전용 작업트리에서 실행했다. 가용 메모리 4,739MiB에서 기존 링크가 종료된 것을 확인한 뒤 Windows GNU 단일 작업 링크를 시작했다. 본문의 오프라인 빌드 명령으로 앱 표적을 빌드했으며, 아래 로그는 새 작업트리의 `build/n010`에 있다.

격리 Win32·로컬 WinHTTP에서 HWP·HWPX 각 20개 경우와 기존 메뉴·수동 날짜·정수·수식 회귀를 포함해 표적 시험 10건이 통과했다. 업무를 바꾼 응답은 편집 확인창을 열지 않았으며, 거절 뒤 창이 다음 명령을 받을 수 있었다. 보호 정책 변경은 업무 리비전을 유지한 채 기록했고 대기 승인 적용은 거절됐다. TSF 쓰기 잠금 상태와 커밋 대기에서 대기 승인을 소비하면서 날짜 편집을 만들지 않았다. 대기 있던 입력만 별도 적용하고 Undo할 수 있었다. 성공 경로는 단일 Undo/Redo, 양형식 사본 저장 및 재열기와 원본 바이트 보존을 다시 확인했다.

| 보완 로그 또는 바이너리 | SHA-256 |
|---|---|
| `workspace-link-memory.log` | `4db4ee3199fd17c42fce783c6e3dfc3d0c8dbed319477b03af8baa65a6670a21` |
| `workspace-build-final.log` | `583496ccff0676093658ae9f6c0913329b69a35bfe96f7c752d9d6e58f0d7e06` |
| `native_openai_n010_month_fill_menu_uses_a_local_plan.log` | `80af1c8f77e05a28b9f4b8e684112377a80cfec810e121942eac9ff7d7340dee` |
| `date_fill_menu_flow.log` | `dd46d24a95b0c4047bb59ab18e86f5464a195e65bd816873f99209eac4cc87d6` |
| `integer_fill_menu_flow.log` | `02356266f38c77c65ba052d937b0e482866720d4ffe5637de388c46858a5fdff` |
| `native_table_fill_modals_cancel_and_apply_in_both_formats.log` | `cb5bc7a8eb45fb7cdb5daf1f596b2859f3ae4119f75ad614b49fa43d6a097738` |
| `native_date_fill_rejections_preserve_files_and_table_history_in_both_formats.log` | `9fd41870c86d26eacde0722dad036e8bc535180b0a7f044aa6a85ea9f36fd714` |
| `formula_fill_menu_flow.log` | `089311628d6159f8d266f80171faaf5a1540bcf9074d09c470cacf264cdcd3de` |
| `native_formula_fill_menu_opens_and_saves_both_formats.log` | `0e1bfc27391cf50d15466a583d15d22fe136a2afd576b0a74c710960e69379c5` |
| `win32_menu_ids_match_only_genuine_menu_commands.log` | `8ef1fb68a1d4eebb3c76a7b37b8db3f5db9a80655086bffb0f38f7416ed9b13d` |
| Win32 시험 바이너리 | `7ec7637ccac98ffa0fe979fda5fdebf87b0865a361eaf3c4d0cd31d15b4837c1` |
