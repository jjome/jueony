# R14 기존 이관과 자격증명 경계

기준 9b911e8b6. 업무 CLI는 명시 v1 내보내기에서 업무·채팅·메시지만 가져온다. 시작 보기와 업무별 반복 치환 정의는 각자의 v1 파일과 저장소를 사용한다. 네이티브 문서별 보기 재시작은 기존 테스트에서 별도로 확인하며, 구형 탭 세션 전체와 자격증명 이관은 지원 범위에 포함되지 않는다. 세 파일 포트의 입력 스키마는 알 수 없는 필드를 거절하며 CredentialStore를 호출하지 않는다. 기존 네이티브 자격증명 유지 동작과 구형 자격증명의 실제 승계는 구분한다.

native_workspace_import의 mixed_legacy_imports_preserve_workspace_and_document_selection_after_restart에 폐기 프로필의 합성 키 저장소 마커를 추가했다. 정상 업무·보기·매크로 가져오기와 재시작 후 마커 바이트 보존, 가짜 credentials 필드가 든 입력 거절과 모듈 스냅샷 보존을 단언한다. 실제 값, 실제 저장소나 CredentialStore 동작을 시험하지 않았다. 제품 로직 변경 없음.

git diff --check 통과. 읽기 전용 #17 메타데이터 재사용 시도는 E0463으로 실패했다. 로그 build/r14/type.log. 새 링크·실행은 하지 않았다. 표적 이름은 mixed_legacy_imports_preserve_workspace_and_document_selection_after_restart다.

## 미지원 환경 백업의 Windows 메뉴 경계

기준 `775e375e293884f5682fc463823bf07988fbf219`. 구형 업무 내보내기는 버전 검사와 미리 보기 지문을 사용한다. 시작 보기 가져오기는 별도 포트로 승인한 파일을 읽어 보호하고 새 백업 버전은 기존 보기 설정을 쓰기 전에 거절한다. 평문 자격증명 거절은 [별도 저장 슬롯 근거](r14-native-v1-plaintext-boundary.md)의 범위이며 이번 표적은 키나 자격증명 파일을 만들거나 열지 않는다.

기존 합성 HWP/HWPX 표적에 활성 업무의 채팅 메시지와 매크로 정의를 배치했다. 실제 시작 보기 가져오기 메뉴와 기존 파일 선택 하니스로 버전 9를 승인한다. 승인 콜백 소비와 미지원 버전 안내가 나타나야 하며, 거절 직후 활성 탭·경로·리비전·배율, 다시 읽은 업무와 채팅 상태, 업무·매크로·보기 설정 및 입력 바이트가 유지되어야 한다. 기존 유효 백업과 새 프로세스 대조는 이어서 실행한다.

```powershell
& $isolatedExe --exact window::window_tabs_test::startup_view_modes_preserve_open_tabs_and_restart_after_backup --include-ignored --test-threads=1 --nocapture
```

제품 코드는 그대로다. 이번 추가 단언은 `git diff --check`를 통과했으며 Windows 타입 검사·실행은 통합 슬롯에 남아 있다.
