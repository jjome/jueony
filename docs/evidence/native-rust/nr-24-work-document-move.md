# NR-24 같은 업무 안 문서 이동

기준은 `25330b7b28b03dded75640aa7301bd40ded180df`다. `prepare_document_move`와 `commit_document_move`는 활성 업무의 서로 다른 기존 하위 폴더 사이에서 HWP/HWPX 파일을 기존 이름으로 옮긴다. 루트 자체를 출발 또는 도착 폴더로 지정할 수 없다.

기존 이름 변경과 같은 업무 리비전 및 정책 잠금 아래 출발 파일, 양쪽 폴더와 조상 경로·신원, 목적지 비어 있음을 다시 검증한다. 출발 파일을 쓰기·삭제 공유 없이 열고 두 폴더의 확인된 핸들을 유지한 채 Windows의 덮어쓰기 없는 단일 핸들 이름 변경을 사용한다.

합성 HWP/HWPX에서 늦은 파일 보호와 양쪽 조상 보호, 동명 도착 파일, 새 도착 폴더 및 동일 바이트의 대체 출발 파일, 업무 전환, 같은 폴더·루트 제한을 검사한다. 성공 시 파일 ID와 바이트가 그대로이고 새 경로에서 재열었을 때 동일한 Git 문서 ID와 기존 이력 이벤트의 바이트를 읽는다.

```powershell
cargo test --offline -j 1 -p jueony-editor-native --lib nr24_document_move
cargo test --offline -j 1 -p jueony-editor-native --lib nr24_document_rename
```

작업트리에서는 준비된 오프라인 캐시의 기존 직접 Rust 표적 스크립트와 `core.exe nr24_document_ --test-threads=1 --nocapture`를 사용했다. 이동 1건과 기존 이름 변경 2건이 통과했다. 이름 변경의 기존 junction 검사는 기본 샌드박스에서 임시 연결점 생성이 거절됐고, 폐기용 폴더에서 필요한 권한으로 재실행했을 때 통과했다. 빌드 및 실행 로그는 각각 `build/nr24-move-document/build.log`와 `build/nr24-move-document/core.log`에 둔다. 트리 UI, 열린 탭 경로 갱신 및 실제 설치 환경은 후속 범위다.
