# NR-14·21 A025 머리말·꼬리말 한 줄 치환

기준 `80ce5841e723bfbe2e8875604343f5902248040d`, 준비 엔진 `2d33cc40da36477e` 256패치. 현재 본문 구역이 직접 소유한 전체 쪽 기본 머리말·꼬리말 하나에 한정한다. 기존 저장 글자 모양이 하나이고 해당 정의가 한 줄로 렌더링돼야 한다. 검토는 기존 문구와 제안 문구를 캡처하고, 승인 소비 시 활성 탭, 편집기·문서, 리비전, 물리 쪽, 캐럿, 정확한 슬롯과 원문을 대조한다.

수동 편집의 UTF-8 차이 계산, 래퍼의 원자적 본문 외 영역 치환과 기존 Undo를 재사용한다. 엄격한 경로는 저장 글자 모양이 달라지거나 새 텍스트가 한 줄을 넘으면 편집을 복구한다. 기존 수동 경로 동작은 유지한다. 메뉴와 모델 통신은 후속 범위다.

## 재현

Windows GNU Rust 1.93.1, 고정 준비 엔진, 오프라인 캐시, 폐기 프로필을 사용한다.

```powershell
cargo test --no-run --locked --offline -j 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/g124/target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests
```

Cargo가 보고한 시험 실행 파일에 `a025_text_review_preserves_the_exact_story_and_undo_in_both_formats --test-threads=1 --nocapture`를 전달한다.

## 결과

Windows 표적 1개 통과, 실패 0개. HWP·HWPX의 머리말과 꼬리말 각 사례에서 취소, 줄 구분자, 다른 탭, 슬롯 불일치, 페이지 이동, 오래된 리비전을 거절했다. 줄이 넘친 적용은 레이아웃·리비전·Undo를 그대로 유지했다. 승인된 한글 문구는 같은 정의가 쓰이는 첫째·둘째 쪽에서 보였다. 기존 굵기·크기, 같은 쪽의 다른 슬롯과 별도 정의를 둔 다음 구역을 보존했다. 원본 바이트를 비교했고 같은 형식 사본의 재열기 및 한 번 Undo를 확인했다.

혼합 저장 글자 모양·중첩·보호 입력은 기존 A024 래퍼 검사로 제한한다. 이번 표적에서 해당 합성 입력을 별도로 재실행하지 않았다. 운영 모델, 실제 Win32 탭 전환 및 전체 Cargo는 미실행이다.

`build/g124/a025-story-test.log` SHA-256 `541f1a1ea390b69d01cdac216fcc1ea74c844838c36583f075f4a0a6e5fc718c`
