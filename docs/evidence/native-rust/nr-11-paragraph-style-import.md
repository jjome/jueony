# NR-11 N011 문단 스타일 가져오기

`Jueony::import_paragraph_style(target_version, source_bytes, source_style_id, name)`는 HWP/HWPX 원본에서 문단 스타일 하나를 읽고 대상의 새 선언 ID와 리비전을 반환한다. 대상 버전을 먼저 검사한다. 대상에 같은 이름이 있거나 원본 선언 ID가 유효하지 않으면 편집을 거절한다.

대상에 이미 있는 선언 중 언어별 글꼴 레코드와 일치하는 정의를 찾아 참조 ID를 바꾼다. 탭 정의도 같은 방식으로 매핑한 뒤, 매핑된 참조를 포함하는 기존 문단·글자 모양을 찾아 새 스타일에 연결한다. 테두리 참조는 같은 ID의 이미지 없는 레코드가 일치해야 한다. 가져오기는 정의 한 개를 추가하는 편집이며 현재 본문과 직접 서식에 적용하는 작업은 기존 스타일 포트에서 별도로 실행한다.

현재 검증 범위는 HWP→HWP 및 HWPX→HWPX다. 일치하는 리소스가 없거나 번호·글머리표, 임베디드 글꼴, 이미지 테두리가 필요한 정의는 거절한다. 새 리소스 복사, 교차 형식 호환성 검증 및 스타일 내보내기는 후속 범위다.

## 재현 명령

```powershell
cargo test --offline --locked --manifest-path engine/rhwp-wrap/Cargo.toml --lib paragraph_alignment
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --test native_paragraph_style_import
```

기존 고정 Windows GNU 엔진과 의존성 캐시로 현재 소스를 직접 빌드했다. `build/rhwp-wrap/style-import-wrapper-tests.exe paragraph_alignment --nocapture` **9건 통과**. 한글 글꼴, 탭, 문단·글자 모양 ID가 충돌하는 대상을 두 형식에서 저장·재열어 참조를 확인했다. 없는 글꼴과 중복 이름 거절 뒤 대상 리소스 상태가 같았다.

`build/rhwp-wrap/style-import-editor-tests.exe --nocapture` **1건 통과**. 각 형식에서 원본 선언 ID 및 오래된 대상 리비전 거절, 새 선언 적용과 기존 정렬·부분 밑줄 유지, Undo 후 편집 직전 내보내기 바이트와 일치, Redo 후 선언 복구를 검사했다.

## 기존 Win32 생성→적용 인계

생성 메뉴 후보 `74d74d19`와 독립 팝업 검수 `1b904136`의 결과는 생성 증거 문서에 있다. 취소, 잘못된 이름 및 중복, 팝업 도중 대상 범위 변경, 잘못된 선언 ID, 오래된 리비전에서 리비전 또는 이력의 무변경을 검사했다. 실제 팝업으로 새 스타일을 다른 문단에 연결한 뒤 양형식 재열기와 두 단계 Undo/Redo를 검사했다. [생성·팝업 증거](nr-11-create-paragraph-style.md)

## Win32 독립 경로

**편집 → 문단 스타일 가져오기**의 최종 후보 명령 ID는 `1521`이다. 원본 HWP/HWPX의 전체 경로를 입력하고, 기존 Win32 스타일 팝업에서 원본 선언을 선택한 뒤 대상 문서에서 쓸 이름을 입력한다. 원본은 읽기 전용으로 열고 일반 파일의 입력 크기를 64 MiB로 제한한다. 원본 스타일 목록과 이식에 동일한 바이트를 사용하며, 적용 직전 대상 버전을 다시 검사한다.

격리 Windows 데스크톱의 `import_body_style_menu_preserves_source_and_target_history`에서 두 형식을 각각 실행했다. 원본의 언어별 글꼴 선언 ID를 교환하고 원본의 참조도 맞춰 의미를 보존했다. 대상의 기존 숫자 ID가 다른 글꼴을 가리키는 경우에도 가져오기가 성공했다. 필요한 글꼴 정의가 없는 원본, 없는 파일, 중복 이름, 경로 창 취소 및 이름 창 취소는 리비전을 증가시키지 않았다. 성공 후 저장·재열기와 한 번의 Undo에서 대상의 본문 스타일·정렬·부분 밑줄, 정상 및 거절 원본의 바이트 불변을 확인했다.

`build/rhwp-wrap/style-import-win32-tests.exe --nocapture --test-threads=1 import_body_style_menu body_style_creation_and_popup_application`은 **2건 통과, 0건 실패**였다. 실행 로그는 작업 트리의 `build/rhwp-wrap/style-import-win32.log`에 있다. 이 후보는 담당 브랜치의 `43e2fe93`에서 검증했으며 main의 `ea639b9e`는 메뉴 ID 확인에 사용했다.

