# NR-22 단일 연결 XLSX 추출·인용 포트

기준 `38e29cd18463488cf463bcd682ee602237bcfb29`. `ExcelReference::attach_registered`는 현재 업무에서 명시 연결한 XLSX를 기존 읽기 전용 포트로 열고 기존 통합 문서 추출기에 전달한다. 사용자가 정한 표시명을 인용에 사용한다. 셀 또는 승인 데이터를 읽을 때 업무·채팅, 연결의 업무 개정, 파일 ID 및 SHA-256을 확인한다.

합성 검사에는 `현행!B1` 값 `48000.00`, UTF-8 범위 `0..8`, 표시명, 업무 전환과 복귀 뒤 이전 승인 거절, 동일 바이트 교체와 연결 해제 거절, 원본 바이트 보존을 넣었다. Windows GNU Rust 1.93.1 및 기존 캐시로 전체 네이티브 라이브러리 테스트를 `rustc --emit=metadata`로 타입 검사했다. 로그는 `build/nr22-linked-xlsx/result.log`다. 테스트 실행과 제품 선택창·원본 확인 버튼 연결은 후속 범위다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --lib registered_excel_reference_preserves_selected_cell_and_rejects_old_approval
```

통합 기준 `e6cf0c9a488828e9473eb08ef576c685b101b69a` 위의 포트 `f1888045f849bdc5fbedd1d75b4686e32d3a28a7`를 Windows GNU 독립 하니스에서 실행했다. 해당 Rust 테스트와 기존 XLSX 시료 모듈을 가져와 현재 네이티브 라이브러리에 링크했다. `build/nr22-xlsx-exec/harness.exe registered_excel_reference_preserves_selected_cell_and_rejects_old_approval --test-threads=1 --nocapture`는 1건 통과, 0건 실패, 0.14초였다. 시트·셀·발췌 범위, 읽기 전용 원본, 이전 승인 거절을 확인했다. 로그 SHA-256 `a3fbdb2a32c915202d2e3546da4780dfcece3d183e038c2ea60be512fbcded52`. 전체 앱 링크와 공급자 호출은 없었다.
