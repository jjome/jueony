# G091 v3 문서와 선택 동반 레코드

기준 `2ed35d81fa52a1a9eabf9a7c2a52a42aa5cf96b3`, 준비 엔진 `14adbbf83c779371`의 255개 패치. 이 후보는 테스트 계약이다. 운영 writer·판독·복구 메뉴에는 연결하지 않았다.

v3 본문을 먼저 기존 임시 파일·교체 경계로 발행한다. 선택 증거는 같은 레코드 키의 별도 확장자에 임시 파일로 쓰고 flush한 뒤 교체한다. 기존 열거기는 `.snapshot`만 인식하므로 구판은 새 동반 파일을 무시하고 v3 문서를 읽는다. 새 판독기는 단일 검증 v3 스냅샷을 기준으로 동반 레코드 키·업무·문서 ID·리비전·포맷·payload SHA-256을 모두 대조한다. 실제 연결 시 현재 업무 범위와 v3 메타데이터의 업무도 일치해야 한다. 비교가 실패하면 선택 없이 해당 v3 문서만 복구한다.

두 파일의 동시 교체에 기대지 않는다. 발행기를 구현할 경우 기존 쓰기 잠금 안에서 v3 헤드를 다시 검증한 뒤 선택을 교체한다. 읽기는 두 레코드를 각각 검증한 뒤 일치하는 조합에만 선택을 붙인다. 기본 기록이 없는 선택은 고아로 간주한다. 고아 정리는 동반 파일만 대상으로 삼는다. 표적 계약은 현 v4 포맷을 재사용해 payload를 복사한다. 운영 구현에서는 대용량 문서의 중복을 피하기 위해 키와 SHA를 담은 작은 레코드를 별도 버전으로 검토한다.

폐기 디렉터리에서 실제 인코딩한 합성 HWP·HWPX로 동반 발행 실패, 저장소 재열기, 체크섬 손상, 업무·문서·리비전·payload 불일치, v3 원본 바이트 보존과 고아 무시를 검사한다. 저장소 재열기는 프로세스 강제 종료나 구판 바이너리 실행을 대체하지 않는다.

```powershell
& $testExe --exact recovery_store::tests::optional_v4_companion_never_replaces_v3_document_in_both_formats --test-threads=1
& $testExe --exact recovery_store::tests::legacy_schemas_open_and_retry_beside_integrity_schema_in_both_formats --test-threads=1
```

준비 매니페스트의 255개 패치 해시를 대조하고 기존 GNU Rust 1.93.1 엔진·래퍼·의존성 캐시로 라이브러리 하니스만 직접 빌드했다. 하니스 SHA-256 `06dc20041acf50b727a59b0eda86b27f900bdce9d5098754861f1bc95ead0b0b`에서 동반 발행과 v1~v3 호환 검사 각각 0.53초, 0.60초에 통과했다.
