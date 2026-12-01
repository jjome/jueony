# Windows 파일 저장 어댑터

이 문서는 `apps/editor-native/src/adapters/file_storage.rs`와 대응한다. 파일 선택에서 얻은 절대 경로를 검증하고, 승인된 파일의 지문에 쓰기를 연결한다. 원본을 읽은 뒤 새 파일로 쓰거나 현재 파일에 쓰려는 요청에서 다른 프로세스의 변경과 검증 이후 결과를 구별한다. [파일 저장 계약](../../../../docs/107-native-file-storage.md)

## 자기 계약과 사용 계약

파일 열기는 선택한 `.hwp` 또는 `.hwpx`와 최초 권한을 확인한 바이트를 돌려준다. 다른 이름 저장의 첫 구현은 존재하지 않는 대상만 준비한다. 쓰기는 경로 형식과 엔진이 만든 바이트의 형식이 같을 때 `DocumentFile`에 요청한다. 기존 Rust 저장 코드는 임시 파일·flush·원본 지문 확인·덮어쓰기 없는 생성·실제 파일 읽기 검증을 맡는다. [재사용 저장 코드](../../../editor/src-tauri/src/storage.rs)

## 로컬 IPR

`FileBinding::save`에서 출력 형식을 확인하고 바이트를 쓴다. `DocumentFile::write`가 성공하면 확인된 버전과 파일 경로를 반환한다. 충돌이나 갱신 이후 결과 불확실은 각각 다른 실패로 표현한다. 저장 실패 시 호출자가 현재 편집 문서와 바인딩 정보를 계속 보유한다. [구현](../../src/adapters/file_storage.rs)

암호 보호 원본의 세션(`ProtectedFileOpen`, `PreparedUnprotectedCopy`, `ProtectedCopyEditSession`, `ProtectedFileReadSession`)은 `src/adapters/protected_file.rs`로 분리했다. 이 세션들도 바인딩의 `read_bound_bytes`·`check_write_outcome`·`write_verified`만 사용하므로, 원본 확인·검증 게시·읽기 확인 래치는 이 어댑터 하나가 소유한다. 형식 바이트는 [암호 보호 형식 어댑터](protected_format.md)가 만든다.
