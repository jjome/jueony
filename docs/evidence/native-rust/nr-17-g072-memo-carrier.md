# NR-17 G072 HWP 메모 carrier와 본문

기준은 `e49c0afdeed7966acd1cf17ac3f0c814ffd78a90`이다. [기존 보존 패치](../../93-storage-table-and-memo-ownership.md)의 HWP 파서는 마지막 보관용 빈 root와 `MEMO_LIST`의 유효한 소유 관계가 확인된 경우에만 carrier를 본문에서 제외하고 메모 본문을 필드에 연결한다. 실제 끝 빈 문단은 일반 본문으로 유지한다.

준비 엔진 `51a97fdb577378f1`의 base와 패치 254개를 확인했다. `memo-tail-owner.patch`의 SHA-256은 `5f4eafa802c6dd9dde96a1def6e187ef1be5b3f7e9a99cf8d4569458d0d0bca0`이다.

체크인된 `win32-point-memo.hwp`의 SHA-256 `573b46fab89e45244043cdec2e927a41276a6ee4d085fe3a0ec687ee0e827ce3`을 대조했다. 서로 다른 구역의 메모 두 개를 읽고 마지막 본문 뒤에 보관용 문단이 노출되지 않는지 확인한다. 쌍인 HWPX 시료를 바탕으로 편집 가능한 일반 문단과 실제 빈 끝 문단이 있는 HWP를 테스트에서 생성한다. HWP에 슬롯이 없는 XML 파라미터는 파생 합성 시료에서만 뺀다. 메모의 Command·Number·앵커·작성자·텍스트는 원래 HWP 시료와 대조한다.

제품 파일 포트에서 원본을 열어 작업 HWP 사본을 만들고 다시 연다. 일반 본문 찾기는 새 문단을 한 번 찾으며 메모 작성자와 텍스트는 검색 결과에 나오지 않는다. carrier 인덱스 편집은 거절된다. 일반 문단 편집 후 같은 형식으로 저장하고 별도 편집기로 다시 연다. 작성자·텍스트·앵커, 실제 빈 끝 문단, 페이지 구조와 원본 바이트를 대조한다.

```powershell
$env:CARGO_PROFILE_TEST_DEBUG = '0'
cargo test --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/g072/target --test native_multipage_storage -- --nocapture
```

`TEMP`와 `TMP`는 worktree의 `build/g072/profiles`를 가리킨다. 독립 한글 재저장과 Win32 메뉴 조작은 이 재현의 실행 범위 밖이다.

Windows GNU 오프라인 저장 통합 테스트 9건이 통과했다. `g072_hwp_memo_carrier_is_not_searchable_or_editable_body`는 없는 carrier 인덱스 읽기와 편집에서 `InvalidRange`를 확인했다. 로그는 `build/g072/product.log`와 `build/g072/engine.log`에 있다.

| SHA-256 대상 | 관측 지문 |
| --- | --- |
| 파생 HWP 원본, 작업 사본 편집 전후 동일 | `e147de795ee90e0c89c9c4b42b01bc95b5963e635287f38afb6b9ef60f9d4878` |
| 본문 편집 후 저장한 작업 사본 | `1bdc19c67861fcee0351b165c6bb5c9d13b064402257b4bac44b163dbbde88ed` |
| 편집 후 저장 전과 새 편집기 재열기 후의 페이지 구조 | `077814710955446e03e1412ad997d35e541217a414cd45b0c60a9cb6c9c9be56` |
