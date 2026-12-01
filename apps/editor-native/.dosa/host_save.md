# 열린 문서의 저장 유스케이스

이 문서는 `apps/editor-native/src/host_save.rs`와 대응한다. 열린 문서의 모든 저장을 한 순서로 수행하고 실패한 단계를 알려 준다. [비공개 host](host.md) · [Windows 파일 저장 어댑터](adapters/file_storage.md) · [저장 계약](../../../docs/107-native-file-storage.md)

## 자기 계약과 사용 계약

`Host::save_bound_in_order`는 바인딩된 파일에, `Host::save_new_in_order`는 아직 없는 새 경로에 저장한다. `save_document`, `save_document_with_history`, `save_with_automatic_history`, `save_new_file`이 이 두 함수를 부른다.

| 단계 | 하는 일 | 실패할 때 현재 파일 |
| --- | --- | --- |
| 인코딩 | 정확한 개정을 대상 파일 형식의 바이트로 만든다 | 그대로. 바인딩 유지 |
| 게시 | 파일 어댑터가 임시 파일·flush·원본 확인·생성 또는 교체·읽기 확인을 한다 | 게시 전 거절이면 그대로. 읽기 확인 실패면 바뀌었을 수 있고 같은 바인딩의 후속 쓰기를 막는다 |
| 후속 작업 | 검증된 영수증·바이트와 파일 지문 전후 값을 호출자에게 준다(업무 이력 등) | 검증된 저장에서만 실행된다 |

새 경로 저장은 검증된 게시 뒤에만 문서를 새 파일에 바인딩한다. 읽기 전용으로 봉인한 문서는 파일 작업 전에 거절한다.

`FileError::save_stage()`는 `SaveStage::Encode`·`Disk`·`Readback` 중 하나를 돌려주고, `SaveStage::current_file_unchanged()`는 `Readback`에서만 거짓이다. 앱은 이 값으로 인코딩·디스크·읽기 검증 실패를 구별해 안내한다.

## 로컬 IPR

1. 문서와 개정을 확인한다. 바인딩 저장이면 바인딩을, 새 경로 저장이면 존재하지 않는 대상을 준비한다.
2. 대상 형식으로 인코딩한다.
3. 파일 지문을 읽고 검증 게시한다.
4. 게시가 검증되면 후속 작업을 실행하고, 새 경로 저장이면 바인딩을 교체한다.

## 로컬 IPR · 바인딩을 바꾸지 않는 사본

스타일 사본 2종, 암호 사본, 바인딩된 HWP 합계 사본, 빈 이야기 검토 사본은 `save_copy`를 거친다. 단계는 새 대상 준비(Disk) → 요구 형식 확인(Encode) → 인코딩(Encode) → 파생 원본 보류(Disk) → 검증 게시(Disk·Readback) 순서다. 원본 보류는 게시가 끝날 때까지 유지되고, 호출자가 앞선 검사에서 이미 잡은 보류는 그대로 넘겨받아 끊김 없이 이어진다. 빈 이야기 검토 사본은 원본에서 파생되므로 대상보다 먼저 인코딩하고, 작성기 범위 밖 원본이면 대상을 만들지 않고 거짓을 돌려준다. 업무 이력 복원은 두 단계다. `prepare_bound_history_restore`가 편집 정책·형식을 확인하고 선택한 저장본 바이트를 문서로 연다. 여기서 거절되면 파일도 이력도 바뀌지 않는다. 호출자는 그 뒤에 현재 파일의 복원 전 버전(`before-restore-…`)을 기록하고, `commit_bound_history_restore`가 `save_to_binding`으로 게시한 뒤 검증되면 새 문서 ID에 다시 바인딩한다.
