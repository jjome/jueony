# NR-13 G061 · 대상 첫 쪽 뒤의 원본 용지

기준 `1aaafcaf4fbe7985cad4af8e771ef8904ac309b0`. 읽기 전용 완결 본문 소유 검사는 대상 첫 쪽도 확인한다. 원본 복사와 쪽 삭제는 여전히 중간 쪽만 허용한다. 한 쪽뿐인 대상, 32쪽 초과, 다른 형식과 복합 본문에 대한 기존 제한을 유지한다.

고정 Windows GNU 256패치 엔진 `2d33cc40da36477e`의 기존 `paper-probe.exe`에서 디버거로 계획·적용 호출의 대상 쪽 인자만 1에서 0으로 바꿔 양형식을 대조했다. 원본 쪽 인자와 바이너리 파일은 유지했다. 두 형식 모두 대상 첫 문단 뒤(`insertionParagraph=1`), `paperChanged=true`, `styleChanged=false`, 추가 구역 두 개였다. 적용 후 4쪽·3구역이며, 같은 형식으로 재열은 용지 정의는 대상→원본→대상과 일치했다. 프로브는 종료 코드 0이었다.

도메인 표적에서는 원래 첫 문단, 복사 문단, 복원 구역의 두 문단 순서를 검사한다. 원본과 쪽 삭제의 양 끝 거절, 단일 Undo의 편집 전 바이트 및 Redo의 저장본 바이트, 불변 원본도 검사한다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml `
  --target x86_64-pc-windows-gnu --test native_body_page_text_copy different_paper_body_page_
```

첫 쪽의 격리 HWND 회귀를 기존 창·탭 하니스에 추가했고 `rustc --emit=metadata` 형 검사는 통과했다. 로그는 `build/g061-paper-copy/first-page-hwnd-final.log`다. 편집기 링크와 실제 HWND 실행은 이번 범위에서 보류했다.

메모리 회복 후 앞·중간·끝 도메인 표적 2개가 통과했다. 링크 가드 초기 보류는 first-page-domain-final.log, 통과 원시 로그는 first-page-domain-retry.log에 있다. 새 전체 앱 링크 없이 기존 엔진과 미리 컴파일한 래퍼 및 앱 라이브러리를 연결했다.
