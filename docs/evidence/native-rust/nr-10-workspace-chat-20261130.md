# Windows 작업 폴더 복사, 로컬 AI 응답 저장 및 본문 편집 검증

2026-11-30에 통합 브랜치 `codex/native-implementation-first`의 `39baf2dc7`을 기준으로 검증했다. Windows GNU Rust 1.93.1, 고정 엔진 `d92435920afca0e9`(268개 패치), 기존 오프라인 Cargo 캐시를 사용했다. `native-isolated-desktop-tests,model-loopback-tests` 기능을 켠 `jueony-editor-native` 테스트 실행 파일에서 각 표적을 `--exact --test-threads=1 --nocapture`로 단독 실행했다. ignored로 등록된 시험에는 `--ignored`를 추가했다.

## 작업 폴더 간 저장본 복사

업무 트리에서 편집 중인 HWP·HWPX 원본을 선택하고 다른 작업 폴더에 마지막 저장본을 복사했다. 새 행이 선택됐고, 사본과 원본 파일의 바이트가 일치했다. 기존 탭은 원본 파일을 가리켰고 미저장 본문과 문서 리비전이 유지됐다. 폴더·이름 선택 취소, 업무 밖 폴더, 보호 대상 및 기존 파일명 충돌에서도 원본과 목적지를 확인했다.

- `nr24_copy_saved_document_to_folder_preserves_dirty_source` 통과. 첫 실행에서 동일한 파일명이 Win32 일반 경로와 확장 경로로 다르게 표시돼, 두 경로를 모두 정규화한 후 재실행했다.
- `native_popup_displays_inherited_folder_and_only_the_direct_action` 통과. 수정 금지 상태에 따른 메뉴와 쓰기 가능한 문서의 복사 명령을 확인했다.

원시 결과는 주 작업 폴더의 `build/session-resume/run2/normal-results.json`과 `run3/normal-results.json`에 있다. 재실행한 저장본 복사 시험의 표준 출력 SHA-256은 `2c4a62131a448862fe87166a83e7767be795d1faa1c343672490363e52d57ced`다.
