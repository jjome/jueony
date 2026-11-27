# NR-23 R11 · 네이티브 v1과 브라우저 v1의 호환 범위

기준 `212e694ba9f5c4052591ee544cd1bb8be590375d`. 마이그레이션 R11 행과 계획 NR-23을 정규 소비자에 대조했다.

| 조건 | 코드와 기존 실행 근거 |
| --- | --- |
| 네이티브 v1 | `MacroStore::preview_definition_export`, `import_definition_export`, `load_recording`의 업무 격리와 스키마 검사, 기존 정의 및 선택 치환·문자열 대량 치환 레시피를 검증했다. [양형식 Windows 6개 표적](nr-23-r11-native-v1-compat.md) |
| 대상 유일성과 Undo | 기록된 선택 치환은 같은 문구가 두 번 있어도 정확한 문단·바이트 범위를 요구한다. 문자열 치환은 대상 0/1/2건을 구분하고 사용자가 승인한 대량 치환을 한 개정·한 Undo로 적용한다. [v1 대상·편집 대조](nr-23-r11-native-v1-compat.md) |
| 실행 소유권 | `DocumentMacro::stage`는 별도 `Jueony`에서 기존 공개 문서 편집 호출로 양식을 준비한다. `BusinessForm`은 승인 뒤 사본으로 저장한다. 검수한 매크로 소비 경로는 엔진을 직접 구동하지 않는다. [파일 양식 제품 검증](nr-23-r11-native-v1-compat.md) |

원래 R11의 7종은 로컬 이력 `e08edccb3:apps/editor/src/modules/automation/domain/commands.ts`의 `create_document`, `replace_body_text`, `delete_body_text`, `insert_body_paragraphs`, `format_characters`, `format_paragraph`, `create_table`이다. 이 계약은 `version / operations / anchors` 템플릿에서 유일한 앵커를 해석해 실행한다. 현재 네이티브 v1 가져오기가 읽는 `schema / workspace / definitions`와는 구조가 다르다. 네이티브의 개별 편집 기능과 기존 v1 시험을 브라우저 v1의 7종 일괄 가져오기·재생 증거로 합산할 수 없다. G088/N038 확장은 이 비교 범위 밖이다.

추가 exact는 기존 정의가 들어 있는 합성 업무에서 원래 브라우저 v1 구조의 한 명령 템플릿을 네이티브 미리보기에 전달한다. `CorruptSnapshot` 거절과 기존 정의 및 원본 JSON의 바이트 보존을 확인한다. 제품 동작 변경은 없다.

```powershell
& $libTestExe --exact macro_store::tests::r11_browser_v1_template_is_not_a_native_v1_definition --nocapture
```

`git diff --check`를 통과했다. 새 exact의 Cargo·링크·HWND 실행은 하지 않았다.
