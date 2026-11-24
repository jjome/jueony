# NR-18 G033 · 명시적 새 문서 기본값

고정 기준은 `86798a66`이다. `ViewPreferencesStore::save_new_document_defaults`는 `new-document-defaults.json`에 스키마 1로 용지와 글꼴 기본값을 저장한다. 기존 용지 검증기를 사용하고 글꼴은 기본 템플릿에 선언된 언어별 ID만 받는다. 저장은 프로필 잠금 아래 동기화한 임시 파일을 게시한다. 손상·미지원 스키마의 기존 설정 파일은 보존한다.

편집기는 명시적인 새 문서·새 탭을 만들 때 현재 프로필의 기본값을 읽는다. 용지와 글꼴은 문서의 최초 리비전에서 적용한다. 시작용 빈 자리, 기존 파일 열기, 이미 열린 탭 및 복구본은 이 경로를 사용하지 않는다. 설정은 프로필 공용이므로 업무를 바꿔도 이후 새 문서에 적용된다.

검사 `new_document_defaults_leave_open_dirty_and_recovered_documents_unchanged`는 격리 Win32 창과 임시 프로필에서 HWP·HWPX를 사용한다. 업무 전환 후 만든 문서를 저장·재열기하고, 미저장 탭과 복구 내용을 확인한 뒤 새 창에서 저장된 기본값을 다시 읽는다.

Windows GNU에서 `cargo test --offline --locked --features native-isolated-desktop-tests --bin jueony-editor-native new_document_defaults_leave_open_dirty_and_recovered_documents_unchanged`를 실행해 1건 통과했다. 로컬 로그는 `build/rhwp-wrap/nr18-g033-defaults.log`다. 재열기는 프로세스 내 새 Win32 창에서 수행했다.

설정은 현재 저장 API로 관리한다. 별도 환경 UI, 실제 사용자 설정 이전, 다른 물리 장치의 글꼴 렌더링 검증은 별도 범위다.
