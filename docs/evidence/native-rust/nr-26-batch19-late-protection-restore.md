# NR-26 19차 업무 파일 보호와 이력 복원

실행 소스 `e3efb850b9c3843e8ddb7560cc8a60327cfcafa7`, 트리 `9f375f08877505f2967576023d8c58dc27262056`, 공식 257패치 `ccf528d99a449241`. 기존 19차의 소스 아카이브 SHA-256 `2ab46bbb963de0ce371fa6b41fbe5fd5a0b9f81f6e51ede5e24d19830aa2b116` 및 격리 EXE SHA-256 `7fd480a48f57f712702c4bcdef3ad7a193a4bfd2320365278ad24d4cbf52cf6b`를 영수증과 대조했다.

각 표적을 별도 폐기 프로필에서 `--exact --include-ignored --test-threads=1 --nocapture`로 직렬 실행했다. `history_picker_restores_both_formats_and_rechecks_late_protection`은 종료 0이었다. HWP와 HWPX 모두 실제 이력 선택, 복원 확인 취소, 확인 중 보호 활성화 뒤 현재 바이트·편집 상태 보존, 보호 해제 후 같은 탭에서 이전 바이트로 복원 및 새 복원 이력 바이트를 확인했다. `native_protected_tabs_follow_path_owner_after_workspace_switch`도 종료 0이었으며 업무 전환 뒤 탭이 경로 소유 업무의 보호를 따르는지 확인했다.

근거 작업 기준 `fb73396d0`에서 기존 `nr24_import_copy_uses_native_picker_and_selects_copy` 표적을 보강했다. 양형식의 선택 행 및 폴더 ID를 잡은 뒤 폴더를 잠근다. 실제 파일 선택 경로를 통해 권한 거절·원본 보존·대상 부재·선택 행 유지를 확인하고, 잠금 해제 뒤 기존 동일 형식 사본 반입을 재시도한다. 신규 단언은 아직 미실행이다. 정규 설치와 새 링크는 실행하지 않았다. 원시 로그와 실행 명령은 `build/rhwp-wrap/validation-e3efb850b-protection`에 보존했다.
