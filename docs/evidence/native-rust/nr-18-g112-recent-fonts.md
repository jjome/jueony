# NR-18 G112 최근 글꼴

기준은 `b3d0c0a6831125c58af32c43925d8e968d19894b`다. 편집 메뉴의 언어별 본문 글꼴 팝업에서 선택하여 엔진 문서 리비전이 바뀐 경우만 글꼴을 기록한다. 같은 선택의 재적용, 취소, 만료된 선택 및 적용 실패는 기록을 갱신하지 않는다.

최근 목록은 프로필의 보기 설정 디렉터리 아래 `recent-fonts.json` v1에 둔다. 중복을 제외한 최신 5개의 언어 슬롯·이름 조합을 보관하고, 팝업의 최근 글꼴 표시 옵션으로 숨기기나 1~5개를 선택할 수 있다. 문서마다 선언 ID가 다를 수 있으므로 같은 슬롯에서 이름이 정확히 한 선언으로 해석될 때만 해당 문서의 ID를 제시한다. 새 문서 기본값과 기존 문서의 글꼴은 최근 설정에서 읽지 않는다.

형식이 손상되거나 새 버전이면 최근 표시 없이 기존 글꼴 메뉴를 사용할 수 있다. 원래 스냅샷의 바이트는 읽기와 쓰기 시도 후 보존한다. 쓰기는 전용 잠금 및 동일 디렉터리의 동기화된 임시 파일로 교체하고, 실패 시 문서 편집과 프로필 저장 결과를 별도로 알린다.

Windows GNU Rust 1.93.1에서 기존 준비 매니페스트의 패치 253개를 LF 기준 SHA-256으로 대조했다. 이미 적용된 추가 `native-preview-cached-page-tree.patch`는 역적용 검사에 통과했다. 작업 트리의 무시 경로에 테스트 출력과 TEMP를 지정했다.

```powershell
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-r14 --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --lib --bin jueony-editor-native recent_fonts
```

저장소 검사는 1건 통과했다. 최신 5개, 중복 갱신 순서, 언어 슬롯 분리, 다른 프로필, 숨김·표시 개수, Windows 공유 거부로 인한 실제 교체 실패, 손상·미래 스키마의 바이트 보존을 확인했다. Win32 검사는 실제 글꼴 팝업에서 적용·취소·같은 글꼴 재선택과 숨김 및 2개 표시를 확인했다. 부모 테스트가 실행한 별도 Win32 프로세스에서 합성 HWP/HWPX 두 파일을 열고 같은 최근 글꼴·표시 옵션이 복원되며 한글 슬롯과 라틴 슬롯이 분리되는 것을 확인했다. `recent_fonts` 검사에는 저장소 1건과 Win32 2건(재시작 검사 진입점 포함)이 통과했다.

동일 명령의 `--bin jueony-editor-native font_menu` 회귀에서는 한글 슬롯의 유니코드 범위 편집·양형식 저장 및 Win32 최근 글꼴 검사 2건이 통과했다. 원시 로그는 `build/rhwp-wrap/nr18-g112-recent_fonts.log`, `build/rhwp-wrap/nr18-g112-font_menu.log`에 있다.

한글 2024와 화면을 직접 비교하는 검사, 물리 키보드·IME, 개별 시스템 폰트의 래스터 출력 비교는 미실행이다. 합성 파일과 격리 프로필만 사용했다.

`--bin jueony-editor-native new_document_defaults` 회귀 1건도 통과했다. 열린 문서, 미저장 탭 및 복구 탭에 새 문서 기본값을 적용하지 않는 기존 동작을 확인했다. 로그는 `build/rhwp-wrap/nr18-g112-new_document_defaults.log`에 있다.
