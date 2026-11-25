# N010 점 구분 날짜 채우기

기준 `5422f487d534615a028c833629c151c06717f885`. 공식 준비 엔진 `2d33cc40da36477e`의 256개 패치 SHA-256을 대조했다. 기존 Windows GNU 오프라인 캐시를 전용 작업트리로 복사했고 다른 작업의 빌드 출력은 사용 중에 수정하지 않았다.

기존 한 축 날짜 채우기의 시작 셀은 ASCII 숫자 4/2/2 자리와 같은 구분자 두 개를 요구한다. 하이픈과 점만 허용하며, 결과에는 시작 셀의 구분자를 사용한다. 날짜 계산, 월말 보정, 일/월/년 증분, 기존 미리보기와 사용자 승인, 단일 편집 이력은 기존 경로를 사용한다. 메뉴의 기존 오류 안내에 두 표기를 표시한다. 채우기 대상의 기존 값은 승인 대상이므로 날짜 형식 판정은 시작 셀 한 값에만 적용한다.

래퍼의 날짜 시리즈 표적은 두 구분자로 일/월/년, 윤년·월말 및 HWP/HWPX 재열기와 연속 셀 롤백을 검사한다. 도메인 표적은 두 형식 입력을 같은 형식으로 저장·재열기하고, 미리보기, 오래된 버전, 다른 열, 단일 Undo, 섞인 구분자와 범위 초과 시의 빈 이력을 확인한다.

```powershell
$cargoArgs = @('--offline','--locked','-j','1','--target','x86_64-pc-windows-gnu','--target-dir','build/rhwp-wrap/n010-target')
cargo test @cargoArgs --manifest-path apps/editor-native/Cargo.toml --lib n010_date_fill -- --nocapture --test-threads=1
cargo test @cargoArgs --manifest-path engine/rhwp-wrap/Cargo.toml --test table_dates -- --nocapture --test-threads=1
```

도메인 표적 1건, 래퍼 표적 3건 통과. 실패 0건. 도메인 로그 SHA-256은 d7f293303729abac85c8973fb516b5529dd7c6ef430d4f3a12328d6661241432, 래퍼 로그 SHA-256은 de1aba5e5c64a630a3073af5b83e00a1024d613e95e2d0289aade95f5c97c1fa.

실행 로그는 `build/rhwp-wrap/n010-domain.log`와 `build/rhwp-wrap/n010-wrapper.log`다. 실제 Win32·한글 앱, 전체 빌드·릴리스는 이번 검증 범위 밖이다.
