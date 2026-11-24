# G091 v4 캡처 쪽 증거 판독 계약

기준은 `94eb875f8a6369c415cccccee62f87e9c9fe0ec3`이며 준비 엔진은 255패치 `14adbbf83c779371`이다.

기존 식별자와 헤더 구조를 그대로 해석한다. 합성 v4는 반드시 글상자 선택을 포함하며, 기존 52바이트 선택 바로 뒤에 0부터 세는 4바이트 리틀 엔디언 쪽 인덱스가 있어야 한다. 두 번째 쪽까지는 기존 경로가 처리하므로 v4는 `2..u32::MAX`만 받는다. 상한은 대상 쪽의 끝 인덱스를 넘치지 않게 계산하기 위한 판독 조건이다. 문서의 실제 총 쪽과 맞는지는 향후 조판 복원 경계가 확인해야 한다.

헤더의 레코드 키와 문서 포맷 서명, payload 길이, 선택·쪽·메타데이터를 포함한 해시를 확인한 경우에만 `DraftSnapshot::captured_text_box_selection`으로 쪽과 선택을 함께 제공한다. 기존 `text_box_selection` 경로에는 v4 선택을 제공하지 않으므로 기존 첫·두 번째 쪽 로직이 이를 자기 선택으로 소비하지 않는다. 메타데이터나 선택을 다시 지정하면 읽기 증거가 제거된다. 기본 writer는 계속 v3를 발행하며 v4 선택을 v3 선택으로 자동 복제하지 않는다. 같은 리비전에서 기존 v4를 v3로 덮어쓰는 요청도 거절된다.

합성 HWP·HWPX 서명을 사용한 표적 계약은 유효 v4 읽기, 다른 키의 바이트 동일 사본, 잘못된 payload 길이와 쪽 오프셋, 선택 플래그 누락, 잘린 payload·쪽, 체크섬·본문·선택·쪽 변조를 검사한다. 잘못된 쪽 값은 해시를 다시 계산해도 거절된다. 기존 v1·v2 읽기 및 재시도, v3 무결성과 선택 메타데이터 검사를 별도로 실행한다.

```powershell
$base = 'recovery_store::tests'
foreach ($case in @('captured_page_schema_reads_only_intact_bounded_evidence_in_both_formats',
    'legacy_schemas_open_and_retry_beside_integrity_schema_in_both_formats',
    'integrity_schema_covers_every_field_and_isolates_damage_in_both_formats',
    'draft_text_box_metadata_is_bound_to_the_verified_draft_envelope')) {
    & $contractExe --exact "${base}::$case" --nocapture --test-threads=1
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
```

기존 GNU Rust 1.93.1 의존성 및 준비 엔진 캐시를 읽어 래퍼와 라이브러리 테스트 대상만 직접 컴파일했다. 전체 Cargo·릴리스·Win32 GUI 빌드 없이 라이브러리의 위 네 계약만 실행했다. 외부 합성 파일·정규 설치본·실제 프로필은 사용하지 않았다. 이 계약은 복구 봉투 판독을 검증한다. v4 쓰기 기본 활성화와 실제 세 번째 쪽 복원은 후속 범위다.

네 계약은 각각 0.38초, 0.36초, 0.63초, 0.08초에 통과했다. 종료 코드는 0이었다. 라이브러리 하니스 SHA-256은 `ee579d120dc160e712064cd6502bce1dc694978e2da1f970316f102a13666dbe`이고 준비 매니페스트 SHA-256은 `6a05192acc56c0fcdec2d5bcdb51fef90b3da093968852c1cf4dd8c486b21b23`이다. 엔진 아카이브 SHA-256은 `11bfd00388705aada41f13d0ae469ba9ab8d4a4d31119c0b522400d2bc6748a7`이었다.
