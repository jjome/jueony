# NR-18 G030 · 본문 인라인 그림 선택 저장

`ViewPreferencesStore::open_document`로 프로필·업무·문서 경로를 지정한다. `cell_document_fingerprint`에 열린 모델과 일치하는 파일 바이트를 넘겨 같은 저장 범위의 지문을 얻는다. `BodyPictureAddress`는 본문 구역·문단·컨트롤의 0 기반 주소다.

`StoredPictureSelection::capture(fingerprint, &editor, version, owner)`는 열린 리비전의 해당 주소에서 지원되는 인라인 PNG의 지문과 크기를 확인한다. `save_document_picture_state`는 선택을 배율 및 스크롤과 한 스냅샷에 저장한다. `load()?.picture_selection()`을 읽어 현재 지문과 열린 리비전으로 `restore`를 호출하면 검증된 소유 주소를 반환한다. 없는 주소는 `InvalidEntry`, 파일·업무 지문, 리비전, PNG 또는 크기가 다른 경우는 `DocumentChanged`다. 새 스키마 4는 그림 선택에만 쓰인다.

Win32 탭 복원은 반환된 주소를 07번 그림 소유 주소로 변환해 현재 레이아웃에서 일치하는 인라인 그림을 찾아 강조한다. 일반 본문 직속 인라인 PNG 하나를 지원한다. 창 검증 기준은 main `f34a0f3a` 및 07번 `dfe27b72`다.

Windows 표적 검사 명령은 `cargo test --offline --locked --test native_inline_picture --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu`다. 테스트는 임시 HWP·HWPX를 작성하고 파일과 저장소를 다시 연다. 잘못된 주소, 같은 파일의 다른 업무, 크기가 변경된 그림 및 변경된 문서 바이트를 거절한다.

Windows에서 표적 검사 2건이 통과했다. 로그는 `build/rhwp-wrap/nr18-g030-picture-retry.log`에 있다.

`cargo test --offline --locked --features native-isolated-desktop-tests --bin jueony-editor-native native_inline_picture_highlight_restores_only_exact_saved_files`가 통과했다. 실제 Win32 창에서 HWP·HWPX를 열고 그림을 선택한 뒤 새 창에서 같은 강조 경계를 재현했다. 다른 업무와 같은 경로에서 파일을 바꿔 다른 문단으로 이동하고 크기를 변경한 그림에는 강조가 없었다. 로그는 `build/rhwp-wrap/nr18-g030-window.log`에 있다.
