# NR-12 A007 표 쪽 나눔 내부 승인

기준 `96cb599b6c24a968ffdcd44dffefb4298a43455f`, 로컬 ref `codex/a007-table-break-96cb599b`. 공식 준비 엔진 `2d33cc40da36477e`의 패치 256개와 SHA-256 매니페스트를 대조했다.

현재 표시 쪽의 본문 최상위 일반 표 한 개에서 셀 캐럿을 잡고 사용자가 지정한 나눔 모드만 제안한다. 탭, 문서 리비전, 물리 쪽, 셀 소유 주소와 정확한 캐럿 바이트를 묶고 A006의 문서 내용 및 파일 지문 검사를 재사용한다. 수동 쪽 나눔 포트가 원래 셀 내용, 제목행 수, 반복 플래그, 다른 구조의 보존을 검사한다. 같은 형식 준비 사본에서 편집 전후 각각의 재열기 투영과 셀 캐럿 쪽을 비교하고 명시 승인 후 한 번의 편집을 적용한다.

취소는 승인 토큰을 만들지 않는다. 병합·중첩 표, 범위 선택, 같은 모드, 바뀐 대상과 리비전, 선택 셀이 다른 물리 쪽으로 이동하는 변경은 이 범위에서 거절한다. A006 1661, G125 1660과 공용 메뉴의 연결은 그대로 유지한다.

```powershell
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/g100/target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests preview::table_pagination::tests -- --nocapture --test-threads=1
```

표적 2건이 통과했다. HWP/HWPX 각각에서 행 → 나누지 않음, 나누지 않음 → 셀, 셀 → 행을 저장하고 재열었다. 셀 내용, 제목행 수와 반복 플래그, 동일 쪽·셀·캐럿, 원본 파일, 단일 Undo를 확인했다. 취소, 잘못된 탭·쪽·캐럿, 오래된 리비전, 병합 및 중첩 선택도 검사했다. 병합·중첩 거절은 합성 HWPX 자료로 확인했다.

시험 프로필과 `a007.log`는 작업트리의 `build/rhwp-wrap/a007-96cb599b` 아래에 있다. 신규 링크 전 가용 메모리 2GiB 조건을 확인했다. 실제 외부 공급자, 독립 한글 앱, 일반 메뉴 시험은 이 표적에 포함하지 않았다.
