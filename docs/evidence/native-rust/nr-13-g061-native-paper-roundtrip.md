# NR-13 G061 · 다른 용지 쪽 붙이기

기준은 `8045777cdf495aa4f3037268ae807ba5ffde2cd3`이다. [기존 용지 이식 계약](../../56-different-paper-page-paste.md)은 원본 용지를 독립 구역으로 삽입하고 이후 대상 본문에 원래 용지를 복원한다. 앱의 기존 `preview_body_page_text_copy` / `paste_body_page_text`는 현재 캐럿에 텍스트를 삽입하고 대상 용지를 보존한다.

## 기존 텍스트 포트 회귀

`apps/editor-native/tests/native_body_page_text_copy.rs`에서 HWP와 HWPX의 네 가지 원본·대상 조합을 확인했다. 대상의 가로 방향, 높이, 왼쪽 여백, 배경과 인접 쪽 투영을 유지하며 저장 사본을 재열었다. 원본 및 대상의 입력 파일 바이트, 보호 앵커 거절, 한 번 Undo, Redo의 조판 및 바이트 일치도 검사했다. Windows GNU 테스트 파일 5개가 통과했다. 로그는 `build/g061-paper-copy/direct.log`다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml `
  --target x86_64-pc-windows-gnu --target-dir build/b178-vendor/wrapper-target `
  --test native_body_page_text_copy -- --test-threads=1 --nocapture
```

최종 실행은 기존 Cargo test 의존 아티팩트를 사용해 테스트 파일만 `rustc --test`로 링크했다. 준비 엔진은 256패치 `2d33cc40da36477e`, 준비 매니페스트 SHA-256은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`다. 두 단계의 의존 검색 경로에는 Cargo 대상의 `x86_64-pc-windows-gnu/debug/deps`와 호스트의 `debug/deps`를 모두 넣었다.

## 원본 용지 이식 엔진 검증

준비 엔진의 `copy_page_body_native`, `get_page_body_paste_plan_native`, `paste_page_body_native`를 호출했다. [콘솔 재현 소스](nr-13-g061-paper-probe.rs)는 원본 세로 쪽을 대상 가로 문서의 중간 쪽 뒤에 한 문단으로 삽입한다. 양형식에서 3→4쪽, 1→3구역, `paperChanged=true`, `styleChanged=false`였다. 같은 형식 바이트로 재열었을 때 세 구역의 전체 용지 정의가 대상→원본→대상과 일치했다. 로그는 `build/g061-paper-copy/paper-probe.log`다. 재현용 콘솔은 위와 같은 Windows GNU 캐시에 `rustc --target x86_64-pc-windows-gnu --edition=2024`로 링크했다. 직접 extern은 `rhwp`, `rhwp_wrap`, `serde_json`이며, `rhwp`는 대상 `deps/librhwp.rlib`다. 나머지는 대상 테스트의 Cargo fingerprint가 가리키는 rlib다.

## 남은 연결

제품의 원본 용지 이식에는 별도 typed 승인 포트가 필요하다. 가장 작은 범위는 동일 형식에서 단일 일반 문단을 담은 한 쪽과 단일 구역 중간의 대상 쪽이다. `rhwp-wrap`에서 위 세 API를 묶고 `paperChanged=true`, `styleChanged=false`, 추가 구역 두 개만 허용한다. 앱은 원본·대상 문서 및 양쪽 리비전과 정확한 대상 쪽을 고정하고, 작업 사본에서 같은 형식 재열기와 세 구역의 용지·본문·인접 쪽을 대조한 후 대상 Undo 한 번으로 기록해야 한다. 엔진의 대상 토큰만으로 앱 승인을 대신할 수 없다.

이번 커밋은 기존 텍스트 경로의 Undo/Redo와 원본 용지 이식의 순수 엔진 동작을 검증했다. 원본 용지 이식의 앱 서비스·Undo, Win32 메뉴 및 외부 한글은 미실행이다.
