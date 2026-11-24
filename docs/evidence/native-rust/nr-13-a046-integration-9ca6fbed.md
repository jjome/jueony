# A046 통합 후보 검수

기준 `9ca6fbeddf83e2c3482edf6821997574a023d311`, 이식 원본 `0908000b6be85c2ea63b2cbaf739d323f2d28f8d`, 검증 대상 소스 `5175a569fdf3c41601962e4130fee030eb1b5a80`. 준비 엔진 `14adbbf83c779371`의 255패치 캐시를 재사용했다. 링크 시작 전 C: 가용 공간은 100,353,863,680바이트 이상이었다.

`window.rs`의 충돌 두 곳은 모델 명령 분류에서 발생했다. A033 `CellWidth` 분기를 보존하고 A046이 공유하는 `MasterLine` 패턴만 갱신했다. G086의 시작, 동의, 후속 요청, 취소 및 대상 재검사 코드는 기준과 같다. enum ID 122개가 고유하고 기준의 명령 번호를 모두 유지한다. A044 `1640`, A033 `1642`, A045 `1643`, A046 `1644`, G086 `1702`를 대조했으며 A009 예약 `1641`은 비어 있다.

## 재현

Windows GNU Rust 1.93.1, 준비 엔진과 오프라인 캐시를 사용한다. Win32 시험은 합성 파일과 합성 키, 폐기용 `USERPROFILE`, `LOCALAPPDATA`, `APPDATA`, `TEMP`, `TMP` 및 비활성 데스크톱을 사용한다.

```powershell
cargo test --no-run --locked --offline -j 3 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/g124/target --bin jueony-editor-native --features native-isolated-desktop-tests,model-loopback-tests
cargo check --locked --offline -j 3 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/g124/target --bin jueony-editor-native
```

Cargo가 보고한 시험 실행 파일에서 아래 필터를 각각 `--test-threads=1 --nocapture`로 실행한다. Win32·WinHTTP 표적은 `--ignored`를 추가한다.

- `native_openai_a046_delete_master_line_menu`
- `native_openai_a045_master_line_menu`
- `native_agent_candidate_menu_winhttp_roundtrip`
- `native_agent_candidate_menu_delayed_document_identity`
- `native_agent_candidate_menu_bounded_calls`
- `a033_win32_cell_width_approval`
- `win32_menu_ids_match_only_genuine_menu_commands`

## 결과

일반 오프라인 `--bin check`, 시험 바이너리 링크, A046·A045 양형식 WinHTTP, A033 Win32 셀 너비 승인, 전체 Win32 메뉴 매핑이 통과했다. 아래 경로는 작업트리의 `build/g124` 기준이며 값은 SHA-256이다.

- `a046-integration-bin-check.log` `98bf35829d068920f646d0d109e6c289fa09851cf9296600288b620dddd29f0e`
- `a046-integration-a046.log` `313c8c92f8d55118495965ad9a85fe5b3c987f120029d949ad96ff2dc6b75d69`
- `a046-integration-a045.log` `fbdff7e4efbe5a433ef899f60aba9da77fd61be6200cb76070fa335bae7e2843`
- `a046-integration-a033.log` `cf9b79ee01b51ff66559b5f3c4145c62aa332011c3709d328087d7dbabb9dd22`
- `a046-integration-menu.log` `684107ad681ad243525131f9f52defaddae56556cdf19a3c4c85dbc0d6423f1f`

G086 모의 WinHTTP 세 표적은 통합 후보와 이식 전 기준을 각각 오프라인으로 링크해 같은 Windows 환경에서 비교했다. 두 빌드 모두 `chat_model_win32_test.rs:130`에서 모델 선택 관찰값 `None`과 기대값 `Some("gpt-4.1-mini")`가 달라 종료 코드 101을 반환했다. 따라서 이 환경에서는 G086 후속 요청·취소·재검사의 동작을 실행으로 확인하지 못했다. 기준과 후보의 해당 분기는 소스에서 동일하다. 두 빌드의 `a046-{integration,baseline}-g086-{roundtrip,identity,bounded}.log`와 각 `.stderr.log`에 결과가 있다.
