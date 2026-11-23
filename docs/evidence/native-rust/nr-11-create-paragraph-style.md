# NR-11 A010 저장 모양을 공유하는 새 문단 스타일

`Jueony::create_paragraph_style(version, source_id, name)`는 현재 버전의 저장 문단 스타일에서 글자·문단 모양 ID를 가져와 새 문단 스타일 정의를 추가한다. 반환 값은 `(DocumentVersion, u8)`이며 두 번째 값이 새 스타일 ID다. 현재 선택 문단에 적용된 직접 서식은 정의에 섞이지 않는다. 생성은 한 편집으로 기록하며, 적용은 기존 문단 스타일 명령으로 별도로 한다.

이름은 1~80 UTF-16 단위로, 양 끝 공백이나 제어·줄 구분 문자를 허용하지 않는다. 기존 한글·영문 이름과 정확히 일치하는 이름, 존재하지 않는 원본 ID, 오래된 버전은 거절한다. 이번 네이티브 범위의 중복 검사는 정확한 문자열 비교를 사용한다. 유니코드 정규화 기반 중복 검사는 후속 범위다.

새 정의의 다음 스타일은 자신의 ID다. 기존 문서의 모양, 본문, 스타일 연결, 리소스는 유지된다. 원본 모양 참조를 확인하거나 저장 리소스를 보존할 수 없는 경우에는 실패한다.

## 재현 명령

```powershell
cargo test --offline --locked --manifest-path engine/rhwp-wrap/Cargo.toml --target-dir build/rhwp-wrap/style-create-target --lib paragraph_alignment
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/style-create-target --test native_paragraph_style_creation
```

기존 고정 엔진 캐시와 Windows GNU 도구로 직접 빌드했다. `build/rhwp-wrap/style-create-wrapper-tests.exe paragraph_alignment --nocapture` **8건**, `build/rhwp-wrap/style-create-editor-tests.exe --nocapture` **1건 통과**. HWP와 HWPX에서 새 정의의 저장 모양 참조와 다음 스타일 ID를 재열어 확인했다. 기존 직접 들여쓰기는 본문에 남았고 새 정의에는 섞이지 않았다. 생성 후 별도 적용·재열기와 생성만의 Undo/Redo, 잘못된 이름·중복·ID·리비전 거절을 확인했다.

## Win32 메뉴 계약

`f34a0f3a`를 병합한 Windows 작업 브랜치에서 **편집 → 새 문단 스타일**을 `WM_COMMAND 1515`에 연결한다. 한 문단 안의 일반 본문 선택을 캡처하고, 이름 창을 확인할 때 같은 문서·버전·범위인지 확인한다. 생성 직후 선택과 원래 문단의 연결을 유지한다. 생성한 스타일은 기존 **문단 스타일 적용** 메뉴의 선언 목록에 추가된다. `1514`는 1단 복귀에 사용할 수 있도록 유지한다.

```powershell
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests --bin jueony-editor-native body_style -- --nocapture --test-threads=1
cargo test --offline --locked --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests --bin jueony-editor-native tab_dialog -- --nocapture --test-threads=1
```

격리 데스크톱 테스트는 실제 HWND에 메뉴 명령을 전달하고 이름 창을 닫거나 편집 컨트롤을 채운다. 취소·앞 공백·중복의 리비전, 성공 시 한 리비전과 한글·보조 평면 문자가 섞인 UTF-16 선택 `1..4`를 검사한다. 저장본을 HWP와 HWPX로 다시 열어 원래 두 문단의 연결이 유지되는지 확인한다. 재열기 후 다른 문단에 새 정의를 적용하는 단계는 기존 네이티브 편집 포트를 사용하며, 다시 저장하고 열어 해당 연결과 원래 문단의 가운데 정렬·부분 밑줄을 확인한다. 생성한 창의 Undo 한 번과 Redo 상태도 저장본으로 검사한다.

이 작업 폴더의 Cargo 전체 테스트 바이너리 링크는 GNU 호스트 빌드 의존성에서 `libgcc_eh`와 `libgcc`를 찾지 못해 중단됐다. 기존 고정 Windows GNU 엔진 및 의존성에 현재 래퍼·편집기·GUI 테스트 소스를 `rustc`로 직접 컴파일했다. `build/rhwp-wrap/style-creation-win32-tests.exe --nocapture --test-threads=1 body_style font_menu_command tab_dialog` 실행 결과는 **7건 통과, 0건 실패**다.

## 새 스타일을 다른 문단에 적용하는 Win32 흐름

`body_style_creation_and_popup_application_have_separate_history`는 위 정의 생성 검사를 기존 **문단 스타일 적용** 팝업까지 연결한다. 두 번째 문단을 실제 창에서 클릭하고 한 글자를 선택한다. 팝업을 연 직후 위쪽 화살표와 Enter를 사용해 마지막 항목인 새 스타일을 선택한다. 팝업 취소와 열린 동안 선택이 바뀐 경우에는 기존 스타일과 리비전이 유지됐으며, 같은 스타일을 다시 선택해도 편집 이력이 늘지 않았다.

생성 직후·적용 직후·두 번의 Undo·두 번의 Redo 상태를 각각 HWP와 HWPX로 저장해 다시 연다. 첫 Undo는 두 번째 문단의 이전 스타일 연결만 복원하며 두 번째 Undo가 새 정의를 제거한다. Redo는 정의와 연결을 각각 복구한다. 모든 상태에서 두 문단의 직접 정렬, 두 번째 문단의 글꼴 참조 및 첫 문단의 혼합 밑줄을 비교한다.

기존 고정 엔진 캐시로 재빌드한 뒤 위와 같은 필터로 격리 데스크톱에서 실행했다. 스타일 생성→적용, 잘못된 선언 ID와 오래된 리비전 거절, 기존 스타일·글꼴·문단 탭을 합쳐 **7건 통과, 0건 실패**였다. 프로덕션 메뉴와 편집 포트의 계약은 동일하다.
