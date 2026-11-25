# NR-12 G125 일반 본문 셀의 글줄 넘침

기준 `b3d56968e5e686992578c0e26a0c2026771c1244`. 기존 배치 감사에서 비병합·비중첩 본문 셀의 글줄을 검사한다. 렌더 쪽, 구역·본문 문단·표 컨트롤, 모델 셀과 행·열, 원문 문단 및 문자 범위가 서로 일치해야 한다. 같은 표의 중복 셀 주소나 쪽 절단 조각, 반복 제목행의 복제 표시, 검사 한도를 넘어 유일성을 확정할 수 없는 경우에는 일반 셀 경고를 내지 않는다. 기존 병합·중첩 조사와 셀 겹침 검사는 유지한다.

양형식에서 공개 문서 명령으로 각 쪽에 한 칸 표를 만들고, 한 쪽만 1,200 HWPUNIT으로 좁힌다. 첫째·둘째 쪽을 번갈아 좁히며 같은 글자와 같은 셀 행·열을 사용하는 반대쪽을 음성 대조로 쓴다. 별도 캡션과 머리말 시료에서 표시된 런의 좌표가 셀 글줄 투영에 섞이지 않는지 비교한다. 합성 모호 주소와 쪽 조각을 거절하는 독립 시험도 실행한다.

실제 Win32 감사 메뉴 1523에서 경고 줄을 선택하고 이동을 요청한다. 정상 경고는 같은 쪽 셀에 캐럿을 표시하고, 창이 열린 뒤 문서를 다시 열면 위치를 확인할 수 없다는 안내를 표시한다. 같은 시료에서 Agent 내부 읽기와 CLI의 `audit` JSON이 동일 소유 경계를 사용한다. 원본 바이트, 개정과 Undo는 감사로 바뀌지 않는다.

## 재현

Windows GNU Rust 1.93.1, 준비 엔진 `2d33cc40da36477e` (256패치)와 폐기용 프로필을 사용한다. [기존 오프라인 빌드 옵션](nr-12-g123-g044-b03e1ca7.md#재현)에서 라이브러리는 `--bin jueony-editor-native` 대신 `--lib`로 빌드한 뒤 `layout_audit::`를 실행한다. GUI와 CLI는 두 바이너리 `--bin jueony-editor-native --bin jueony-doc`를 함께 지정한다. 다음 표적은 각각 `--test-threads=1 --nocapture`로 실행한다.

- GUI `native_g125_audit_menu_follows_only_current_ordinary_cell`, `g125_agent_current_page_lookup_does_not_edit`, `split_table_repeated_headings_are_read_only_on_the_continuation_page` (마지막 표적은 `--ignored` 사용)
- CLI `g125_cli_reports_only_the_verified_ordinary_cell`

정규 설치본, 한글 2024 비교, 실제 모델 호출과 사용자 문서는 범위 밖이다.

## 결과

독립 감사 12건, 실제 Win32 이동 및 오래된 대상 거절, Agent 읽기, CLI JSON, 반복 제목행 회귀가 모두 통과했다. 두 형식에서 첫째 쪽은 구역 0·본문 문단 0·컨트롤 2, 둘째 쪽은 구역 0·본문 문단 2·컨트롤 0이었다. 각 양성 표는 모델 셀 0의 행 `0..1`, 열 `0..1`, 문단 0의 문자 `0..1`만 보고했다. 실제 쪽 절단으로 걸친 일반 셀 자체의 글줄은 새 경고의 대상에서 제외된다.

테스트 바이너리 SHA-256은 GUI `eb4763f47519447acd6aed1a0497cd6b1e42461334b7190afbf695fc29045825`, CLI `c8964c83db7cd481af8a31f0134bc820a524ea8728e6d6e402be38e83df27f3d`이다. 다음 로그는 `build/rhwp-wrap/a031-a032`에 있다.

- `g125-audit-layer-verified.log` SHA-256 `07adb02207dc274a9ed2765c46ce5148cd556fb1a4413e9b8873a04ce272401c`
- `g125-menu-cli-build.log` SHA-256 `49bcf021613511f9cf084580976bec96bd3adfcefd0a178ac126cfc44c3fff41`
- `g125-native_g125_audit_menu_follows_only_current_ordinary_cell.log` SHA-256 `be51c43d1f4fad06567f726b24be2c273d726278f13cfe38eb062bdbb5712a1d`
- `g125-g125_agent_current_page_lookup_does_not_edit.log` SHA-256 `3a8059b3bf1e4469579b8eae56780518a57544ea6a8f368a76d28e33cf38174d`
- `g125-cli-audit.log` SHA-256 `7f89674e35c350a2bba8063b7b00ce6c8b6eeb718557e1aa673a7b0d13f69472`
- `g125-split-heading-verified.log` SHA-256 `22055e410dc7749d8b555053bb6d73141d1435e70d6a04c3808ebccf7e5d9c53`
