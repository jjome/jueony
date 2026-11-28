# NR-23 N038 셀 가운데 정렬의 기록과 재생

업무 기록 창에서 직접 선택한 셀의 가운데 정렬을 검토한 뒤 저장하거나 재생할 수 있다. 한 쪽 2×2 평면 표의 단일 문단을 검증한 A033 사본 경로를 사용한다. 같은 형식, 표·셀 소유, 텍스트와 격자, 변경 전 서식을 확인한다. 기록은 기존 업무 기록 동작에서 선택하며, 재생은 별도 승인 뒤 모델 추가 호출 없이 적용한다. 스키마 31의 단일 기록을 추가했고 기존 기록을 읽는 경로를 보존했다.

정규 엔진 259 `41f7050456583572`와 기준 `19a0fcfbcf737b3d2b34d231c8c6f49bcc2e0645`의 격리 후보에서 Windows GNU locked/offline/jobs 1로 두 표적을 실행했다. 제품과 시험 변경의 patch ID `af300d5020fae5b5c46a15243e002a1f5cd787a5`는 로컬 적용과 일치한다. 같은 동결 앱에는 별도 R12 업무 목록 조회 후보가 포함돼 있었다.

| 실제 표적 | 결과 | 봉인 EXE SHA-256 |
| --- | --- | --- |
| `macro_replay::cell_center_recording::n038_cell_center_recording_replays_only_the_reviewed_cell_in_both_formats` | 1건, 종료 0 | `147bb507b815a66c9f96207fdb08e69b15541a4e171fb27c53f4479bd6e9a538` |
| `window::window_model_agent_test::manual_macro_model_test::n038_cell_center_library_button_records_and_replays_both_formats` | 1건, 종료 0 | `51cb0cf7aab4d52e2d0eee786697acf099bb083991c561fde9fc32033fe8d49b` |

양형식 라이브러리 시험은 승인 취소, 선택 이동과 기존 정렬 불일치 거절, 기록 게시 실패 뒤 원복, 같은 형식 재열기와 한 번 Undo를 확인했다. 실제 업무 기록 창에서 셀 클릭, 승인·취소, 다른 사본에서 재생, 재열기 뒤 대상과 이웃 셀의 정렬, 한 번 Undo를 각각 확인했다. 원본·재생 입력과 업무 기록의 바이트는 대조 전후 유지됐다.

원시와 실행 파일은 `build/nr26/preserved-batch122-stock`에 있다. 다양한 표 구조와 복합 서식은 N038의 후속 범위다.

## 143차 셀 좌우 정렬 기록·재생 라이브러리 검증

정규 262와 `892668655e7ff4cc4657281620c6e9a7c69d0faa` 위에서 좌우 정렬 기록 후보를 검증했다. HWP·HWPX의 왼쪽·오른쪽 목표마다 현재 가운데 정렬과 정확한 변경 방향을 기록하고, 스키마 32를 다시 읽어 같은 바이트인지 확인했다. 다른 방향·이웃 셀·바뀐 문서·같은 바이트로 교체된 원본 거절, 기록 게시 실패의 원복과 Undo 부재, 승인한 재생 후 저장·재열기 및 한 번 Undo를 확인했다. 원본과 이웃 셀의 텍스트·정렬을 보존했다. 기존 가운데 정렬 기록 스키마 31의 직렬화와 재생도 대조했다.

`n038_cell_side_alignment_records_exact_before_and_target_in_both_formats`와 `n038_cell_center_recording_replays_only_the_reviewed_cell_in_both_formats`는 각각 실제 1건, 종료 0이었다. 첫 앱 빌드는 공통 ModelJob의 합성 시험 가져오기와 가시성 컴파일 오류에서 중단됐다. 격리 Win32 업무 기록 창의 좌우·가운데 대조와 제품 반영은 후속이다. [합성 시험 빌드 교정](nr-21-r12-modeljob-cancel-wire.md#143차-합성-시험-빌드-교정)

후보 패치 SHA-256 `49b2f8cd69eaa6a296f690e78e128c0b663146aec0585793e193e257c9044fcd`, 봉인 EXE SHA-256 `4731afc83e8d7fea8266c63f3c7fdd32d41847f93799ea3e6bfceb70e8025563`, 라이브러리 결과 `d376a1644f3bf46efb0be59db169a46d490be1073bebac50cfc4468697347b58`. 원시 `build/nr26/preserved-batch143-n038-library`.

## 149차 실제 목록 선택과 격리 데스크톱 종료

144차 좌우 정렬의 Windows 드라이버는 가운데 버튼에서만 목록의 항목을 선택했다. 좌우 버튼에도 같은 절차를 추가해 정규 263에서 두 표적을 다시 실행했다. 가운데 정렬은 실제 1건, 종료 0이었다. 좌우 정렬은 실제 1건을 실행하고 공용 `CloseDesktop` 단언에서 종료 101이었다. 같은 봉인 EXE를 별도 프로필과 프로세스로 다시 실행했을 때도 같은 결과를 얻었다.

공용 하니스는 데스크톱 닫기 결과를 먼저 단언하므로 내부 검수 결과를 확정할 수 없다. 닫기 검사를 유지한 채 방향, Win32 오류, 남은 스레드와 앞선 시험 단언을 기록하는 다음 실행을 준비했다.

봉인 EXE SHA-256 `9a1abd3f58eaead4e97ce072239cf882228bc0f3b95418a68817333e940f5cb2`, 원시 `build/nr26/preserved-batch149-n038/actual/results.json` SHA-256 `e97cc190d214ea631b5c8ae294a7934375f281636fc24984fe9e5a92eb885328`, 재실행 `build/nr26/n038-b149-fresh/during-b152/results.json` SHA-256 `f53d2db0cd4d88553b1c9d0b7024f85b36e9d7e47b20ef9b848f9a650c62c63d`.

## 155차 정리 실패 위치 확인

정규 263의 149차 후보에 진단을 추가해 같은 가운데 표적과 좌우 표적을 각각 한 건 실행했다. 가운데는 종료 0이었다. 좌우 표적은 오른쪽 데스크톱의 시험 본문 종료와 작업 스레드 합류를 확인한 뒤 `CloseDesktop`에서 `0x800700AA`를 반환해 종료 101이었다. 진단 시점에 같은 데스크톱 핸들이 연결된 프로세스 스레드 두 개를 확인했고, 두 스레드 모두 시험 호출자와 합류한 작업 스레드와 달랐다. 실패 단언을 유지했으며 좌우 표적은 검증 대기 상태다.

진단 패치 SHA-256 `4d005c4e0809d4a36d2ec94161414e2aec7676ac005bf2998b882d98be79ee32`. 원시 `build/nr26/preserved-batch155-n038/actual/results.json` SHA-256 `4201010a6b412598aefaa6c0c7e4db374ac884bd03b1d5f924ee72ec64ebd265`, 종료 진단 stderr SHA-256 `7567d9df057206fbf4b7111a202bcaec2cf90f2b13d4218117c389a2c240cee8`.
