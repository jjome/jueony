# R01 · 공개 파일 저장과 문서 수명

기준 `2ca4837c6543a04c1a56d01e7700fba018c0562e`. migration CSV의 R01과 작업 계획의 NR-03/NR-06을 대조했다.

- `lib.rs`가 `DocumentVersion`, 문서 결과 타입과 `SaveReceipt`를 공개한다. `contracts.rs`의 `DocumentEngine` 및 `domain/model.rs`의 문서 DTO는 Agent·매크로·provider 구현을 가져오지 않는다. `jueony.rs`의 일반 저장은 `Host`의 문서·개정 확인과 `FileBinding`의 검증 저장으로 내려간다.
- `DocumentId`는 프로세스 내 살아 있는 문서 수명, `revision`은 그 문서의 정확한 인메모리 개정이다. 다른 편집기의 같은 개정과 같은 편집기의 이전 개정에 대한 양형식 저장 거절 및 성공 영수증은 기존 공개 소비자 실행에 있다. [공개 저장 소유권](r01-native-save-ownership-afa8b501.md)
- 본문 위치와 범위는 UTF-8 바이트 경계, 캐럿 및 쪽 배치는 쪽 안 DIP, 물리 용지는 HWPUNIT으로 정의한다. `SaveReceipt`는 확인된 버전·형식·경로를 뜻하며 파일 게시 뒤 확인 실패는 `OutcomeUnknown`으로 구분한다. [공개 파사드](../../../apps/editor-native/.dosa/jueony.md), [읽기·저장 실패](nr-21-n032-bound-save-readback-retry.md)

남은 직접 검증은 같은 편집기에서 같은 파일을 닫고 다시 열어 **개정 숫자가 같은 새 문서**를 얻은 뒤 예전 수명의 공개 저장 권한을 확인하는 것이다. 새 exact는 HWP/HWPX에서 이전 버전의 일반 저장과 Save As가 `DocumentNotFound`로 거절되고 새 파일이 생기지 않는지 확인한다. 현재 버전의 Save As는 버전·형식·경로 영수증과 사본 재열기 결과를 대조한다. 기존 파일은 전후 바이트를 비교한다. 제품 구현 변경은 없다.

```powershell
& $nativeFileFlowExe --exact closed_document_version_cannot_save_after_reopening_the_same_file --nocapture
```

66차의 동결 소스 `fa69d49d17b224d4b2951540641e9ccabd6deceb`에서 위 정규 파일 시험은 1건 통과, 종료 코드 0이었다. 같은 파일을 다시 열어 개정 번호가 같은 새 문서를 만들어도 이전 수명의 일반 저장과 다른 이름 저장은 거절됐다. 현재 버전의 영수증과 사본 재열기 결과를 대조했다. 앞서 확인한 편집기 간 소유권, 개정, 단위와 파일 결과 계약과 함께 네이티브 R01의 완료 근거로 기록한다. [66차 Windows 검수](nr-26-batch66-windows.md)
