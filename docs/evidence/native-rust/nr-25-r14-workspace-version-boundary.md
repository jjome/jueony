# R14 휴대용 Windows 키트의 업무 데이터 버전 검증

`d9dd496e446906c63d518c79de13184d6e771ee6`과 정규 엔진 259 `41f7050456583572`의 배포 ZIP에서 업무 CLI를 추출했다. 패키지 매니페스트를 확인하고 폐기 저장소에서 CLI 15회를 실행했다. 정상 7건은 종료 0, 세 가지 미래 버전의 거절 8건은 종료 1로 모두 기대 결과와 일치했다. [원본 Windows 키트 및 패키지 검증](nr-25-d9dd496e4-windows-kit.md)

| 합성 입력 | 제품 경로와 확인 결과 |
| --- | --- |
| 정상 v1 내보내기 | `preview`와 지문이 일치하는 `import` 후 `inspect`에서 두 업무와 두 합성 채팅을 확인했다. |
| `exportVersion=2` | `preview`와 `import`가 버전 오류를 반환했다. 빈 저장소에는 새 파일이 생기지 않았고, 기존 v1 저장소의 파일 목록·크기·SHA-256은 같았다. 거절된 빈 저장소에 v1을 가져와 두 업무를 다시 열었다. |
| `state.version=2` | 별도로 만든 입력에서 같은 거절과 보존을 확인했다. 정상 v1 재시도 후 두 업무를 다시 열었다. |
| 네이티브 저장소 `schema=99` | `inspect`와 정상 v1 `import`가 저장 스키마 오류를 반환했다. 지원하지 않는 저장 파일의 목록·크기·SHA-256을 유지했다. |

`preview <내보내기>` 뒤 `import <내보내기> <폐기 저장소> <내보내기 SHA-256>`와 `inspect <폐기 저장소>`를 사용했다. 미래 버전 입력은 정상 v1 시료를 복제한 뒤 표의 필드 하나만 바꿔 만들었다. 지원하지 않는 네이티브 스키마도 정상 파일의 별도 사본에서 시험했다. ZIP, 추출한 패키지 파일과 정상 입력의 전후 감사 결과는 동일했다.

| 확인 파일 | SHA-256 |
| --- | --- |
| 배포 ZIP | `bd81154a11c5cc046b1b4c672fd3517a8dd4d24bd6d2ff1960691bdf48560bef` |
| 추출한 업무 CLI | `52658318d957fe07e95604e4f12bb982ebb0688ad0a32d77e5def64fb0794f1b` |
| 결과 `build/nr25/r14-d9dd496e4-versions/r14-results.json` | `175eac63ecdf62a0751b7193554202b18a34143f985d46e9370c90f589a91cf4` |
| 격리 실행 `build/nr25/p259/verify-r14-future-versions.ps1` | `ca85abcb70857a5745ea2dffcb087bd3178aa5cd2dc519a6d040883ff65e8f85` |

검증 범위는 배포 업무 CLI의 미래 버전 거절과 기존 데이터 보존이다. GUI 전체 상태 복원, 혼합 레거시 프로필, Windows DPAPI와 기존 실제 자격증명 검증이 남아 있다.

## 정규 261의 업무 소유와 Windows 보호 저장소

정규 261의 132차 봉인 라이브러리 실행 파일로 각각 별도의 폐기 디렉터리에서 3건을 실행했다. AppContainer와 폐기 Known Folder 설정을 확인했다. 각 표적은 1건을 실행해 종료 0이었다.

| 표적 | 확인 범위 |
| --- | --- |
| `imports_legacy_workspace_and_chat_ownership_across_process_restart` | 레거시 가져오기 뒤 별도 프로세스가 두 업무와 채팅의 각 소유 관계를 다시 읽음. |
| `plaintext_at_native_slot_is_rejected_without_rewrite` | 네이티브 슬롯의 합성 평문을 손상 입력으로 거절하고 바이트를 그대로 보존. |
| `current_user_key_restores_in_a_new_process` | 별도의 쓰기·읽기 자식 프로세스가 각 1건을 통과. Windows DPAPI로 보호한 합성 키를 같은 OS 사용자 경계에서 다시 읽음. |

시험 로그에 키 값을 남기지 않았다. 실행 파일 SHA-256은 `5ac43e2c214bf5ce6fc77db4d9ec622e4c4c2d375672c493da04c686bc0fd6df`, `build/nr25/r14-b132-sealed-restart/r14-results.json` SHA-256은 `2ef299f62a942f418cf771aefec35113e0397d7d21590630f713e825087d9a3f`다. 동일 프로필에서 업무 가져오기와 DPAPI를 함께 대조하는 실기 및 실제 자격증명은 후속이다.

## 135차 동일 프로필의 혼합 레거시 가져오기

정규 261의 실제 업무 CLI로 한 폐기 프로필의 v1 업무·채팅, 매크로와 보기 상태를 가져왔다. 가져오기 전 네이티브 Windows DPAPI 슬롯을 만들어 둔 뒤 암호문 지문과 파일 목록, 공개 자격증명 포트의 합성 키 복원을 대조했다. 현재 프로세스와 새 프로세스에서 같은 슬롯을 읽었고, 기존 불투명 레거시 표식과 분리된 스코프를 보존했다. 실제 키나 보호된 원문을 로그에 남기지 않았다.

`mixed_legacy_imports_preserve_native_dpapi_slot_after_restart`가 지정 실행 1건, 종료 0이었다. 같은 동결 소스에서 빌드한 업무 CLI SHA-256 `71e69c1cc8219667afd9dee7cadeb7e068eb8beeaac7d2991bb118c0282cba7a`, 시험 EXE SHA-256 `7c8ed2c5701d16bdc017bad9e8e54411ad5629506cb95478a16e2250904df5be`, 원시 `build/nr26/preserved-batch135-r14/results.json` SHA-256 `6b8313760a9813da5744e8b5285bda1659dc3adf25978cd5529a69fb2f52eaaa`. 실제 사용자 자격증명 승계와 전체 GUI 상태 호환은 후속이다.
