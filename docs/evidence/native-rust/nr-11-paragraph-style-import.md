# NR-11 N011 문단 스타일 가져오기

`Jueony::import_paragraph_style(target_version, source_bytes, source_style_id, name)`는 HWP/HWPX 원본에서 문단 스타일 하나를 읽고 대상의 새 선언 ID와 리비전을 반환한다. 대상 버전을 먼저 검사한다. 대상에 같은 이름이 있거나 원본 선언 ID가 유효하지 않으면 편집을 거절한다.

대상에 이미 있는 선언 중 언어별 글꼴 레코드와 일치하는 정의를 찾아 참조 ID를 바꾼다. 탭 정의도 같은 방식으로 매핑한 뒤, 매핑된 참조를 포함하는 기존 문단·글자 모양을 찾아 새 스타일에 연결한다. 테두리 참조는 같은 ID의 이미지 없는 레코드가 일치해야 한다. 가져오기는 정의 한 개를 추가하는 편집이며 현재 본문과 직접 서식에 적용하는 작업은 기존 스타일 포트에서 별도로 실행한다.

일치하는 리소스가 없거나 번호·글머리표, 임베디드 글꼴, 이미지 테두리가 필요한 정의는 거절한다. 새 리소스 복사는 후속 범위다.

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

**편집 → 문단 스타일 가져오기**의 통합 명령 ID는 `1521`이다. 원본 HWP/HWPX의 전체 경로를 입력하고, 기존 Win32 스타일 팝업에서 원본 선언을 선택한 뒤 대상 문서에서 쓸 이름을 입력한다. 원본은 읽기 전용으로 열고 일반 파일의 입력 크기를 64 MiB로 제한한다. 원본 스타일 목록과 이식에 동일한 바이트를 사용하며, 적용 직전 대상 버전을 다시 검사한다.

격리 Windows 데스크톱의 `import_body_style_menu_preserves_source_and_target_history`에서 두 형식을 각각 실행했다. 원본의 언어별 글꼴 선언 ID를 교환하고 원본의 참조도 맞춰 의미를 보존했다. 대상의 기존 숫자 ID가 다른 글꼴을 가리키는 경우에도 가져오기가 성공했다. 필요한 글꼴 정의가 없는 원본, 없는 파일, 중복 이름, 경로 창 취소 및 이름 창 취소는 리비전을 증가시키지 않았다. 성공 후 저장·재열기와 한 번의 Undo에서 대상의 본문 스타일·정렬·부분 밑줄, 정상 및 거절 원본의 바이트 불변을 확인했다.

`build/rhwp-wrap/style-import-win32-tests.exe --nocapture --test-threads=1 import_body_style_menu body_style_creation_and_popup_application`은 **2건 통과, 0건 실패**였다. 실행 로그는 작업 트리의 `build/rhwp-wrap/style-import-win32.log`에 있다. 이 후보는 담당 브랜치의 `43e2fe93`에서 검증했으며 main의 `ea639b9e`는 메뉴 ID 확인에 사용했다.

## ad0da2bb 교차 형식 스타일 이식

다른 형식으로 열린 HWP와 HWPX의 리소스를 비교할 때만, 모델이 재직렬화할 수 있는 글꼴·테두리 원시 레코드와 대응하는 글꼴 종류 표기, 라틴 줄바꿈 기본값, 투명 무늬 없는 기본 채우기 표기를 정규화한다. 글꼴과 탭은 대상 ID로 재매칭하고, 매핑 후 문단·글자 모양이 대상에 있어야 한다. 테두리는 같은 ID에서 렌더링 정의가 일치해야 한다. 이식에서 원본 리소스를 대상에 복사하지 않는다. 해석하지 못한 글꼴 종류, 비기본 줄나눔과 실제 리소스 차이는 동일성 검사에 남는다. 동일 형식의 비교 규칙은 유지된다.

교차 형식 검수는 글꼴 ID를 교환한 원본으로 양방향 이식, 대상 이름·원본 경로 취소, 필요한 글꼴이 없는 원본의 거절, 한 번의 Undo/Redo와 각각의 저장·재열기를 확인한다. 기존 대상 본문과 스타일 연결, 정렬, 이모지 부분 밑줄과 글꼴 참조를 비교한다. 정상·실패 원본의 바이트를 읽어 대조한다.

고정 엔진 `1a76570e833917d15817415a53c09ad61ab3203f`의 준비 소스 `51a97fdb577378f1`에서 패치 해시 254개가 일치했다. 작업 트리의 격리 타깃 경로에 오프라인 GNU 테스트를 빌드했다.

```powershell
cargo test --offline --locked --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --lib paragraph_alignment -- --nocapture
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --features native-isolated-desktop-tests --bin jueony-editor-native -- import_body_style_menu --nocapture --test-threads=1
```

래퍼 **11건**, 격리 Win32 **1건** 통과. Win32 한 건에서 HWP→HWP, HWPX→HWPX, HWP→HWPX, HWPX→HWP가 각각 성공했다. 래퍼에서 실제로 다른 줄바꿈 값과 미인식 글꼴 종류도 거절했다. 로그는 각각 `build/rhwp-wrap/cross-style-wrapper.log`와 `build/rhwp-wrap/cross-style-win32.log`다.

