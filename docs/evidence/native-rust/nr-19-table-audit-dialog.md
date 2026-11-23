# NR-19 기관 문서 검사 및 인쇄 대화상자 표적 검증

2026-11-24 · Windows x64 GNU Rust 1.93.1

## 기관 문서 검사

작업 트리의 rhwp-wrap, 편집기 라이브러리, CLI 소스를 캐시의 Windows GNU 의존성으로 다시 컴파일했다. 준비 엔진 매니페스트는 `1bf746d86ab660f6`이며 엔진 패치 253개를 대조했다. 검사에 사용한 CLI의 SHA-256은 `eca57e09f4675352ddf0e3d7d4c483612ec57f19b9dd0a5f03d88fa405638b23`이다. 같은 소스를 복사한 준비 엔진으로 `cargo build --locked --offline --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --bin jueony-doc` 빌드 후 여섯 파일을 다시 검사했다. 결과는 동일했으며 Cargo 바이너리의 SHA-256은 `66224694dbf1fba5251b67568da8590f0721546514563a3f45ea9c5d11d0cd00`이다.

| 파일 쌍 | 첫 쪽 투영 (표 프레임 / 최상위 비병합 셀) | HWP·HWPX 공통 결과 |
| --- | ---: | --- |
| 한영 본문과 혼용 용지 | 0 / 0 | 경고 0건 |
| 중첩 표 1개를 포함한 기존 검사 자료 | 2 / 4 | 바깥 표의 (행 0, 열 0)과 (행 1, 열 0) 사이 수직 겹침 5.3133 DIP |
| 첫 행의 두 칸을 합친 합성 2×2 표 | 1 / 2 | 경고 0건 |

각 파일을 두 번 검사해 같은 JSON을 얻었다. 파일 쌍별로 `source_format` 값을 제외한 JSON이 일치했고 여섯 원본의 SHA-256이 유지됐다. 기존 한영 본문 파일은 `native-cli-pdf-poppler-probe/fixtures`에서, 중첩 표 자료는 `jueony-review-layout-paper-edges-r3-20261122/review-documents/styles/engine-verified/style-deleted-nested`에서 가져왔다. 합성 문서는 빈 문서에 2×2 표를 만든 뒤 `merge_table_cells_native(0, 0, control, 0, 0, 0, 1)`을 적용하고 손실 보고서가 비어 있는 HWP와 HWPX를 각각 저장했다.

```powershell
& $cli inspect $source 1
& $cli audit $source 1
```

`cell_overlap_scope`는 종이에 표시되는 최상위 비병합 본문 셀을 대상으로 한 겹침 검사 범위를 명시한다. 표 프레임 경계 검사는 투영의 중첩 표 프레임도 확인한다. 중첩·병합 셀 자체의 겹침과 텍스트 넘침 검사를 하려면 해당 셀의 경계, 소유 경로, 행·열 병합 범위를 별도 읽기 전용 투영으로 제공해야 한다. 이 검증의 스크립트, 입력 해시, JSON, 로그는 작업 트리의 `build/rhwp-wrap/task13/audit-actual`에 있다. 현재 CLI 단위 테스트 다섯 건도 통과했다.

## 인쇄 대화상자

격리 프로브에서 `--ignored --exact print_dialog::tests::page_order_dialog_accepts_radio_checkbox_and_cancel_clicks`를 실행했다. 실제 Win32 컨트롤을 클릭해 짝수와 역순을 함께 반환하는 경로 및 취소를 확인했다. 테스트는 사용자 선택 대화상자에서 종료되며 프린터 선택이나 스풀을 호출하지 않는다. 로그는 `build/rhwp-wrap/task13/print-probe/dialog-test.log`에 있다.