## 395cc334 교차 형식 검수

대상 본문의 보조 평면 문자 📝를 UTF-16 범위 `2..4`로 선택한 상태에서 원본 경로 창을 취소하거나 스타일을 가져온다. 선택, 기존 스타일 연결, 정렬 및 부분 밑줄을 확인하고 두 대상 형식으로 저장·재열기한다.

같은 형식 두 조합은 일치 리소스로 이식된다. 교차 형식 두 조합의 테스트 원본은 대상의 정의와 일치하지 않아 리소스 오류로 거절되어야 한다. 이 검수는 교차 형식에서 정의가 같다는 가정을 하지 않으며, 기존 리비전·대상 서식과 원본 바이트의 보존을 검사한다.

고정 Windows GNU 캐시로 `395cc334` 병합 후보를 빌드했다. `build/rhwp-wrap/style-import-395-final.exe --nocapture --test-threads=1 import_body_style_menu body_style_creation_and_popup_application` 결과는 **2건 통과, 0건 실패**였다. 네 형식 조합은 가져오기 테스트 하나에서 실행된다. 로그는 `build/rhwp-wrap/style-import-cross-win32.log`에 있다.

## 2e189336 메뉴 합류

메뉴 생성 및 `WM_COMMAND` 해석 테스트가 그림 크기 `1516`, 다단 설정 `1517`, 바탕쪽 `1518`, 스타일 가져오기 `1519`의 존재·고유성 및 정확한 연결을 검사한다. 이전 가져오기 후보의 `1517`은 다단 설정에 배정됐다.

고정 Windows GNU 캐시로 빌드한 `build/rhwp-wrap/style-import-2e189336-tests.exe`에서 다음 필터를 실행했다.

```powershell
build/rhwp-wrap/style-import-2e189336-tests.exe --nocapture --test-threads=1 import_body_style_menu body_style_creation_and_popup_application win32_menu_ids_match_only_genuine_menu_commands section_columns_dialog_discovers master_page_menu_edits native_selected_png_resize_modal native_selected_png_placement_modal native_inline_picture_highlight_restores
build/rhwp-wrap/style-import-2e189336-tests.exe --nocapture --test-threads=1 section_columns_dialog_discovers
```

첫 실행은 **7건 통과, 1건 실패**였다. 다단 대화상자는 본문 검사 후 격리 데스크톱 종료의 `CloseDesktop`에서 실패했으며, 같은 바이너리의 단독 재실행은 **1건 통과, 0건 실패**였다. 메뉴 ID, 스타일 생성/적용/가져오기, 바탕쪽 편집·제거, 그림 크기·배치 재열기 및 그림 선택 복원은 첫 실행에서 통과했다. 로그는 각각 `build/rhwp-wrap/style-import-2e189336-win32.log`, `build/rhwp-wrap/style-import-2e189336-columns-retry.log`다.

## 01 통합용 ID 재배정

로컬 01 브랜치 `ab7a0af0` 및 main에서 수식 검사상이 `1519`를 사용한다. 07의 수식 검사 후보는 `1520`을 사용한다. 로컬 브랜치의 메뉴 선언을 확인한 결과 `1521`이 비어 있어 가져오기를 이 번호로 이동했다.

| Win32 원본 → 대상 | 검증 결과 |
| --- | --- |
| HWP → HWP | 일치하는 리소스 재매칭 성공, 저장·재열기 및 Undo 확인 |
| HWPX → HWPX | 일치하는 리소스 재매칭 성공, 저장·재열기 및 Undo 확인 |
| HWP → HWPX | 시험 원본의 리소스가 일치하지 않아 거절 |
| HWPX → HWP | 시험 원본의 리소스가 일치하지 않아 거절 |
| 필요한 글꼴이 없는 원본 | 네 조합 모두 거절 |

리소스가 일치하지 않을 때 Win32는 “대상 문서에서 원본 스타일에 맞는 리소스를 확인할 수 없습니다.”를 표시한다. 검사 대상 선택과 리비전이 유지됐고 저장·재열기 시 기존 본문과 직접 서식 및 스타일 연결을 확인했다. 정상·거절 원본의 바이트도 확인했다.

`build/rhwp-wrap/style-import-1521-tests.exe --nocapture --test-threads=1 win32_menu_ids_match_only_genuine_menu_commands import_body_style_menu`를 격리 데스크톱에서 실행해 **2건 통과, 0건 실패**를 확인했다. 로그는 `build/rhwp-wrap/style-import-1521-win32.log`에 있다.
