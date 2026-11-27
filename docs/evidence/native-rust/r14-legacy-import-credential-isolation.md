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

## 구형 열린 탭의 v1 형식 경계

기준 `1e529ba12bd381f0322d1accbd5aac018b185f8f`. WebView의 `apps/editor/src/adapters/storage/indexeddb-workspace.ts`는 IndexedDB v1의 `state`와 `documents` 저장소를 별도로 사용한다. 네이티브 CLI의 `jueony-webview-workspace-export` v1은 업무·채팅·메시지 전용 JSON이다. `legacy_import.rs`의 실제 스키마에는 열린 문서 레코드, 활성 문서, 탭 순서가 없고 알 수 없는 필드를 거절한다. 네이티브 `DocumentTabSession`의 활성 탭과 대기 탭은 창의 메모리 상태다. 업무·문서별 보기와 별도 초안 복구는 탭 목록의 이관 계약을 제공하지 않는다.

기존 혼합 회귀에 같은 이름 줄기를 가진 HWP·HWPX 두 탭의 합성 메타데이터를 첨가했다. 정상 v1을 검토한 뒤 같은 경로를 이 데이터로 바꿨을 때, 공개 미리 보기는 `InvalidLegacyProfile`, 이전 지문으로 빈 대상에 가져오면 `LegacySourceChanged`를 반환해야 한다. 새 대상 스냅샷이 생기지 않고 입력 바이트, 기존 업무·채팅·보기·매크로와 폐기 비밀 슬롯 표식이 보존되는지 확인한다. 실제 IndexedDB나 자격증명 저장소는 사용하지 않는다.

변환을 추가하려면 명시적으로 내보낸 버전 있는 탭 형식과 업무·문서 소유 ID, 순서·활성 탭, 경로/내용 지문, 중복 또는 변경된 원본의 처리 규약이 선행되어야 한다. 이번 후보의 검사는 `git diff --check`이며 Windows 실행은 미실행이다.

```powershell
& $isolatedImportTest --exact mixed_legacy_imports_preserve_workspace_and_document_selection_after_restart --test-threads=1 --nocapture
```
