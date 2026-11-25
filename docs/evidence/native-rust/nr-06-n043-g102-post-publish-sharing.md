# N043/G102 게시 후 공유 잠금과 명시적 재열기

기준 `1838b81be81d7c408a754f0ad8958b7fc6fc6cb6`. [기존 G093/G102 읽기 검증](nr-06-g093-g102-save-readback.md)

합성 HWP·HWPX 각각에서 실제 공유 저장소의 `stage_write`와 `persist`로 새 바이트를 대상에 게시했다. 기존 테스트가 사용하는 분리 지점에서 게시된 파일에 실제 Windows 쓰기 핸들을 열었다. 이후 최종 읽기 검증은 Win32 32를 반환했고, 저장소는 `UnverifiedDocumentCommit`을 내보내며 기존 연결 지문을 유지했다. 잠금을 해제해도 이전 연결의 읽기·재저장은 `Changed`로 거절되고 게시 바이트는 유지됐다. 새 연결로 명시적으로 열면 게시 바이트를 볼 수 있고 이후 검증을 통과한 저장이 가능했다. 재열기는 저장소의 바이트 경계에서 실행했다.

제품 코드 검토에서 `FileBinding::save`는 이 오류를 `OutcomeUnknown`으로 매핑하며 영수증을 반환하지 않는다. `Preview::save_file`은 영수증을 받기 전 `mark_saved`를 호출하지 않으므로 이전 저장 개정과 바인딩이 유지되고 현재 개정은 미저장으로 남는다. `DocumentFileSession`은 오류를 그대로 전달하며 Window는 저장 확인 실패 대화상자를 선택한다. 자동 복구 타이머는 `dirty_version`을 사용한다. 여기까지는 코드 검토 근거다. 메뉴 실행 중 게시 직후를 가로채는 기존 테스트 주입이 없어서 실제 HWND의 성공·실패 표시, 편집기에서 재열기 및 복구 레코드 수명은 실행하지 않았다. 새 주입과 제품 변경은 추가하지 않았다.

Windows GNU 1.93.1의 작은 오프라인 Cargo crate에서 `#[path = "<절대 경로>/apps/editor/src-tauri/src/storage.rs"] mod storage;`로 실제 모듈을 포함했다. 의존성은 `sha2 = "=0.10.9"`, `tempfile = "=3.27.0"`이며 작업트리 내 독립 대상 디렉터리와 `TEMP`·`TMP`를 사용했다. `cargo generate-lockfile --offline` 뒤 `cargo test --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --lib storage::tests -- --nocapture --test-threads=1`를 실행해 17건이 통과했다. 로그는 `build/n043-readback-state/{lock,test}.log`다. 제품 전체 링크와 공용 릴리스 캐시는 사용하지 않았다.
