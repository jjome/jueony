# NR-12 G122 수동 표 계산과 원본 확인

기준 `4bfa890eb83ed99d8e67b0112f6abaee03a664fc`. 기존 Win32 메뉴 1070에서 정수·소수 1자리·소수 2자리와 천 단위 쉼표를 독립적으로 선택할 수 있다. 계산 대상은 같은 편집기와 개정의 현재 쪽 및 셀 주소에 묶는다. 적용 직전에 탭과 업무 보호, 파일 바인딩, 읽기 전용 속성을 확인한다. 기존 왼쪽 저장 수식 갱신에 같은 대상 검사를 적용한다.

격리 Win32의 각 형식에서 A1에 저장된 `2`와 `=A1+1232.46`을 사용해 B1의 여섯 표시 조합을 직접 메뉴로 검증한다. 취소 후 버전, 정상 적용 후 같은 형식 사본 재열기, A1과 C1 보존, 단일 Undo를 비교한다. 미리 본 뒤 선택을 바꾸거나 Windows 공유 없이 파일을 열거나 동일 바이트의 다른 파일로 바꾸면 성공 안내와 편집·Undo가 생기지 않아야 한다. 원본 바이트는 계속 비교한다.

계산을 적용한 뒤 합성 원본에 공유 잠금을 잡고 실제 파일 저장 흐름을 호출한다. 오류 대화상자가 뜨고 저장이 실패로 반환되는지, 디스크 원본과 미저장 개정이 그대로인지 확인한다. 잠금을 해제하고 같은 형식 새 사본 저장 및 재열기를 이어서 검사한다.

수동 계산은 결과 문자열을 셀에 입력한다. 수식 채우기에서 저장되는 식, 표시값을 다시 계산하는 미리보기, 지원되는 HWPX 왼쪽 저장 SUM 필드를 별도 승인으로 갱신하는 동작은 별개다. 이번 HWP 시험은 왼쪽 식을 불러와 현재 셀의 표시값을 다시 계산한다. HWP의 저장 필드 직접 갱신, 원문·필드·셀 구조의 임의 확장이나 자동 재계산은 지원 범위로 잡지 않는다.

## 재현

[기존 오프라인 Win32 빌드 옵션](nr-12-g123-g044-b03e1ca7.md#재현)과 준비 엔진 `2d33cc40da36477e` (256패치), 합성 파일 및 폐기용 프로필을 사용한다.

- `native_g122_calculation_menu_formats_and_late_source_guard --ignored --test-threads=1 --nocapture`
- `native_table_calculation_modal_round_trip --ignored --test-threads=1 --nocapture`
- `native_table_overflow_keeps_calculation_and_formula_dialogs_open --ignored --test-threads=1 --nocapture`
- `native_formula_fill_menu_opens_and_saves_both_formats --test-threads=1 --nocapture`

시스템 ACL, 정규 설치본, 한글 2024, 실제 사용자 환경과 외부 계정은 범위 밖이다.

## 결과

오프라인 빌드와 Win32 표적 4개가 종료 코드 0을 반환했다. HWP·HWPX에서 6가지 표시 조합과 저장 실패 뒤 재시도, 동형식 재열기, 단일 Undo 및 원본 보호를 확인했다. 범위 오류는 모달을 닫지 않았으며 기존 수식 채우기와 의도적으로 분리된 저장 수식 재계산도 통과했다. 모달 회귀의 비활성 데스크톱이 정리 시 `ERROR_BUSY`를 반환했으며 격리 작업자 종료로 핸들이 해제됐다.

테스트 바이너리 SHA-256은 `40c4a0941e69772c2c73a128e79727238af290dcd8defcc49ed205b69eda3634`이다. 로그는 `build/rhwp-wrap/a031-a032`에 있다.

- `g122-verified-build.log` SHA-256 `858892ff69f90d69589a00785cf10a37ac97b0a0159c08cc2aae2977cda4de6e`
- `g122-verified-native_g122_calculation_menu_formats_and_late_source_guard.log` SHA-256 `1be95bba7977061eaef1aaf50fbf60b0d1c966011bc6e8f1c8bd114435b06526`
- `g122-verified-native_table_calculation_modal_round_trip.log` SHA-256 `e53f29d88a7f8ca095f12de63a09b0c5bd4f2cf765a23c5e93a00e4b061fbb72`
- `g122-verified-native_table_overflow_keeps_calculation_and_formula_dialogs_open.log` SHA-256 `0e6c4c3cbd46f0ee2779d3d3184350bd8e5f190cded268d6620ba908393ab16f`
- `g122-verified-formula-fill.log` SHA-256 `dc804fca5db376dab1c5ce329d6df4aa0bcbca5db30d2ac000cc9f1ce8a2f61e`
