# NR-24 업무 폴더의 HWP/HWPX 이름 변경

기준 `5fd75999a10aaebc7ebe4ab5ef1031335e7d76f3`. `WorkspaceStore::prepare_document_rename`과 `commit_document_rename`은 활성 업무의 지정 작업 폴더에 이미 존재하는 문서와 같은 부모 아래의 새 이름을 받는다. 기존 Windows 경로 검사를 재사용하고 HWP/HWPX 형식 확장자를 유지한다. 동일 이름과 대소문자만 다른 이름, 경로를 포함한 새 이름, 예약 이름 및 이미 존재하는 목적지는 거절한다.

준비 때 두 경로와 원본·조상 신원을 묶는다. 적용 때 업무 정책과 같은 업무 리비전을 지키는 잠금을 유지하면서 경로·조상·원본 파일 ID와 보호 상태를 재검증한다. 원본을 쓰기·삭제 공유 없이 열고 해당 핸들에서 Win32 FileRenameInfo의 덮어쓰기 금지 옵션으로 요청한다. 따라서 검증 후 생긴 목적지도 덮어쓰지 않는다. Git 이력 키는 경로 대신 파일 ID와 바이트 지문을 사용하므로 별도 이력 쓰기가 필요하지 않다. 이 서비스는 디스크 문서 이름만 바꾼다. 공용 트리 UI, 열린 탭의 바인딩 갱신, 삭제, 복원은 후속 범위다.

## 재현

Windows GNU Rust 1.93.1 및 기존 오프라인 의존성. 작업트리의 `build/nr24-document-rename/run.ps1`에 래퍼·초기 시험 빌드 명령이 있다. 최종 빌드는 같은 래퍼와 캐시로 현재 Git 백엔드 및 네이티브 라이브러리 테스트만 다시 컴파일한다.

```powershell
& build/nr24-document-rename/run-final.ps1
& build/nr24-document-rename/nr24-rename.exe nr24_document_rename --test-threads=1 --nocapture
```

기본 샌드박스에서는 실제 합성 junction 만들기가 권한 오류로 중단됐다. 최초 로그는 `build/nr24-document-rename/run2.log`에 있다. 사용자 문서·프로필, 네트워크 및 공유 데스크톱은 사용하지 않았다.

최종 현행 백엔드 빌드에서 두 표적이 모두 통과했다(0.54초, `build/nr24-document-rename/final.log`). 합성 HWP·HWPX의 같은 바이트, 기존 NTFS 파일 ID, 재열기, 원래 Git 문서 ID와 버전 바이트 조회를 확인했다. 늦은 파일/조상 보호와 Windows 공유 잠금, 활성 업무 변경, 같은 바이트의 다른 파일 교체, 기존/늦게 생긴 목적지, 실제 junction과 타 폴더 경로를 거절했다. junction 표적만 전용 작업트리의 폐기 임시 폴더에서 일반 Windows 파일 API가 가능한 권한으로 실행했다.
