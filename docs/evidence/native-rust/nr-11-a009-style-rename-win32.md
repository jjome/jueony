# NR-11 A009 문단 스타일 이름 변경

기준은 `ec676e5e05ef6142ba509ea21029af1a4a8b1383`다. 편집 메뉴 **문단 스타일 이름 변경**의 명령 ID는 `1582`다. 기존 정의 하나의 로컬 표시 이름만 바꾼다. 대상 문서 버전이 일치할 때 편집 이력 한 건으로 기록한다. 문단·셀의 스타일 연결, 다음 스타일 ID, 영어 이름, 문단·글자 모양과 다른 공유 리소스를 보존한다.

바탕글(ID 0), 글자 스타일, 잠긴 정의, 비정규 HWP 스타일 레코드, 재구성에 손실이 생길 수 있는 DocInfo와 필드가 있는 문서는 거절한다. 빈 이름과 80 UTF-16 단위를 초과하는 이름, 앞뒤 공백·제어 문자·줄 구분자, 저장된 로컬 또는 영어 이름과 일치하는 이름도 거절한다. Windows는 NFC로 비교하고 저장한다. 그 외 플랫폼의 엔진 포트는 문자열을 그대로 비교한다. Win32 모달은 G120의 탭·버전·파일·선택·업무 검사를 사용한다.

## 재현

```powershell
cargo test --offline --locked -j 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --features native-isolated-desktop-tests --bin jueony-editor-native -- native_paragraph_style_rename native_style_export_save_dialog native_next_paragraph_style_enter win32_menu_ids_match --nocapture --test-threads=1
cargo test --offline --locked -j 2 --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/cross-style-target --lib paragraph_style_rename -- --nocapture
```

최종 Win32 검사 4건과 래퍼 검사 1건을 통과했다. HWP와 HWPX 각각에서 팝업·이름 창 취소, 표시 이름 충돌, 보호된 바탕글, 모달 중 선택 이동 또는 파일 교체 거절, 적용과 Undo/Redo를 확인했다. 각각 따로 저장해 다시 열어 두 문단의 연결, 다음 스타일 ID, 문단 모양, 직접 밑줄과 입력 파일 바이트를 대조했다. 기존 내보내기 창은 새 이름에 ‘사본’을 붙여 미리 채우고 HWPX에 그 이름을 저장했다. 래퍼 검사는 영어 이름과 언어 ID 보존, NFC 충돌, 글자 스타일·잠금·비정규 레코드 거절을 확인한다.

로그는 `build/rhwp-wrap/style-rename-win32.log`와 `build/rhwp-wrap/style-rename-wrapper.log`에 있다. 네이티브 Agent 계약 연결과 외부 한컴 앱 비교는 이번 범위에 포함하지 않았다.
