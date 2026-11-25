# NR-24 B135 평면 표 셀 비교

기준 `a3b135208d6e4b89e66da6c1bfab1edffc67651a`. 기존 파일 비교에서 본문 결과 뒤에 선택적으로 셀 결과를 표시한다. [비교 범위와 한도](../../../apps/editor-native/.dosa/document_compare.md)를 따른다.

```powershell
cargo test --locked --offline -j 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/g124/target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests comparison_text::tests:: -- --test-threads=1 --nocapture
```

독립 Windows GNU Rust 1.93.1 캐시와 엔진 `2d33cc40da36477e` 256패치에서 **2개 통과, 실패 0개**. HWP 기준과 HWPX 비교 파일의 2×2 표에서 2행 1열의 빈 값과 한글·이모지 입력을 비교했다. 보호 셀 또는 다른 부모 문단의 표는 생략됐다. 두 파일의 원본 및 비교 전후 재인코딩 바이트, 열린 문서 버전과 Undo를 보존했고, 비교 문서를 닫았을 때 기존 결과 검증이 실패했다. 기존 본문 표시 회귀도 통과했다. 실제 메뉴 클릭과 전체 시험 모음은 미실행이다.

`build/g124/b135-flat-test.log` SHA-256 `3abec4b6d35a042c4c0dc9dff931b06ff9c88052c5b3bc7f18a70930cf5a8d11`
