# NR-04 작업 12 · G110 혼합 Unicode 문단 선택 검증

기준 `469692cf067bbdbe42857a356ee5a6a39491faee`. Shift+Home/End의 시각 줄 경계와 단일 구역 Ctrl+Shift+Home/End, 같은 구역의 여러 문단 복사는 기존 지원 범위다. 이번에는 문단 경계 읽기·조판 시험을 한글·라틴 문자·보조 평면 이모지가 섞인 본문으로 보강했다.

합성 HWP·HWPX의 단일 구역과 다중 구역 파일 각 한 개에서, 같은 구역의 선택을 `한A🙂\r\n\r\n끝`으로 정확히 읽고 강조 조각에서 이모지를 포함한 UTF-16 단위 5개를 확인했다. 이모지 내부의 UTF-8 바이트 위치와 구역을 넘는 범위는 읽기·조판 모두 거절했고 디스크 원본을 보존했다.

```powershell
cargo test --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --lib --offline --locked -j 1 editing::body_paste::tests::body_span_plain_text_matches_painted_fragments_in_both_formats -- --exact --nocapture --test-threads=1
```

Windows GNU Rust 1.93.1, 기존 LLVM MinGW와 엔진 `2d33cc40da36477e`(256패치), 전용 캐시를 재사용했다. 종료 코드 0, 1건 통과, 0실패, 235건 필터링. 새 HWND 링크나 실클립보드 시험은 하지 않았다. 로컬 `build/nr17-restart-2e837f77/g110-mixed-unicode-469692cf0.log` SHA-256 `655032d82bba980ac69eac5b494fe324ee7cd37500a19ca41717b5299b25ecd0`.
