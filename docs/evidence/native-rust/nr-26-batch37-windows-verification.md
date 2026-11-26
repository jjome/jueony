# NR-26 37차 Windows 통합 검수

기준 `4fd248fe369784bc4e5625f492664eabd66735bd`. R12 최초 8개는 직계 부모 체인 `9b760b65f f3a1dbec4 27b76c903 7dc0668fe 1f98524dc 58fcc430d 5c1727cd6 78e1602a2`를 확인했다. 이 체인과 `eed512701 46468b462`, R01 `a8457e899 c3e2391e4`, N005 `570a12c26 afe034229 ad26660ae`, G038 `850919c3c 5da8b87be d6e3345dd 8ac554013`을 각각 한 번 적용했다. 충돌 없이 고정한 소스 `2698b660f07be44401444beabe65f56e95177caf`, 트리 `e438fff2e7a3f3af47e24e507747c0c0803691d1`, 아카이브 SHA-256 `6ed4c4901245845ea7b465bfd5c193309eeadafe07c6e4bc178df82a5d745218`. 기존 메뉴 파일은 바이트 일치로 ID 295개, 중복 0이다.

재생성 G038 읽기 전용 시료 SHA-256은 HWP `11df20566b1f0e6b008336c1f656cff4e1584bb4677b2e0dc6618d01673e7193`, HWPX `0201bb5e53e54604b138d67534c7055308801c242ca308ae277ed5ca08612b76`이다. 원본과 사본을 대조했고, 기존 8개 읽기 전용 시료와 함께 이번 입력 영수증을 만들었다. 이전 35·36차 결과와 두 공식 ZIP·PDF 도구 등을 포함한 1753개를 별도 보존 목록에 넣었다. 공식 엔진은 기존 257패치 `ccf528d99a449241`, 준비 매니페스트 SHA-256 `51a72caca05a4f5c6cc8eb43a2b6fb249e511aba24df3d6eb08b49efb11f0390`.

재현은 `build/nr26/batch37/run-core.ps1 -IsolatedSlotConfirmed`, 외부 R01은 `run-file.ps1`이다. Windows GNU `--release --locked --offline --jobs 1`, 앱은 `native-isolated-desktop-tests,model-loopback-tests`, 외부 R01은 `cfg(windows)`의 기본 feature `--test native_workspace_edit_policy`다. 실제 사용자 자료·프로필·설치 및 외부 모델은 사용하지 않았다.

## 결과

일반·격리 타입, 격리 앱 단일 링크, 앱 드라이버 모두 종료 0. 앱 `--list`의 정확 표적 8건을 독립 폐기 프로필에서 `--exact --include-ignored --test-threads=1 --nocapture`로 각 한 건씩 실행해 8/8 통과했다. 기본 R01 외부 EXE도 등록 확인 후 정확 1/1 통과했다.

| 표적 | 실제 결과 |
| --- | --- |
| R12 종료 취소와 잠긴 파일 저장 실패 후 채팅 포커스 복원 | 2/2. 각 표적 내부 HWP/HWPX |
| N005 HWPX 4×2, HWP 4×2·3×3 | 3/3 |
| G038 직속 홀수 머리말 순서 HWP/HWPX와 기존 본문 | 3/3 |
| R01 양형식 업무 본문 편집·Undo·승인 매크로 | 1/1. 양형식 정상·외부 파일, 늦은 매크로 거절 포함 |

R12 잠긴 파일은 양형식에서 원본 읽기 및 delete 공유 거절 → 소유 확인창 → 승인 반환값 6 → 접근 권한 오류창 → `save_file=false` → `WM_CLOSE` 반환까지 진행했다. 포커스와 보관 탭의 미저장 상태·원문을 확인했다. 오류 버튼 ID 2는 `drive_locked_close_dialogs`의 단계 1에서만 후보이며, owner, 제목 Jueony, 정확한 오류 메시지가 일치해야 작동한다. 로그에는 실제 버튼 ID가 출력되지 않아 런타임이 어느 ID를 선택했는지 특정하지 않는다.

앱과 파일 종료 후 1753개 보존 경로/지문 각각 차이 0, 37차 읽기 전용 시료 10개 차이 0. 한글 2024, 실계정, 물리 장치 및 운영 설치는 미실행이다. 아래 산출물은 `build/nr26/batch37` 기준이다.

| 파일 | SHA-256 |
| --- | --- |
| isolated-app-tests.exe | 15a0d220500eafdbb5fa6b47dbb85f2d7e9818a1154d2fd3c888de05d7e03ae0 |
| optional-workspace-edit-policy.exe | 9ef7553ab2a0d74c52e8a069cf91e8955aef471e9e9132fbe49cd43bb42b7b41 |
| approved-hwnd/r12_failed_save_on_window_close_restores_chat_focus_with_parked_dirty_tab.stderr.log | cfa11f6429f3d4638be2e528a4d1b3fcdfc5472a41038ceca20d8c4311b11863 |
| approved-hwnd/native_openai_n005_hwpx_4x2.stdout.log | 5c92f1d9af83cf91e7f2cc1b279bfaee525e51f2eae6046a0751681b99126b37 |
| approved-hwnd/g038_native_direct_header_style_order_hwp.stdout.log | f8b420f3b3ff44ef03886130bdef8363ff84f2a130f7ace26abef2b812b94d64 |
| approved-hwnd/g038_native_direct_header_style_order_hwpx.stdout.log | 1db6f09b30f9349f81e88eb600a10fc06f62ad3109fad022f3cfedd327259550 |
| workspace_body_edit_undo_and_approved_macro_in_both_formats.log | 7e76b1362bf687c280dcf1b2a871254456e6f432559727c347fc1add9053195d |
