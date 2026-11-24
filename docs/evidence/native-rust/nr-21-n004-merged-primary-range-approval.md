# NR-21 N004 병합 주 셀 문단 범위 내부 승인

기준 `a9741abaf109d03f29804e6949d8295a74478a87`. 내부 호출자는 현재 편집기가 봉인할 문단 번호와 비어 있지 않은 UTF-8 범위를 지정한다. 합성 응답의 타입은 슬롯과 교체 문자열만 받는다. 셀·문단 주소나 범위는 응답에서 고를 수 없다. 지원 범위는 기존 수동 편집 엔진이 읽고 쓸 수 있는 최상위 가로 병합 주 셀이다.

검토와 적용에서 편집기 소유자, 문서 리비전, 페이지, 셀, 파일 형식, 원본 지문을 다시 확인한다. 비교 창에는 페이지·셀·문단·바이트 범위와 교체할 부분만 표시한다. 명시 승인 후 현재 문서를 같은 형식의 임시 사본으로 저장하고 재열어 레이아웃과 대상 문단을 대조한다. 이후 기존 수동 엔진 경계로 영역 앞뒤를 보존하며 한 번 적용한다.

Windows GNU Rust 1.93.1과 준비 엔진 `51a97fdb577378f1`의 캐시를 사용했다. 격리 프로필 및 비활성 데스크톱에서 다음 필터를 검증한다.

```powershell
$env:CARGO_TARGET_DIR = Join-Path $PWD 'build/rhwp-wrap/n004-target'
foreach ($filter in @('native_agent_replace_primary_roundtrip', 'native_agent_split_primary_approval_preserves_both_formats')) {
    cargo test --offline --locked -p jueony-editor-native --bin jueony-editor-native --target x86_64-pc-windows-gnu --features 'native-isolated-desktop-tests,model-loopback-tests' $filter -- --nocapture
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
```

정규 메뉴와 외부 모델 wire는 연결하지 않았다. 실제 계정·사용자 프로필·외부 통신 및 복합·중첩 병합 셀은 이 범위에 포함되지 않는다.

## 결과

캐시 기반 `rustc --test`로 생성한 `build/rhwp-wrap/n045-app/n004-internal-tests.exe`에서 두 필터가 통과했다. N004는 HWP·HWPX 각각 여덟 가지 경우를 실행했다. 잘못된 슬롯과 UTF-8 경계, 복수 호출, 제어 문자, 미변경, 미승인 큐 메시지, 취소와 셀 변경을 거절했다. 정상 적용은 두 번째 문단의 일부만 바꿨고, 같은 형식의 파일을 재열어 병합·첫 문단·이웃 셀 보존을 확인했다. Undo 한 번의 결과도 저장·재열어 원문을 확인했다.

| `build/rhwp-wrap/n045-app` 로그 | SHA-256 |
| --- | --- |
| `n004-app.log` | `5df782268d60b3c4f9a2192169c18241a5fc0abc4bfbaa5d0a698e69eefc9eb5` |
| `n004-split.log` | `2fec6d0730c9dc558d10be4fdc4263e6d6cf2da04878a4e17db5331ef425aa52` |
