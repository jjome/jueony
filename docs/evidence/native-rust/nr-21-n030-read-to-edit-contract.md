# NR-21 N030 · 읽은 범위의 별도 편집 승인 경계

기준 `35cbdb86a1127eb4f1ec3c57eb3ad89dfa538b7f`. 1828과 1830은 읽기 전용 로컬 작업으로 시작하고 응답을 텍스트로 표시한다. `ApprovedReadSeed`는 빈 편집 허용 목록을 가진 `ApprovedDocumentContext`를 사용한다. 1830은 주소·구역·문서·업무·채팅·원본을 검증한 뒤 읽기 토큰을 소진한다. 읽은 문단을 나중에 검증 가능한 증명으로 남기는 정상 제품 포트는 없다.

R10의 `WindowAgentReview::capture`는 현재 범위와 문서 정체성으로 편집 검토를 만들고 공급자 도구 응답, 별도 적용 확인, 원본 및 적용 시점 검증을 처리한다. 이 포트에는 1830에서 읽은 범위를 확인할 입력이 없다. 기존 선택 본문 명령을 곧바로 연결하면 1830의 이력과 무관한 선택도 검토할 수 있다. 루프백 응답을 편집 응답으로 넘기면 현재 읽기 전용 전송 동의의 권한을 확대하게 된다.

제품 연결에 필요한 선행 계약은 다음과 같다.

1. 성공적으로 끝난 1830 요청에 대해서만 읽은 문단 주소·UTF-8 구간·문서 리비전·열린 원본 ID/해시·창/탭·업무/채팅 세대를 묶은 일회성 증명을 만든다. 응답 내용은 증명에 포함하지 않는다.
2. 별도 편집 명령에서 사용자가 지정한 한 범위가 그 증명에 포함되고 기존 평문·단일 서식 제한을 통과하는지 검증한다. 현재 편집 공급자와 전송 내용은 기존 정책으로 따로 승인한다. 채팅 설정 저장에 따른 리비전 전이는 사용자 동의가 끝난 현재 업무/채팅 안에서만 명시적으로 처리해야 한다.
3. 증명을 R10의 한 슬롯 검토에 묶고, 응답 수신·편집 동의·지연 적용에서 현재 선택·원본·업무/채팅·탭과 편집 정책을 다시 확인한다. 실패, 취소 또는 적용에서 증명을 폐기한다.

이번 후보는 1833을 등록하지 않는다. 양형식 R10 합성 하니스에 1830과 같은 빈 편집 허용 목록을 추가하여 같은 문단의 원문을 이미 읽었어도 해당 범위 편집 검사가 거절되는지 대조한다. 별도의 합성 편집 승인, 도구 응답, 적용, 저장 재열기, 단일 Undo는 기존 같은 하니스로 검증한다.

```powershell
$env:CARGO_PROFILE_DEV_DEBUG = '0'
$env:CARGO_PROFILE_TEST_DEBUG = '0'
cargo test --no-run --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --test native_r10_context_boundary
# 격리 프로필에서 위 명령이 출력한 실행 파일 사용
& $testExe --test-threads=1 --nocapture n030_initial_request_and_followup_respect_the_approved_span a003_variable_length_preserves_character_runs_and_paragraph_direction r10_context_permission_and_review_lifetime openai_wire_rejects_stale_run_partial_malformed_and_out_of_scope_batches approved_citation_body_edit_rejects_stale_source_before_mutating
```

고정 엔진 준비 매니페스트 SHA-256은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`다. 초기에 격리 데스크톱 기능 플래그로 이 하니스를 실행했을 때 테스트가 0건 선택됐다. 기본 기능으로 바꿔 가용 메모리 4,475,011,072바이트에서 오프라인 직렬 빌드를 완료했다. 이후 동일 바이너리에서 범위와 직접 관련된 5건만 실행했고 13.39초에 5건 통과, 0건 실패였다. 전체 하니스 실행은 표적 검사로 전환하면서 중단했다.

HWP와 HWPX 모두 읽은 범위에 대한 읽기 전용 권한의 편집 거절, 별도 승인 뒤 단일 편집, Unicode/서식, 사본 재열기 및 한 번의 Undo를 확인했다. 기존 R10 인용 경로의 업무·탭·원본 변경 거절과 도구 경계의 위조·범위 밖 응답 거절도 확인했다. 새 메뉴 진입과 실제 HWND에서의 편집 승인 경합은 미실행이다.

- `build/nr21-n030-edit-contract/targeted.log` SHA-256 `ac112821262a46822c8bd672e46e0c614be4e657864438625df6a20ea4a1975d`
- `build/nr21-n030-edit-contract/run-r10.log` SHA-256 `014d7127d74fec5486d23cc39d897e15fd8b3e6239b419ead96a15bc0375a4c4`
