# NR-12 N010 Agent 수식 채우기

기준 `3ca8b583451a80553500f61b013d638e0591a326`. Win32 메뉴 1837은 한 쪽 문서의 비병합·비중첩 일반 본문 표 한 개에서 F5로 선택한 한 행 또는 열의 최대 8개 셀을 받는다. 기존 수동 템플릿 수식 채우기의 참조 이동, 두 자리 표시 및 원자 편집을 그대로 사용한다.

수식은 로컬 입력창에서 입력한다. 기존 채우기를 같은 형식의 격리 사본에서 실행해 주소별로 저장될 식과 실제 계산값을 읽고 편집 승인창에 표시한다. 모델에는 고정 요청과 `fill_table_formulas`의 슬롯 0만 전송된다. 전송 동의 뒤 업무·리비전, 보호, TSF, 탭·개정·선택과 원본 신원을 다시 확인한다. 결과 수신과 대기 승인 적용에도 1824의 경계를 사용한다. 적용 직전에 같은 형식으로 사본 저장·재열기를 수행해 필드의 식, 표시 형식과 결과값이 같고 배치가 보존되는지 확인한다.

## 시험 재현

Windows GNU Rust 1.93.1, LLVM-MinGW, `release-8390895be/receipt.json`의 준비 엔진 `2d33cc40da36477e` 256패치와 같은 오프라인 캐시를 사용한다. 프로필과 결과물은 전용 작업트리의 `build/n010`으로 분리한다.

```powershell
cargo test --release --offline --locked -j 1 --config profile.release.opt-level=0 `
    --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu `
    --target-dir build/n010/target --features native-isolated-desktop-tests,model-loopback-tests `
    --bin jueony-editor-native --no-run
```

격리 시험 바이너리에서 `native_openai_n010_formula_fill_preserves_the_local_plan --ignored --test-threads=1 --nocapture`를 실행한다. HWP와 HWPX 각각의 한 행 및 한 열의 정상 적용, 존재하지 않는 참조 또는 이동 후 경계 초과, 사각형 선택, 읽기 전용·보호 셀, 취소·응답 위조와 중복, 업무와 탭·선택·원본 교체, 늦은 보호·TSF 변경을 시험한다. 성공 사본은 실제 저장 필드의 식과 값, 이웃, 단일 Undo/Redo와 원본 바이트를 대조한다. 월 채우기 1824와 수동 날짜·정수·수식 흐름도 같은 바이너리에서 회귀 검사한다.

## 실행 결과

격리 Windows 데스크톱에서 수식 메뉴 1837의 HWP 21개, HWPX 21개 시나리오가 모두 통과했다. 정상 가로·세로 적용은 각각 리비전 1 증가, 단일 Undo, Redo, 동형식 새 사본의 주소별 수식·형식(두 자리)·표시값과 이웃 셀, 원본 바이트를 대조했다. 전송 전 거절은 로컬 수신 소켓에 연결이 없음을 확인했다. 실제 WinHTTP 요청에는 허용된 고정 문구와 슬롯 0의 도구 정의가 있었고, 원래 셀 텍스트·수식·계산값은 포함되지 않았다. 늦은 TSF 입력은 그 입력만 별도로 커밋되는 것까지 확인했다.

같은 바이너리에서 월 채우기(1824) 1건, 수동 날짜·정수·수식/대화상자 8건과 메뉴 ID 1건을 추가로 통과했다. 시험 전체는 11건이다. 첫 실행에서 가로·세로 시험이 같은 사본 이름을 써 HWP 가로 검증의 저장이 중단됐다. 시나리오별 파일명을 분리해 최종 바이너리에서 양형식을 처음부터 다시 실행했다.

로그는 작업트리의 build/n010에 있다. 지정 영수증 확인 후 수행한 최종 오프라인 링크 시작 시 가용 메모리는 4,729 MiB였다. 공식 설치 키트, 전체 Cargo 테스트와 실제 OpenAI 서비스는 실행하지 않았다.

| 증거 | SHA-256 |
| --- | --- |
| Win32 시험 바이너리 | c3820c47a17b31142e21fb42c6d2619c4084e1ec1f5e18406bb9c5468cd81cc6 |
| formula-build.log | a83d32fd39f055e6a50c949960af86600173becbbfcb9fbae369438522275161 |
| formula-native_openai_n010_formula_fill_preserves_the_local_plan.log | 0f0e18d5a0fffe03a47380377fa2684008369ef2cfbb5b0ddc4d7b56e0801305 |
| formula-native_openai_n010_month_fill_menu_uses_a_local_plan.log | a7892defdff03d07c64d00f90ed96b940c2accf040b62cc5eaa4e4e859af6824 |
| formula-win32_menu_ids_match_only_genuine_menu_commands.log | b21f7fc0160a2bf3b3a6496eae63b6f72f1d0870f6b09535b819dd603f1dadea |
