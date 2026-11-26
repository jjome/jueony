# NR-17 R05 · 기존 보호 원본의 검증 저장

기준 `7ac68c541`. `ProtectedCopyEditSession::save_original`은 현재 개정에서 기존 보호 원본을 재인증하고, 같은 형식으로 암호화하고 재열기 검증한 바이트만 기존 `FileBinding`의 검증 쓰기에 넘긴다. 발행 전에 원본의 파일 ID와 지문을 다시 보고, 확인 읽기가 성공한 경우에만 새 바인딩을 채택한다. 일반 문서 세션과 복구에 연결하지 않았다.

양형식 합성 시험은 오래된 개정, 잘못된 암호, Windows 삭제 공유를 거부하는 원본 핸들에서 기존 암호 바이트가 유지됨을 확인했다. 잠금 해제 뒤 같은 편집을 저장하고 인증 재열기했다. 게시 직후 테스트 전용 훅에서 실제 Windows 쓰기 핸들을 열어 최종 확인 읽기를 막았을 때 `OutcomeUnknown`과 편집 개정 보존을 확인했다. 잠금 해제 뒤 디스크의 새 암호 내용은 재인증해 확인했고 이전 바인딩의 저장은 거부됐다. 같은 바이트의 다른 파일 ID도 거부했으며 명시 재열기 뒤 후속 저장은 통과했다.

기존 저장소와 동일하게 원본 최종 확인과 Windows 교체 호출 사이에 짧은 간격이 있다. 교체 자체는 원자적이지만 파일 ID 조건부 교체 기능은 없다. 이 시험의 교체는 최종 확인 전에 주입했다. UI의 별도 사용자 승인, 업무 대상 정책, 평문 원본 전환과 복구 정리는 후속 범위다.

Windows GNU, 오프라인 257패치 캐시, `build/r05-protected-original/wrapper.ps1` 및 `lib-tests.ps1`로 래퍼와 편집기 라이브러리 시험만 링크했다. `file_storage::protected_original_save_preserves_or_reports_uncertain_commit_in_both_formats --exact --test-threads=1` 1건 통과. 동일 바이너리에서 `native_storage::tests:: --test-threads=1` 18건 통과. 로그 SHA-256은 `lib-tests.log` `b7f48c5d2d67270c6b4d23ba0640761b192be25f86d012d424dfbceafeab55c5`, `storage.log` `9695b02329ea9ef955546164a624e742b9bee90ff8849c13cf242d30afcba8e4`이다.