## 28448eeb 기반 HWPX 스타일 사본 내보내기

`Jueony::export_paragraph_style_copy(version, style_id, name, absolute_hwpx_path)`는 빈 HWPX 문서에 전달받은 이름으로 문단 스타일 정의를 하나 추가해 저장한다. 반환되는 `(SaveReceipt, u8)`의 ID를 기존 가져오기 포트 또는 Win32 가져오기 팝업에서 선택한다. 사본에는 빈 문서의 기본 선언과 새 선언만 포함된다. 새 선언은 지정한 이름과 자기 자신을 가리키는 다음 스타일을 사용하며, 선택한 문단·글자 모양을 다시 적용할 수 있다.

빈 문서에서 동등한 글꼴·탭·테두리와 매핑된 문단·글자 모양을 찾을 수 있어야 한다. 빈 문서 이름과 충돌하는 이름이나 매핑할 수 없는 정의는 거절한다. 출력은 절대 경로의 새 `.hwpx` 파일이다. 기존 파일이나 원본 경로에 덮어쓰지 않으며 원본의 파일 연결, 리비전과 Undo 이력은 유지된다. 대상으로 가져올 때는 충돌하는 숫자 ID를 새로 배정하고 기존 선언을 보존한다. 가져오기만 Undo/Redo 대상이다.

```powershell
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --test native_paragraph_style_import -- --nocapture
```

고정 엔진 Windows GNU 환경에서 도메인 테스트 **3건 통과**. HWP와 HWPX 원본의 본문과 원본 바이트, 새 파일 전용 저장, 같은 숫자 ID에 다른 글꼴이 있는 원본의 거절, 대상 선언 ID 및 이름 충돌을 확인했다. HWPX 사본을 HWP와 HWPX에 각각 가져온 뒤 Undo/Redo와 저장·재열기도 검증했다. 로그는 `build/rhwp-wrap/style-copy-roundtrip.log`다. 대상에 없는 리소스 복제와 스타일 연결 그래프 이식은 후속 범위다.

## 12422cd0 기반 Win32 내보내기

**편집 → 문단 스타일 사본 내보내기**(`1530`)에서 원본 문단 스타일과 사본의 스타일 이름을 고른다. Windows 파일 저장 창의 형식은 HWPX이며 새 경로만 저장할 수 있다. 격리 창 검사는 실제 `IFileSaveDialog::Show`를 열어 Shell의 승인·취소를 구동한다. 기존 파일 거절은 실제 창에서 경로를 선택한 뒤 수행한다.

HWPX 원본의 **본문** 스타일을 선택해 사본을 만들고 HWP 대상에 가져왔다. 기존 스타일 적용 팝업에서 가져온 항목을 선택해 문단 모양을 대조했다. Undo 첫 번째는 대상의 스타일 연결과 문단 모양을 복원하고, 두 번째는 가져온 선언을 제거한다. 각 단계를 저장·재열기했다. 팝업·저장 창 취소, 원본 경로와 기존 사본 경로 선택, 새 사본 생성 후에 원본 리비전과 파일 연결이 유지됐고 원본과 기존 사본의 파일 바이트도 확인했다.

```powershell
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --features native-isolated-desktop-tests --bin jueony-editor-native -- native_style_export_save_dialog_and_import_roundtrip import_body_style_menu native_startup_view_backup_menu win32_menu_ids_match_only_genuine_menu_commands --nocapture --test-threads=1
```

**4건 통과, 0건 실패**. Win32 내보내기·왕복, 교차 형식 포함 기존 가져오기, 보기 백업과 메뉴 ID를 검사했다. 로그는 `build/rhwp-wrap/style-copy-export-win32.log`다. 기준에 있던 보기 백업 동명 테스트 중복은 격리 워커 테스트를 남기는 별도 커밋 `fed31c2f`로 정리했다.

## 4c376492 기능 단독 인계

기능 후보 `9c79d384a87d514a20c2e42e0891cd8b0b565650`의 직접 부모는 `4c376492`다. 메뉴 번호는 `1530`이다. 공유 창 코드는 메뉴 분기 한 줄을 추가한다. 파일 대화상자는 기존 새 경로 검사와 Shell 저장 창을 공유한다. 이 기준의 Session 구현과 회귀 테스트에는 차이가 없다.

사본 범위는 동등한 기존 리소스로 표현할 수 있는 문단·글자 모양 정의 한 개다. 다음 스타일은 새 정의 자신을 참조한다. 새 리소스 복제, 연결된 스타일 묶음과 번호·글머리표가 필요한 구조는 별도 범위다.

위 Win32 명령에 `document_tab_session` 필터를 추가해 **5건 통과**했다. 실제 저장 창의 새 대상·취소·원본과 기존 사본 보호, 사본 이식·적용·두 번의 Undo, 기존 가져오기 네 형식 조합, 보기 백업, 메뉴 ID, Session을 확인했다. 위 도메인 명령 `--test native_paragraph_style_import`는 **3건 통과**했다. HWP와 HWPX 원본에서 사본을 만들고, 각각의 대상 형식에 가져오기·Undo/Redo·재열기를 대조했다. 로그는 `build/rhwp-wrap/style-copy-4c-win32.log`와 `build/rhwp-wrap/style-copy-4c-domain.log`다.
