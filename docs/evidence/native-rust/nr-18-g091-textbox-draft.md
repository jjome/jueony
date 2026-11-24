# NR-18 G091 미저장 본문 글상자와 초안 선택 복구

기준은 `fc9a53c961cb44a4e708198859fe7202978411d4`다. 기존 P 편집으로 정상 적용한 미저장 텍스트와 적용 시점의 캐럿·선택만 함께 복구한다. 현재 범위는 첫 쪽의 한 개 직속 Rectangle 글상자, 한 문단, 균일한 글자 모양이다. 렌더러의 기존 글상자 구조 판정에 맞는 주소·종류와 재열린 글상자 텍스트 SHA-256 및 UTF-8 범위를 재검증한다. 원래 파일의 P 모달 보기 포트와 별도로 초안에 저장한다. 복구는 새 미저장 문서에서 일어나며, 글상자는 선택된 상태로 열리고 사용자가 P를 누를 때만 모달 범위를 복원한다.

위의 선택이 있는 복구본은 스키마 2다. 기존 고정 헤더, 초안 ID, 문서 바이트, 글상자 선택을 동일한 SHA-256 검증과 원자적 발행에 포함한다. 선택 없는 복구본은 스키마 1을 유지하고 읽을 수 있다. 스키마 1 전용 이전 실행기는 새 선택 포함 초안을 지원하지 않는다. 원래 파일이나 다른 업무·다른 초안으로 선택을 넘기지 않는다. 같은 미저장 리비전에서 텍스트 편집 없이 범위만 변경하는 경우와 첫 쪽 외·복합 글상자는 이번 범위 밖이다.

```powershell
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-r14 --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --lib --bin jueony-editor-native draft_text_box
```

Windows GNU Rust 1.93.1, 기존 준비 엔진과 격리 Windows 데스크톱, 합성 업무 프로필을 사용했다.

최종 `draft_text_box` 3건이 통과했다. 실제 P 모달에서 입력과 선택을 확인하고, Win32 복구 타이머 처리와 백그라운드 발행이 초안에 범위를 쓰는 것을 확인했다. 새 프로세스의 시작 복구 대화상자로 초안을 열었을 때 HWP 역방향 선택과 HWPX 캐럿, 미저장 상태, 정확한 글상자 주소와 포커스 반환을 확인했다. 원본은 바이트가 같았고 같은 주소로 P를 열어도 초안 선택이 적용되지 않았다. 다른 업무에는 원래 초안 ID가 없었으며 별도 초안의 잘못된 주소, 그리고 두 형식의 일반 사각형에 붙인 글상자 범위를 거절했다.

`recovery_store::tests` 6건과 기존 동일 파일 `textbox_view` Win32 2건도 통과했다. 초안 ID 바꿔치기와 선택 바이트 손상은 검증에서 거절했다. 로그는 `build/rhwp-wrap/nr18-g091-both-draft_text_box.log`, `build/rhwp-wrap/nr18-g091-lib-recovery_store--tests.log`, `build/rhwp-wrap/nr18-g091-bin-textbox_view.log`에 있다. 물리 입력과 독립 한글 비교는 미실행이다.
