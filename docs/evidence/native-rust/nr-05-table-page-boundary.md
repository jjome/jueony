# NR-05 자동 쪽 경계에서 표 주소와 셀 편집

기본 용지에 본문 문단 38개와 3행 2열 표를 작성하고 첫 쪽의 표 좌표를 기록한다. 표 앞 본문을 네 문단 늘리면 표 전체가 두 번째 쪽으로 이동한다. 이동 뒤 현재 주소를 조회해 마지막 셀을 편집한다.

HWP와 HWPX로 각각 인코딩하고 독립적으로 다시 열었다. 두 쪽 수, 두 번째 쪽의 여섯 셀과 소유 표 주소, 편집된 글자의 기준선이 대상 셀 안에 있는지, 대상 셀의 원문을 확인했다. 체크포인트 복원 후에는 처음의 한 쪽 배치와 원래 셀 텍스트가 돌아왔다.

Windows GNU Rust 1.93.1에서 준비 캐시를 사용해 래퍼를 다시 컴파일한 뒤 `table_regions.exe --nocapture`를 실행했다. 3건이 통과했다. 로그는 `build/rhwp-wrap/table-spans-cached/page-boundary.log`에 있다. 같은 테스트를 준비된 Cargo 환경에서 실행할 수 있다.

```powershell
cargo test --locked --offline --manifest-path engine/rhwp-wrap/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/table-spans-qa --test table_regions
```

래퍼의 좌표와 문서 모델 검사다. Windows 편집기 배율별 화면, 실제 한글 앱, 여러 쪽으로 쪼개진 표는 별도 검증이 필요하다.
