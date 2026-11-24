# NR-12 A006·A007 / G043 표 제목행과 쪽 나눔

기준 main은 `86798a66`이다. 본문 표의 셀을 선택한 뒤 **표 제목행 및 쪽 나눔** 메뉴에서 표 맨 위 연속 제목행 수, 다음 쪽 제목행 반복, 나누지 않음·셀 단위·행 단위를 읽고 변경한다. 기존 래퍼의 표 속성 매핑과 원자적 검증을 사용한다. 창을 여는 시점의 문서 버전·쪽·선택을 적용 직전에 비교한다. 같은 설정을 다시 제출하거나 취소하면 이력을 추가하지 않는다.

래퍼가 편집을 허용하는 일반 본문 표만 적용 대상이다. 불연속 제목행은 읽기 단계에서 거절한다. 래퍼의 복합 격자·지원하지 않는 앵커·원본 보존 제한과 제목행 전체 반복 거절을 유지한다. 중첩 표와 반복 표시본의 좌표는 별도 편집 대상으로 받지 않는다. Agent 도구와 매크로에는 이 작업을 노출하지 않았다.

격리 Win32 시험은 두 형식에서 기존 설정 읽기, 취소, 단일 Undo/Redo, 저장·재열기, 쪽 경계 양쪽의 두 제목행 표시와 원본 바이트를 검사한다. 같은 시험의 공개 포트 구간에서는 세 가지 쪽 나눔 모드의 직렬화, 동일 설정의 이력 보존, 범위 밖 제목행의 거절을 확인한다.

첫 재실행에서 HWPX 로드 모델의 `common.attr`이 네이티브 속성 호출로 바뀌었다. 래퍼는 쪽 나눔 호출 전의 값을 보존하고 기존 표·구역·리소스 지문을 그대로 검증한다. 준비 소스 ID는 `51a97fdb577378f1`이며 기준의 패치 254개 해시와 일치했다. 준비 Windows release 캐시로 빌드한 최종 실행에서 새 메뉴, 메뉴 ID 및 일반·병합·중첩 분할 제목행 회귀 5건이 통과했다. 로그는 `build/rhwp-wrap/table-pagination/win32-final.log`와 `prepared.log`다. 전체 Cargo 시험과 독립 한컴 한글 검수는 실행하지 않았다.

```powershell
cargo test --release --locked --offline --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/editor-table-qa --bin jueony-editor-native --features native-isolated-desktop-tests -- --include-ignored --test-threads=1 native_table_pagination_menu_cancels_applies_and_reopens_both_formats win32_menu_ids_match_only_genuine_menu_commands window_split_table_test
```
