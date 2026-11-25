# NR-19 G127 모아보기 출력 용지

기준 `ec4eaad0681293b3817a105dd1c9d78278e495f1`. 기존 미리보기의 2쪽·4쪽 모드에서 A4 세로·가로와 Letter 세로·가로를 선택한다. 기본 A4 세로, 1쪽 보기, 프린터 명령, 범위·순서는 기존 동작을 유지한다. 용지 선택은 미리보기 세션에만 적용된다. 화면과 PDF가 공용 `NUpLayout`을 사용하고, PDF 저장 작업은 파일 선택창을 열 때의 용지와 방향을 고정한다. 기존 16 DIP 간격을 유지한다. 출력 여백 선택은 후속 범위다.

## 재현과 결과

Windows GNU Rust 1.93.1과 작업트리 전용 256패치 캐시를 사용했다. 전체 앱 링크 대신 실제 인쇄 미리보기·파일 대화상자·래스터·PDF 코드를 포함하는 작은 시험을 별도로 링크했다. 아래 필터는 기존 앱 시험 바이너리에서도 재현 가능하다. 매트릭스에는 `JUEONY_G127_OUTPUT`에 기존 합성 `letter-landscape.hwp`, `letter-landscape.hwpx`와 두 형식에서 만든 입력 PDF를 둔다. 출력은 별도 새 경로에 생성된다. Win32는 폐기용 프로필과 비활성 데스크톱을 사용한다.

```powershell
cargo check --locked --offline -j 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/g124/target --bin jueony-editor-native --tests --features native-isolated-desktop-tests,model-loopback-tests
# 시험 실행 파일에서 각 필터에 --ignored --test-threads=1 --nocapture 전달
# g127_letter_landscape_uses_selected_sheet_in_both_formats
# print_preview::tests::owned_preview_navigates_a_real_two_page_pdf
```

경량 PDF·배치 10개 통과. 양형식 Letter 가로 PDF의 2쪽과 4쪽 출력에서 MediaBox 792×612pt, 역순 5→3→1 및 마지막 빈 슬롯과 원본 보존을 확인했다. 같은 입력 PDF, 순서, 모드에서 `ec4eaad0`의 기존 A4 세로 출력과 새 기본값의 PDF 바이트가 일치했다. 실제 Win32 합성 표적 1개 통과. 2쪽 보기에서 Letter 가로를 선택한 후 실제 저장창을 취소해 파일과 내보내기 작업이 생기지 않는 것을 확인했다. 같은 선택을 유지한 4쪽 보기의 저장은 Letter 가로 MediaBox를 기록했다.

- `build/g124/g127-stock-harness.log` SHA-256 `7260759c0a20fad71ff8cd7399d1253421b6f2bc3db185c84fdb587d758f784a`
- `build/g124/g127-stock-ui-test.log` SHA-256 `e8308f9539f88e5918e97c41ebb389bdec5d107f7ae5a52ce4347d869fa43087`
- 오프라인 앱·시험 타입 검사 통과. `build/g124/g127-stock-type-combined.log` SHA-256 `12459dc0ce19a54a35e8e1de4f28713ba37f0d2a898592395b133c7c230f2fda`

정규 앱 전체 링크, 물리 프린터와 스풀러는 미실행이다.
