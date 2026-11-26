# NR-26 33차 Windows 통합 검수

기준 local main `43b5f1f6163585785a415dba6ae4f5915e5bb0d3`. `9b911e8b6`까지 apps·engine·scripts의 차이 경로는 0이다. G039 `4936e5e82 3f5b8ff9`, R04 `196f37a9d 998876198`, R12 `e0ace172c 8148a0d61 953ccd01d cf400506a b4c7f99a`, Excel C2 `b61ded9b 83ea8994`를 순서대로 적용한 준비 소스는 `8f9bdb0729faad3d4a3bd7a1fd1a2ce2bec2efe2`이다. 준비 소스의 일반·격리 타입 두 구성은 종료 0이었다. 앱은 링크하지 않았다.

R11 `30898555805f4cb796811f22bba4966bc700547f`를 추가한 최종 소스는 `095eefb46fb732c03775b1ec20bbbf1f38fad009`, 트리 `3050dbad997e3a8d8708dc0ac5f8026b5dd21ac6`이다. 최종 아카이브 SHA-256 `03f27ebb0444e95903a18afe8f694b6d1a7f871647a21a5dddff79e4fc788d32`. 공식 257패치 엔진 `ccf528d99a449241`, 준비 매니페스트 SHA-256 `51a72caca05a4f5c6cc8eb43a2b6fb249e511aba24df3d6eb08b49efb11f0390`. 메뉴 enum의 자동 증가 값 포함 294개, 중복 0. 1822는 PageNumberPlacement, 1852는 ParagraphStyleAlignment다.

새 G039 읽기 전용 사본을 기존 6개 합성 시료와 함께 `JUEONY_G039_SYNTHETIC_FIXTURES`로 지정했다. nested.hwp SHA-256 `c9c96755576e50f9f1755f7651881cf6f6561dcdecc940037433cd167d2ac0b3`, nested.hwpx `dae66bf1e2141b5357f690c396267f515d87e47804e0d722b5780661fd63da68`. Excel은 저장소의 합성 `ranked_fixture("이전")`의 현행 C2를 사용한다. `apps/editor-native/tests/support/excel_fixture.rs` SHA-256 `d4c959db1b980da441e200f6bb7da0a0e865a416606c266b6118c728aeb6b67e`.

검수 명령은 `build/nr26/batch33-final/run-core.ps1 -IsolatedSlotConfirmed`와 `run-file-lib.ps1`이다. 기본 명령은 Windows GNU `--release --locked --offline --jobs 1`, 격리 앱은 `native-isolated-desktop-tests,model-loopback-tests`를 추가한다. 실행 파일별 `--list`로 이름을 확정하고 각 표적은 독립 폐기 프로필에서 정확히 한 건씩 실행한다. 이전 실행 기록·앱 및 파일 EXE·시료를 포함한 1276개 경로와 해시를 최종 시작 전에 기록했다. 실제 계정·한글 2024·장치·운영 설치는 범위 밖이다.

## 실행 결과

일반·격리 타입과 격리 앱 단일 링크는 모두 종료 0. Win32 15건 중 14건 통과, 시간 초과 1건. 각 표적은 독립 폐기 프로필에서 `--exact --include-ignored --test-threads=1 --nocapture`로 실제 한 건씩 실행했다. `--list --ignored`에서 G039 8건, Excel·본문 대조 2건, 매크로 2건이 기본 제외였다.

| Win32 | 결과 |
| --- | --- |
| G039 본문·머리말·직속 각주·중첩 셀의 HWP/HWPX | 8/8 통과 |
| R04 쪽 번호 메뉴 HWP/HWPX | 1/1 통과 |
| R12 종료 취소 뒤 채팅 포커스 복원 | 1/1 통과 |
| R12 잠긴 파일 저장 실패 뒤 채팅 포커스 복원 | 90초 시간 초과 |
| Excel C2·본문 인용 승인 메뉴 | 2/2 통과 |
| R11 이름 변경과 양형식 셀 기록·복잡 셀 거절 | 2/2 통과 |

R12 저장 실패는 HWP에서 미저장 시료 생성까지 도달했다. 이후 저장 확인, 파일 오류 표시·닫기, 포커스 복원 및 HWPX 도달을 입증하는 로그가 없다. 시간 초과 후 남은 격리 자식 한 개만 정확한 EXE 경로·표적 인자·종료된 부모를 대조한 뒤 정리했다. `r12-timeout-cleanup.log`에 기록했다.

비GUI는 매크로 이름 변경 파일 2/2, 쪽번호 façade 파일 1/1, Excel 라이브러리 3/3, 기본 R10 파일 2/2로 총 8/8 통과했다. 첫 R10 빌드는 격리 feature가 파일의 cfg에 의해 등록 전체를 제외해 0건이었고, 당시 EXE와 목록·로그를 유지했다. `run-r10-default.ps1`로 같은 고정 소스의 `--test native_r10_context_boundary`만 기본 feature로 빌드·등록해 `approved_excel_citation_edit_records_git_only_on_apply`와 `approved_citation_body_edit_rejects_stale_source_before_mutating`를 각각 한 건씩 실행했다. 양형식 승인 적용의 Git 이력 및 오래된 인용·외부 변경 거절을 확인했다.

이전 1276개 경로·지문은 Win32, 비GUI 및 R10 재실행 뒤 각각 차이 0이었다. G039 시료 8개도 Win32 전후 차이 0이다. 아래 파일은 `build/nr26/batch33-final` 기준이다.

| 산출물 | SHA-256 |
| --- | --- |
| isolated-app-tests.exe | 8807139925255a124a0af4d6fe8d7a1298c996633009f24e28e9c47c5d83c2ef |
| optional-excel-lib.exe | 962efb8ca210d90fdb9058abb2633b7f4fd9060f716cd290f7e5748f305e46b8 |
| optional-macro-rename.exe | 55980945ab91049c94a235fdaa53cbfb997366f69f917ea49a62b280bd2d6963 |
| optional-page-number.exe | 73b846566b0e09ec8bcf57084a2b6077e8c896969b2226be524aaf9a466f11fa |
| optional-excel-r10.exe (0건) | 3aa53a308e2125fe36d9f40ef9ca91373f400554466eae23a41226345f4b1bc3 |
| optional-excel-r10-default.exe | aae554944894a63759dc95ada98c726cf8a39d4ca70d9b0a22695fa519e26328 |
| type-regular.log | 3d32f58d2541825d8d99b18b14d7a359aa1def1865fe9281c8cb8a01e0bad421 |
| type-isolated.log | 3fed4d8986d804421c9cbf9c1ce73b8a586aee836533d9a21a0804dae603bed3 |
| approved-hwnd/r12_failed_save_on_window_close_restores_chat_focus_with_parked_dirty_tab.stdout.log | 45f97b486f543acfe9ebab373a6486fd1f5db3c13de4d9c87d2744e5b36d64cc |
| r10-default-approved_excel_citation_edit_records_git_only_on_apply.log | d17fac5b6a130295733659850777146e9f4d30b8d141217b377a60f466cd4124 |
| r10-default-approved_citation_body_edit_rejects_stale_source_before_mutating.log | 9667d1b26d7a6185449fb9158c344ff7f87ac28132e5a057132c5694a60f3806 |
