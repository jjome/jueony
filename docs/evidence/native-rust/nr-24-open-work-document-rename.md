# NR-24 열린 업무 문서 이름 변경

기준 `c52bc7f6601ace0baa4b2089d726d5725b9ea3f4`. 이름 변경 직전 업무·트리 범위 검사와 Win32 덮어쓰기 금지 rename을 유지한다. 열린 탭이 하나라면 파일 ID와 마지막 저장 SHA-256을 실제 이름 변경 핸들에서 검사한다. 파일은 그동안 쓰기·삭제 공유를 허용하지 않는다. 검증과 이름 변경이 끝난 다음에만 같은 문서의 저장 경로, 업무 수정 정책 경로와 탭 제목을 갱신한다. 기존 파일 바인딩의 저장 지문, 문서 리비전, 저장 여부, 텍스트, 캐럿과 Undo 이력에는 다시 쓰지 않는다.

서로 같은 Windows 경로를 가리키는 활성·보관 바인딩이 둘 이상이거나, 기존 저장 권한 연결 및 파일 ID·바이트를 확인할 수 없거나, 준비된 업무·파일 상태가 바뀌면 거절한다. 열린 탭을 강제로 저장하지 않는다. 이전 경로에 묶인 화면 보기 설정의 저장 연결은 해제하고 현재 탭의 선택과 화면 상태는 유지한다. 과거의 경로별 보기 설정과 복구 자료의 기존 표시명은 이동 대상에 포함하지 않는다.

## 재현

Windows GNU Rust 1.93.1, 기존 오프라인 256패치 및 Git 의존성 캐시, 합성 HWP/HWPX와 폐기 프로필을 사용했다.

```powershell
& build/nr24-document-rename/run-open-menu.ps1
& build/nr24-document-rename/nr24-open-rename-menu.exe nr24_rename_work_tree --test-threads=1 --nocapture
& build/nr24-document-rename/run-final.ps1
& build/nr24-document-rename/nr24-rename.exe nr24_document_rename --test-threads=1 --nocapture
```

최종 독립 표적 3건 통과. 격리 Win32에서 HWP/HWPX 각각 활성/보관 탭과 저장/미저장 조합을 확인했다. 복귀 후 문서 버전과 텍스트·캐럿·앵커가 같았고 Undo/Redo 뒤 새 경로에 저장해 다시 열었다. 이름 변경 및 새 이름으로 저장 후에도 Git 문서 ID가 같았다. 첫 HWND 시도는 준비한 탭이 세 개일 때 시험 드라이버가 앞쪽 대신 다음 탭으로 이동해 실패했다. 이동 방향을 수정한 정확한 빌드에서 통과했다.

파일 서비스 표적 2건에서는 동일 파일의 외부 바이트 변경과 오래된 편집 리비전을 거절하고, 정상 이름 변경 뒤 파일 ID와 기존 이력 바이트를 확인했다. 이전 보호·동명·junction 회귀도 통과했다. 원시 로그는 `build/nr24-document-rename/open-menu-exact-final.log`, `open-core-final.log`. 설치 GUI와 전체 Cargo 검사는 미실행이다.
