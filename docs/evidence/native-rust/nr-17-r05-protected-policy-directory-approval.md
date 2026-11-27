# R05 보호 원본 승인과 업무 정책 디렉터리

기준 `a1209a6055287da31cd3af07c29464a1787deb1e`. 기존 보호 원본 승인에서 업무 소유가 없으면 승인 객체에는 원본 경로와 빈 업무 증표만 남았다. 이 때문에 재인증 중 업무 정책 디렉터리가 생기거나 사라져도 서로 다른 정책 출처를 같은 상태로 판단할 수 있었다. 특히 승인 직전의 정책 디렉터리가 사라지면 기존 저장소의 승인 소비 경로를 건너뛰었다.

`DocumentFileSession`의 기존 승인 객체에 조회한 정책 디렉터리의 유무와 경로를 담는다. 출처가 달라졌으면 기존 `ExternalChange`를 반환한다. 출처가 같으면 기존 업무 소유·권한·원본 바인딩 검사를 사용한다. 원본 게시 방식과 복구 저장소는 변경하지 않았다. 이 교정은 같은 경로에서 교체된 디렉터리의 물리 신원이나 마지막 확인 뒤 파일 게시 경쟁을 다루지 않는다.

- 새 exact `window::window_document_view::tests::protected_original_approval_rejects_added_or_removed_policy_directory`는 폐기 프로필의 디렉터리 생성·이동 후 게시 콜백 미호출, 동일 출처의 양성, 합성 원본 바이트 보존을 검사한다.
- 기존 HWND `window::window_tabs_test::window_protected_open_test::native_protected_save_original_hwp`, `native_protected_save_original_hwpx`는 취소·틀린 재입력·교체·공유 잠금·확정 결과 및 원본 재열기가 있다. [기존 UI 근거](nr-17-r05-protected-original-save-ui.md)
- 실제 게시 후 재읽기 불확실성은 기존 `file_storage::protected_original_save_preserves_or_reports_uncertain_commit_in_both_formats` 결과를 따른다. [저장 포트 근거](nr-17-r05-protected-original-save-7ac68c54.md)

새 후보의 실행은 통합 검수 대기다. `git diff --cached --check`와 정적 대조를 수행했다. 다른 복구 저장소의 writer 또는 과거 초안을 다루는 평문→보호 전환은 별도의 복구 fence 조건이 남아 있다. [복구 범위와 남은 조건](nr-17-r05-recovery-fence-product-scope.md)
