# NR-12 표 쪽 나눔과 제목행 반복

A006, A007, G043의 래퍼 범위다. 평면 표의 쪽 나눔 방식과 앞에서부터 연속하는 제목행 수, 제목행 반복 여부를 조회하고 설정한다. 표와 제목행 변경을 한 번의 편집으로 적용하고 주변 본문, 셀 및 리소스의 모델을 비교한다.

Windows 표적 테스트 2건 통과. HWP와 HWPX 재열기에서 none/cell/row 모드, 두 제목행과 반복 플래그, 마지막 셀 원문을 확인했다. 제목행 없이 반복을 요청하면 양형식 바이트가 보존됐다. 본문에 의해 행 단위로 두 쪽에 나뉜 표는 양형식 재열기 뒤에도 앞의 두 제목행을 두 번째 쪽에 반복했다.

```powershell
cargo test --locked --offline --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/table-spans-qa --test table_pagination
```

캐시를 사용한 검사 명령은 `build/rhwp-wrap/table-spans-cached/VerifyPagination.ps1`, 로그는 `build/rhwp-wrap/table-spans-cached/table-pagination.log`에 있다. 분할된 셀 내부의 줄 단위 나눔 화면, 중첩 표, Windows 메뉴 및 한글 앱 비교는 후속 검증 범위다.
