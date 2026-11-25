# NR-26 d8e26bc6 Windows 참고 자료 통합 타입 검사

제품 d8e26bc699d31f50d122ca6ca829ef285a840d5c, 트리 9e84bf361b74ecf8e2f806c9e9340f6462f31bbf. 분리 아카이브 SHA-256 177ef97f50b832f764230c2eb8629974f32a5e073bb3bbe94dab61dca442b7b3. 준비 엔진 2d33cc40da36477e, 256개 패치 및 매니페스트 SHA-256 f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539을 대조했다. 기존 전용 오프라인 캐시와 Windows GNU Rust/Cargo 1.93.1을 사용했다.

cargo check --release --locked --offline --jobs 1 --target x86_64-pc-windows-gnu를 고정 앱 매니페스트에서 순차 실행했다.

| 추가 인자 | 종료 | 원시 로그 SHA-256 |
| --- | --- | --- |
| --all-targets | 101 | b02c6d5c77f6b2a5aecef196f381f7d38ee34e569a28b15794c472e23656cdec |
| --test native_r10_context_boundary | 0 | b63af7c7dd688743d5cc7df02dccad220b9f9fd07b183af41256f5fe31f78f1e |
| --all-targets --features native-isolated-desktop-tests,model-loopback-tests | 101 | ea13cbe55eaf1f5830d0974dbb774d09517a22ba37c67b0b45201ea2808f9be1 |

두 전체 구성에서 win32_pdf_reference_dialog가 실패했다. 이 하니스가 src/reference_approval.rs를 직접 포함하면서 194행의 새 citation_edit 모듈도 가져온다. src/reference_citation_edit.rs:2–3에서 하니스에 없는 crate::agent_review 및 crate::document_tabs를 요청해 E0432 두 건이 발생했다. 이어 같은 파일 56, 71, 80, 97행에 E0282 네 건이 보고됐다. 최소 수정 후보는 편집 전용 모듈 선언을 공유 PDF 승인 모듈에서 분리하고 앱과 R10 하니스에서만 명시적으로 포함하는 것이다. 수정판은 실행하지 않았다.

기본 R10 대상은 실제 cfg가 활성화돼 있으며, approved_citation_body_edit_rejects_stale_source_before_mutating의 HWP/HWPX 경로가 모의 Preview 구성에서 타입 검사됐다. 혼합 검색 자동 갱신과 참고 자료 Ctrl+Shift+F7이 포함된 전체 게이트는 미통과다. 타입 검사만 시행했으며 앱 링크·테스트 실행·설치는 미실행이다. 제품 소스와 공유 main은 변경하지 않았다.

build/task17/d8e26bc6/run-with-local-cache.ps1의 check, check-r10, check-isolated로 재현한다. 각각 check-860cfccb-8d66-42b2-bb8b-e6d4f4636195, check-r10-5102da5c-17b5-46f8-ae38-15074cde7e18, check-isolated-ac51a319-f609-479a-b672-eb8b7fa3b211에 output.log와 명령·결과 JSON이 있다.
