# NR-17 N043 게시 후 읽기 확인 실패와 재열기

기준 `469692cf067bbdbe42857a356ee5a6a39491faee`. [G093/G102 기존 readback 계약](nr-06-g093-g102-save-readback.md)의 최신 구현을 다시 확인했다.

독립 Windows 저장소 표적은 합성 HWP·HWPX의 스테이징 파일을 실제 경로에 게시한 뒤, 쓰기 핸들을 열어 최종 읽기 확인을 Win32 32로 실패시켰다. 게시된 파일 바이트는 이미 바뀌었지만, 예전 바인딩 지문은 그대로였다. 핸들을 해제한 뒤에도 예전 바인딩의 읽기·재저장은 외부 변경으로 거절됐고 디스크 바이트는 유지됐다. 명시 재열기는 게시된 바이트를 확인했고 이후 저장과 readback이 통과했다.

파일 세션의 표시 분기는 소스에서 확인했다. 파일 어댑터는 `UnverifiedDocumentCommit`을 `OutcomeUnknown`으로 매핑한다. `Preview::save_file`, `save_new_file`, 업무 저장은 `SaveReceipt` 획득에 성공했을 때 `mark_saved`를 호출한다. `DocumentFileSession::save`는 저장 오류를 `?`로 돌려보내므로 `Written`에 도달하지 않는다. 창의 오류 분기는 성공 안내 및 최근 문서 등록 대신 “저장 결과를 확인할 수 없습니다. 파일을 다시 확인하세요.”를 표시하며 false를 반환한다. 이 검토에서 제품 소스 변경은 필요하지 않았다.

Windows GNU 1.93.1과 기존 캐시의 sha2·tempfile만 사용했다. 무시 경로 `build/n043-readback/probe.rs`는 제품 공유 `storage.rs`를 직접 가져오는 테스트 루트다. `rustc --test --edition=2021 --target x86_64-pc-windows-gnu`로 만든 표적에서 `storage::tests::post_publish_sharing_failure_requires_reopening_both_native_formats --exact --nocapture --test-threads=1`이 1건 통과했다. 최초 파일 어댑터 동시 링크 시도는 현재 어댑터의 WorkspaceStore 타입 의존성 때문에 컴파일 단계에서 중단되어, 이 실행에서는 공유 저장소만 링크했다. 엔진·GUI 링크, 파일 선택기, 설치판, 사용자 프로필은 사용하지 않았다. 상태줄·오류창과 Undo의 런타임 동작은 이 표적에서 실행하지 않았다.

| `build/n043-readback` 산출물 | SHA-256 |
| --- | --- |
| `probe.exe` | `98cb511129a15f76125c8b77edc757162d398fec2ce669c67bf9baa953c7eb96` |
| `run.log` | `273bb0843140f0403910c83cd563d2385f4732e29e065de59e7cd5c1e1398947` |
