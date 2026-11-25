# NR-19 G127 미리보기 중복 범위

기준 `6f4e55d3721329c483edc9b761da963f3e3509a3`. 같은 10만 쪽 범위를 351번 입력하면 기존 파서는 UI 스레드에서 3,510만 개의 쪽 번호를 방문한다. 새 파서는 이미 처리한 반열린 구간을 합쳐 새 쪽만 열거한다. 입력 순서와 첫 등장만 남기는 계약을 유지하고, 홀짝 필터와 역순 처리는 기존 출력 포트에 맡긴다. 모아찍기 PDF의 기존 10만 쪽 상한을 파서에서도 적용해 상한을 넘는 범위가 벡터를 확장하기 전에 거절한다. 이 상한은 홀짝 선택 전에 입력한 고유 쪽 수에 적용된다.

## 재현

Windows GNU Rust 1.93.1, 기존 256패치 엔진 캐시, 폐기 프로필을 사용한다.

```powershell
cargo test --no-run --locked --offline -j 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/g124/target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests
```

시험 바이너리에서 `preview_page_list_`와 `g127_overlapping_ranges_keep_approved_reverse_even_order_in_pdf`를 각각 필터로 사용한다. 합성 PDF 시험은 중복이 섞인 명시 입력 순서를 짝수·역순으로 바꾼 뒤, 2쪽과 4쪽 모아찍기의 픽셀 순서와 빈 슬롯을 검증한다. 물리 출력과 스풀러를 사용하지 않는다.

## 결과

오프라인 앱 시험 바이너리 링크 성공. 합성 PDF 표적 1개 통과, 실패 0개. 별도 Rust 시험 바이너리에는 같은 파서 소스를 사용했으며 범위 시험 2개와 6쪽 문서의 가능한 범위 세 개 조합 9,261건을 기존 첫 등장 계약과 대조하는 시험 1개가 통과했다. 실제 메뉴 조작과 전체 Cargo 검사는 미실행이다.

- `build/g124/g127-range-parser.log` SHA-256 `124156acd8cc7acee9e017d96ce203202e63d183809421c7ae1d865a31914988`
- `build/g124/g127-range-pdf.log` SHA-256 `a08c179d91150c0fd20f5c24a8298b04f6e520e9cfae31415a8ae333a4ffdf2d`
