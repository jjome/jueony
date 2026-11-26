# NR-12 G044 실제 Win32 표 보호 대조

기준 `17ffc01ef6683841c2c8994eeb12e3f596c28504`, 후보 `refs/heads/codex/g044-win32-protection-17ffc01ef`. 기존 [보호 계약](../../86-ai-table-protection.md)의 네이티브 대표 범위를 대조했다.

| 기준 | 선행 Windows 근거 | 이번 표적 |
| --- | --- | --- |
| 읽기 전용 원본·파일 교체·업무 보호 | [A035](nr-12-g044-a035-agent-protection.md), [A036–A038](nr-12-g044-a036-a038-grid-protection.md), [G123](nr-12-g123-g044-b03e1ca7.md) | 기존 사례와 A033의 읽기 전용 전환 후 메뉴 요청 및 이미 준비한 검토의 적용 거절 |
| 위조 입력·다른 소유자 | A035 좌표·리비전 주입, G123 선택·파일·탭 변경 | A033 슬롯 외 좌표를 양형식에서 거절. 바이트가 같은 다른 탭의 같은 좌표에 앞 탭의 검토를 직접 대입하고 검증·적용과 지연된 WinHTTP 결과를 거절 |
| 보호 이웃 | A035–A038 전체 표의 구조 변경 거절, G123 영향받는 축의 거절, [N005](n005-hwp-2x1-95c45d6aa.md) 보호 대상 거절 | A033 선택한 보호 셀과 잠긴 표 거절, 보호 이웃 옆의 비보호 셀 굵기만 바꿔 보호·원문·렌더된 서식과 격자 유지 |

A033 모델 메뉴의 기존 대상 확인은 크기 변경용 격자 조회를 사용했다. 이 조회는 보호 셀 하나라도 있는 표 전부를 거절한다. 크기 변경에는 올바른 정책이지만, 보호 이웃을 변경하지 않는 글자 서식 요청도 입력창 전 차단했다. 검수에서는 합성 보호 이웃의 첫 Win32 메뉴 호출에서 입력창이 뜨지 않아 종료 코드 101이었다. 당시 함께 실행한 A035·A036·A037·A038·G123·N005 6개는 모두 종료 0이었다.

글자 서식 검토가 현재 셀을 포착하고, 한 쪽 2×2의 실측 표와 셀 격자를 사본 편집 전후에 비교하도록 변경했다. 준비·검증·적용은 같은 문서·리비전·페이지·셀·파일 지문을 대조하며 현재 파일의 읽기 전용 속성도 확인한다. 래퍼는 선택한 보호 셀과 잠금 또는 크기 보호가 있는 표를 거절하며, 편집 트랜잭션의 원래 모델·리소스 보존 검사를 유지한다. 구조 편집과 크기 편집에는 기존 격자 크기 경로를 사용한다.

## 재현

Windows GNU Rust 1.93.1, 준비 엔진 256패치 `2d33cc40da36477e`의 오프라인 캐시를 사용한다. `build/rhwp-wrap/a033-cell-bold/g044-17ffc01ef`의 `build.ps1`로 래퍼와 제품 라이브러리 및 Win32 테스트를 만들고, 필요한 경우 `relink.ps1`로 Win32 테스트 바이너리만 다시 링크한다. `run.ps1`은 테스트별 폐기 프로필, 별도 데스크톱, 합성 WinHTTP로 아래 필터를 `--nocapture --test-threads=1 --include-ignored`로 실행한다.

- `native_openai_a033_cell_bold_release_menu`
- `native_openai_a035_simple_row_menu`, `native_openai_a036_simple_column_menu`
- `native_openai_a037_empty_row_delete_menu`, `native_openai_a038_empty_column_delete_menu`
- `native_table_cell_size_modal_guards_target_and_preserves_units_in_both_formats`
- `native_openai_n005_hwp_2x1`

실제 계정·외부 제공자, 정규 설치본, 한글 2024, OS ACL 생성, 중첩·특수 표의 모든 편집 기능은 이 근거의 범위 밖이다.

## 실행 결과

구현 `e0767e90d29ff098f5d2e162766e3efb2d693c8d`. 마지막 단일 Win32 링크는 가용 4,480,942,080 바이트에서 시작해 종료 0이었다. 최종 Win32 7개 표적은 모두 종료 0이었다. A033 두 형식에서 차단 후 원본 바이트·개정·Undo 무변경, 비보호 셀 정상 적용 후 같은 형식 재열기, 보호 셀의 편집 거절 및 렌더된 원문과 서식 유지, 단일 Undo를 확인했다. 위조 사례는 localhost 응답의 슬롯 외 좌표와 실제 Win32에서 다른 문서에 앞 검토를 대입한 경우다. 레거시 WASM의 editable 힌트 자체는 별도 경로다.

| 원시 산출물 | SHA-256 |
| --- | --- |
| g044-window.exe | `e74c188b978c56218b8e5ba9fcc488e3c67851627a1c69349a7348fe56c97cae` |
| final-link.log | `feebd0fddb28e43bd1d8a749298e9b9d88591bc6ce482aff5ec1ddaf0b512799` |
| final-result.log | `a09e3b20873118c238d1ce042850f3e0de759dfd2ee86e92e6fcae752ce7eba9` |
| native_openai_a033_cell_bold_release_menu.log | `98707ea9cc61485395fb64ccc17658eb0deff03965096b20ed4c5bab0299985c` |
| baseline-a033.log | `a211c17ffb5f95d27fe46a6b4f2a567f49308d573850b8b509bcf705a0ecfc30` |
