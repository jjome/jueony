# NR-13 G061 · 원본 용지 이식 편집 승인

기준은 양형식 [엔진 재현](nr-13-g061-native-paper-roundtrip.md)을 담은 `ed6343ad4a0d1a9da08d61a07b956a94a0bf7f50`이다. `rhwp-wrap::Document::preview_body_page_paper_paste`에서 고정 엔진의 사본과 계획을 읽는다. `apply_body_page_paper_paste`는 계획을 다시 만들고, 네이티브 붙이기를 적용한 뒤 조판과 세 구역의 용지 및 복사 문단을 대조한다. 동일 형식으로 직렬화한 바이트를 재열어 같은 조건을 다시 확인한다. 실패하면 래퍼 체크포인트를 복원한다.

지원 범위는 두 개의 열린 동일 형식 문서다. 두 쪽 모두 기존 완결 본문 검사로 소유가 확인된 중간 쪽이고, 원본 쪽에는 일반 문단 하나가 있다. 대상의 한 구역 중간을 대상 용지·원본 용지·대상 용지로 분리한다. 포트는 별도 스타일 이식이 필요한 경우를 거절한다. 이전과 이후의 모든 페이지 투영을 비교한다.

`Jueony::preview_body_page_paper_paste(source, source_page, target, target_page)`는 동일 호스트의 두 문서 식별자와 개정 번호, 원본과 대상의 물리 쪽을 승인에 보관한다. `apply_body_page_paper_paste(approval)`는 두 개정을 다시 확인하고 성공한 대상에만 단일 편집 이력을 추가한다. 반환 캐럿은 삽입 구역 첫 문단의 시작이다. 기존 텍스트, 굵기, PNG 경로는 기존 API를 사용한다.

Windows GNU에서 고정 256패치 `2d33cc40da36477e`의 기존 Cargo 의존 rlib 및 호스트 매크로 경로를 재사용했다. 변경된 래퍼와 앱 라이브러리, 표적 테스트만 `rustc`로 다시 컴파일·링크했다. 실제 실행 로그는 `build/g061-paper-copy/domain.log`, 로컬 재실행 스크립트는 `build/g061-paper-copy/verify-domain.ps1`이다. 일반 Cargo 진입점은 아래와 같다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml `
  --target x86_64-pc-windows-gnu --test native_body_page_text_copy -- --test-threads=1
```

양형식에서 취소, 원본 및 대상 개정 불일치, 끝 쪽과 동일 문서 거절, 3→4쪽, 대상→원본→대상 용지 및 앞뒤 문단, 새 파일 저장·재열기, 한 단계 Undo/Redo, 원본 파일과 모델의 바이트를 확인했다.

Win32의 별도 탭은 각자 편집 호스트를 가진다. 두 호스트에 걸친 승인과 HWND 메뉴 연결은 후속 범위다. 이번 검증에는 외부 한글이나 전체 릴리스 빌드가 포함되지 않았다.
