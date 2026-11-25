# A011 1657 최신 기준 이식 검증

기준 `144a4567923e8f858bf7a38fc9dd6e5e8d600d48`. 내부 승인과 `61fe88a37fb10b790e0b5605ccb4e09ca33f9be4`의 메뉴 연결을 이식했다. 충돌이 난 기존 스타일 생성·머리말/꼬리말 굵게·Rectangle·읽기 제안 분기 및 승인 경로를 유지했다. 메뉴 레지스트리의 변화는 1657의 선언·표시·매핑 시험 세 줄이다.

공식 256패치 `2d33cc40da36477e` 입력이 이전 검증과 같고 동일 엔진 아카이브를 사용한다. 네트워크가 필요 없는 캐시를 읽어 일반 앱 라이브러리와 바이너리 소스를 시험 기능 없이 검사한 뒤, Win32 합성 루프백 하니스를 별도로 링크한다. 두 단계 시작 전에 여유 물리 메모리 2 GiB를 확인한다.

```powershell
& ./build/a011-integrated/check-ordinary.ps1
& ./build/a011-integrated/build-targeted.ps1
& ./build/a011-integrated/harness.exe native_openai_a011_outline_release_menu --include-ignored --nocapture --test-threads=1
```

일반 바이너리 검사는 Cargo 전체 그래프 대신 동일 진입점의 직접 rustc 메타데이터 출력을 사용한다. 합성 HWP·HWPX와 폐기용 TEMP·TMP·APPDATA·LOCALAPPDATA를 사용한다. WinHTTP는 localhost에만 연결한다. 기존 기능은 동일 하니스의 개별 시험 필터로 검증한다.

## 실행 결과

링크 전 여유 물리 메모리 `6700312` 및 `6718936` KiB. 일반 진입점 rustc 메타데이터 검사와 표적 Win32 하니스 링크 성공. 로그는 `build/a011-integrated/ordinary.log`, `build/a011-integrated/build.log`, `build/a011-integrated/memory.log`에 있다.

아래 필터 11개의 최종 실행에서 모두 통과했다. 로그 이름은 필터에 `.log`를 붙인 것이다.

- `native_openai_a011_outline_release_menu` 및 `synthetic_a011_outline_approval`에서 합성 HWP/HWPX 적용·해제, 전송 거절과 편집 거절, 사본 재열기·Undo, 다른 구역 보존, 고정 지시와 슬롯 0을 확인했다.
- `win32_menu_ids_match_only_genuine_menu_commands`에서 혼합 메뉴 ID를 대조했다.
- `native_openai_a024_header_footer_bold_menu`, `n032_regular_menu_reads_and_replans_without_document_edits`, `native_openai_a010_style_create_release_menu`, `native_openai_a005_rectangle_merge`, `native_agent_candidate_menu_winhttp_roundtrip`, `docx_import_shell_selection_approval_and_file_races`에서 기존 1653–1656, 1702, 1801 경로를 확인했다.
- `native_paragraph_numbering_dialog_applies_and_clears_in_both_formats`, `native_openai_a008_next_style_release_menu`에서 일반 문단 번호 및 기존 다음 스타일 승인 경로를 확인했다.

Cargo 일반 `--bin` 링크, 실제 한글, 외부 공급자 요청, 운영 계정 및 키는 이번 실행 범위 밖이다.
