# NR-24 B135 평면 표 셀 비교

기준 `a3b135208d6e4b89e66da6c1bfab1edffc67651a`. 기존 파일 비교에서 본문 결과 뒤에 선택적으로 셀 결과를 표시한다. [비교 범위와 한도](../../../apps/editor-native/.dosa/document_compare.md)를 따른다.

```powershell
cargo test --locked --offline -j 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/g124/target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests comparison_text::tests:: -- --test-threads=1 --nocapture
```

독립 Windows GNU Rust 1.93.1 캐시와 엔진 `2d33cc40da36477e` 256패치에서 **2개 통과, 실패 0개**. HWP 기준과 HWPX 비교 파일의 2×2 표에서 2행 1열의 빈 값과 한글·이모지 입력을 비교했다. 보호 셀 또는 다른 부모 문단의 표는 생략됐다. 두 파일의 원본 및 비교 전후 재인코딩 바이트, 열린 문서 버전과 Undo를 보존했고, 비교 문서를 닫았을 때 기존 결과 검증이 실패했다. 기존 본문 표시 회귀도 통과했다. 실제 메뉴 클릭과 전체 시험 모음은 미실행이다.

`build/g124/b135-flat-test.log` SHA-256 `3abec4b6d35a042c4c0dc9dff931b06ff9c88052c5b3bc7f18a70930cf5a8d11`

## 표 합산 한도 회귀

표 셀을 합산할 때만 한도를 넘으면 본문 비교와 Unicode 스칼라 변경 범위를 반환하고, 양쪽 패널에 표 생략 사유와 초과 문서 방향을 표시한다. 본문 자체의 한도 오류는 유지한다.

전체 앱 링크 없이 같은 Windows GNU 오프라인 캐시에서 `cargo check --locked --offline -j 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/g124/target --tests`가 통과했다. 실제 비교·표시 소스를 포함하고 합성 읽기 포트를 사용한 경량 `rustc --test` 실행 2개가 통과했다. 낮춘 예산에서 양방향 표 초과, Unicode 본문 범위 보존, 본문 자체 초과 오류, 정상 표 결과와 표시 문구를 대조했다. 이전에 링크한 HWP/HWPX 정상 표 및 본문 표적 2개를 다시 실행했다. 새 앱 바이너리에서의 양형식 실행은 미검증이다.

- `build/g124/b135-budget-harness.log` SHA-256 `54576c8d148a960b38efda4bf7d696c40f5c0885cf867a61cee4a7eeca1752b5`
- `build/g124/b135-budget-existing.log` SHA-256 `34b3ec23b2f72819eb18ce78f6bfb8bc11f4603000b1067d987080ab5d70f9a1`
- `build/g124/b135-budget-type.log` SHA-256 `1f698a24ec17a1cda3884d24eff2fb7fa626db7fe5840a1eaeec03617c67309e`
