# G091 합성 v4 인코딩 계약

기준 `dd2b6e79be4f8e855d78541e0b787e6bb6ecafbe`, 준비 엔진 `14adbbf83c779371`의 255개 패치. 테스트 전용 `encode_captured_page_candidate`는 파일을 열거나 발행하지 않고 레코드 바이트를 반환한다. 호출자가 제공한 조판 후보의 쪽·총 쪽 범위와 소유 주소·텍스트를 기존 선택에 대조해 UTF-8 경계까지 검증한다. 이 합성 계약에서 실제 조판을 실행하지 않는다.

양형식 봉투에서 같은 입력의 바이트 동일성, 인코딩 직후 기존 v3 파일 보존, 실제 판독기의 쪽 및 선택 일치, 다른 키의 복사본, 범위·텍스트·소유자·해시·오프셋 변조와 잘림을 검사한다. 제품 writer와 복구 메뉴는 기존 v3 경로를 사용한다.

```powershell
& $testExe --exact recovery_store::tests::captured_page_schema_reads_only_intact_bounded_evidence_in_both_formats --test-threads=1
& $testExe --exact recovery_store::tests::legacy_schemas_open_and_retry_beside_integrity_schema_in_both_formats --test-threads=1
& $testExe --exact recovery_store::tests::integrity_schema_covers_every_field_and_isolates_damage_in_both_formats --test-threads=1
```

Rust 1.93.1 GNU에서 사전 준비 엔진과 의존성 아카이브를 재사용했다. 이전 래퍼 캐시는 기준에 추가된 PNG 페이지 포트가 없어 현재 래퍼를 다시 연결하고 라이브러리 하니스만 직접 빌드했다. 전체 Cargo·릴리스·GUI 빌드는 범위 밖이다.

세 표적은 각각 0.53초, 0.45초, 1.10초에 통과했다. 하니스 SHA-256은 `28c1056ec7c54f96b2e66f6b5552609f76e62cef97b86b9f2459723364559f66`이다.
