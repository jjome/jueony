# NR-13 · A027 현재 빈 중간 구역 삭제

기준 `e49c0afd`. 편집 메뉴 **현재 빈 구역 삭제…**(통합 ID 1593)는 텍스트 선택이 없는 본문 캐럿의 구역만 대상으로 삼는다. 확인창에는 1부터 센 구역 번호가 표시되고 기본 버튼은 아니요다. 승인 후 문서 리비전과 선택 없는 본문 캐럿을 다시 맞춘다. 대상 구역의 0번 문단·0번 바이트만 허용한다. 적용 후에는 뒤 구역의 첫 문단으로 캐럿이 이동한다.

공개 포트 `can_remove_empty_section` / `remove_empty_section`은 고정 엔진의 삭제 계획과 토큰을 사용한다. 문서의 첫·마지막 구역은 보호한다. 대상에는 기본 글자·문단 서식의 완전히 빈 문단 하나만 있어야 하고 엔진이 소유한 한 쪽이 확인되어야 한다. 양쪽 구역 정의가 호환되어야 한다. 배경·테두리·특수 표시·다른 용지 설정·숨김과 원본 제어 데이터를 보호한다. 기존 엔진 계획에서 머리말·꼬리말·책갈피 앵커·표·개체·다단 등 복합 문서를 거절한다. HWP의 비어 있는 제어 데이터 슬롯은 실제 제어 데이터와 구분한다.

성공 결과의 구역 ID, 다음 캐럿, 한 쪽 감소, 남은 구역 원본·모델, 공유 자원을 확인한다. 삭제는 이력 한 건이다. 기존 구역 합치기 동작과 별도의 명령이며 native Agent에는 연결하지 않았다.

고정 엔진 준비 ID `51a97fdb577378f1`의 패치 254개 이름과 SHA-256을 대조했다. Rust 1.93.1 Windows GNU에서 준비 의존성을 읽기 전용으로 재사용해 대상 코드와 테스트를 직접 `rustc` 빌드했다.

```powershell
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --test native_remove_empty_section
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests native_empty_section_menu -- --test-threads=1
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests win32_menu_ids_match -- --test-threads=1
cargo test --offline -j 2 --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests hidden_win32_section_merge -- --test-threads=1
```

전체 Cargo 회귀와 독립 한글, 실제 사용자 데스크톱과 인쇄 장치는 미실행이다. Win32 검사는 생성 권한이 있는 격리 데스크톱에서 실행한다. 로그는 worktree의 `build/rhwp-wrap/a027/`에 있다.

## Windows 실측

- `domain-tests.exe` 1건 통과. HWP/HWPX 빈 쪽의 캐럿·클릭 소유, 정확한 구역 번호와 구버전 거절, 양옆 조판·Undo, 용지 차이·단색·머리말·책갈피 앵커 거절과 원본 바이트.
- `window-tests.exe native_empty_section_menu --test-threads=1` 1건 통과. 격리 실제 Win32 편집 메뉴, 원래 본문 선택 보호, 빈 중간 쪽 클릭, 확인창 아니요·예, 다음 구역 캐럿, 재열기·이웃·Undo·원본 파일.
- `window-tests.exe win32_menu_ids_match --test-threads=1` 및 `window-tests.exe hidden_win32_section_merge --test-threads=1` 각 1건 통과.
- `range-tests.exe` 2건 통과. 기존 전체 및 선택 범위 용지 설정의 양형식 재열기와 원자 적용.
