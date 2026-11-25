# NR-13 G061 · 대상 마지막 쪽 뒤의 원본 용지

기준 `a3b135208d6e4b89e66da6c1bfab1edffc67651a`. [기존 메뉴](nr-13-g061-paper-paste-menu.md)와 같은 명령 1668을 사용한다. 같은 형식의 다른 탭에서 복사한 원본 중간 쪽을 대상의 마지막 쪽 뒤에 붙이면 원래 대상 구역과 원본 용지 구역만 남는다. 확인창에는 새 구역 하나가 추가된다고 표시한다. 대상 중간 쪽에서는 기존대로 뒤쪽 본문을 위한 복원 구역을 확인창에 설명하고 만든다.

래퍼는 기존 완결 일반 본문 판정의 읽기 부분을 재사용한다. 쪽 삭제와 원본 복사에는 중간 쪽 제한이 여전히 적용된다. 마지막 쪽의 붙이기 계획은 추가 구역 하나를 요구하며, 작업 결과와 같은 형식으로 재열었을 때 모두 정확히 두 구역이어야 한다. 같은 편집 트랜잭션 안에서 원본 용지, 기존 쪽 투영, 복사된 본문을 확인한다.

HWP·HWPX에서 원래 대상 문단 세 개와 용지, 마지막에 붙인 일반 문단 및 원본 용지가 저장·재열기 후 같은 순서로 남았다. 세 번째 구역 조회는 실패하고 전체 쪽 수는 3→4였다. 단일 Undo 결과는 편집 전 대상 바이트와, Redo 결과는 저장본 바이트와 일치했다. 원본 모델과 디스크 바이트도 일치했다. 중간 대상의 복원 구역과 쪽 삭제가 마지막 쪽을 거절하는 회귀를 함께 검사했다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml `
  --target x86_64-pc-windows-gnu --test native_body_page_text_copy -- --test-threads=1
```

실제 Windows GNU 실행은 전용 기존 256패치 `2d33cc40da36477e` 엔진 산출물을 재사용하고 변경된 래퍼·앱 라이브러리와 단일 도메인 시험만 `rustc`로 컴파일했다. 정규 GUI는 `--emit=metadata`로 형 검사했다. 로그는 `build/g061-paper-copy/final-page-domain.log`, `final-page-regression.log`, `final-page-gui.log`다. 마지막 쪽의 실제 HWND 확인 및 전체 앱 링크는 이 작업에서 실행하지 않았다.

양형식 표적 2개 및 쪽 복사 회귀 전체 7개가 통과했다.
