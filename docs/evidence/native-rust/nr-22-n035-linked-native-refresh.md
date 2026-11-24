# NR-22 N035 — 연결 HWP/HWPX의 전경 증분 색인

기준은 `7c1d2ea0f74df2ef856c329bccf68a1fe190ee7f`다. 편집기의 **참고 자료와 AI 요청**에서 연결 폴더의 HWP/HWPX를 명시 선택한 뒤 인용 창의 **문자열 찾기** 또는 **질문 검색**을 실행하면, 열린 검색 세션에서 선택한 경로만 다시 읽어 SHA-256을 비교한다. 바뀐 SHA의 자료만 다시 추출하며 기존 ID의 세대를 갱신한다. 삭제·손상·읽기 실패·한도 초과의 기존 인용은 철회한다. 읽을 수 있는 파일이 돌아오면 원래 선택 순서에 복원한다. 같은 SHA의 손상 또는 색인 한도 실패는 다음 내용을 관찰하거나 창을 다시 열 때 재시도한다.

미리보기와 인용 선택에서 대상 파일의 SHA를 다시 확인한다. 전송 확인 전과 승인 후에도 기존 연결 폴더·업무 상태·원문 SHA를 검사한다. 업무나 채팅 전환은 기존 상태 개정 번호로 감지하며 전환을 감지한 검색은 자료를 읽기 전에 중단한다. 기존 정확 문자열 의미와 질문 순위는 같은 색인 표현을 사용한다.

## 범위와 비용

최대 선택 파일 64개, 파일당 읽기 32 MiB, 색인 텍스트 합계 16 MiB, 텍스트 블록 32,768개라는 기존 한도를 적용한다. 매번 선택 파일을 읽고 해시하므로 I/O 전체를 생략하는 기능은 아니다. 이 변경은 디코딩과 본문·표 원문 추출을 SHA가 바뀐 파일에 한정한다. 실행 시간이나 대용량 성능은 계측하지 않았다. 세션을 닫으면 색인 수명이 끝난다. 디스크 영구 색인, 백그라운드 감시, 네트워크 읽기와 실제 사용자 폴더 사용은 범위 밖이다. PDF/DOCX/XLSX 경로와 임시 첨부 경로는 기존 구현을 사용한다.

## 재현

```powershell
cargo test --locked --offline --target x86_64-pc-windows-gnu `
  --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native `
  --features native-isolated-desktop-tests,model-loopback-tests `
  linked_native_refresh_withdraws_and_restores_in_selection_order -- --test-threads=1

cargo test --locked --offline --target x86_64-pc-windows-gnu `
  --manifest-path apps/editor-native/Cargo.toml --bin jueony-editor-native `
  --features native-isolated-desktop-tests,model-loopback-tests `
  native_linked_reference_refresh_dispatch -- --include-ignored --test-threads=1
```

## 확인 결과

Windows GNU Rust 1.93.1 및 로컬 캐시로 빌드한 앱 시험 바이너리에서 표적 4개가 통과했다. 폐기 프로필에 연결한 실제 합성 폴더에서 변경 자료의 인용 세대만 바뀌었고, 미선택 파일을 읽지 않았다. 삭제와 손상 이후의 철회, 복구 후 원래 순서, 같은 채팅을 벗어난 뒤 읽기 차단, 승인 중 파일 또는 업무 변경 거절을 확인했다. 격리 Win32에서는 열린 인용 창에서 바뀐 원문의 옛 선택을 거절하고 다시 검색해 새 발췌를 확인한 뒤 취소했다. 로컬 루프백을 사용하는 기존 임시 첨부 질문·승인 회귀도 통과했다.

| 로그 (`build/nr22-g085`) | SHA-256 |
| --- | --- |
| `linked_native_refresh_withdraws_and_restores_in_selection_order.log` | `aef7a18b8c4a328bea6dfbff4e4d4709f19e5dd38f18c754ee437cbac5bf225e` |
| `approved_workspace_source_is_rechecked_for_external_changes.log` | `be45dd478d6c7af71d7e1bcc0f8b8a0ba74e8d7d16a3ae529d741af8e34f2136` |
| `native_linked_reference_refresh_dispatch.log` | `e329ae4a925fbb01e679a6ab2b470ffb7f2969809826fd76cde5dd32a0d48e9a` |
| `native_question_reference_dispatch.log` | `203e2ecf261ef430e3496150d21a696620fd156a94cd7cd577065d7430530517` |
