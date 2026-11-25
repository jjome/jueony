# NR-24 외부 HWP/HWPX 작업 사본 반입

기준 `88e86a45f507c1beb1d83dc15b4d479cb3288986`. 업무 트리에서 폴더를 골라 **문서 사본 반입…**으로 일반 Windows HWP/HWPX 파일 선택창을 연다. 선택 결과가 없으면 종료한다. 확인 후 업무 및 행을 다시 확인하고 그 부모에 원본 이름 그대로 사본을 만든다. 다른 내용을 같은 폴더의 기존 항목에 덮어쓰지 않는다. 성공 시 트리에서 사본을 선택한다. 보호된 폴더의 메뉴는 비활성이다.

원본은 기존 제한된 읽기 핸들을 사용해 로컬 경로, 조상, 일반 파일을 확인하고 게시까지 쓰기·삭제 공유를 허용하지 않는다. 확장자와 시그니처를 대조하고 고정 엔진으로 실제 열린 문서만 반입한다. 현재 작업 루트 안의 파일은 거절한다. 기존 `prepare_copy/publish_copy`는 활성 업무·부모 ID 확인 아래 목적지와 늦은 보호를 다시 검사하고 덮어쓰기 없이 원본 바이트를 게시한다. 원본을 수정하거나 반입 후 문서를 자동으로 열지 않는다.

Windows GNU 오프라인 기존 256패치 엔진 및 Git 의존성, 합성 문서와 폐기 프로필만 사용했다.

```powershell
& build/nr24-import-copy/build-core.ps1
& build/nr24-import-copy/core.exe nr24_import_copy_preserves --test-threads=1 --nocapture
& build/nr24-import-copy/build-menu.ps1
& build/nr24-import-copy/menu.exe nr24_import_copy_uses --test-threads=1 --nocapture
```

설치본의 실제 우클릭 종단 및 전체 Cargo는 미실행이다.

서비스 표적 3건과 Win32 표적 3건이 통과했다. 서비스 검사는 반입의 성공과 형식·보호·동명·업무 전환·부모 교체 거절, 기존 늦은 보호 및 새 폴더 회귀를 포함한다. 기존 새 폴더 검사의 임시 junction 생성은 기본 샌드박스에서 접근 거부였고, 격리 경로에서 권한을 받아 다시 실행했을 때 통과했다.

Win32 검사는 격리 HWND와 실제 Windows 파일 선택창을 사용해 양형식 취소·성공·동명 거절 및 사본 행 선택을 확인했다. 팝업 명령의 활성화와 기존 새 폴더 선택을 별도 표적으로 확인했다. 하니스는 실제 화면에서 우클릭을 보내는 대신 팝업 조건과 선택 이후 동작을 구성 요소별로 검사한다.

작업트리 로그는 `build/nr24-import-copy/core.log` 및 `build/nr24-import-copy/menu.log`에 있다. 같은 엔진이 준비된 Windows Cargo 환경에서는 `cargo test --offline -j 1 -p jueony-editor-native --lib nr24_import_copy`와 `cargo test --offline -j 1 -p jueony-editor-native --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests nr24_import_copy`로 각각 표적을 선택할 수 있다.
