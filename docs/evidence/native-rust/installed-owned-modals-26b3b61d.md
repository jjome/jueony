# 26b3b61d Windows 소유 모달 세 건

근거 브랜치 기준은 `539f11baa44acf2afb67e94a6b538de206ab0c12`이다. `validation-26b3b61d/source.log`의 소스 SHA는 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`이다. 같은 디렉터리의 `test.log` 980행이 가리키는 기존 `package-27e4b1bc/target/x86_64-pc-windows-gnu/release/deps/jueony_editor_native-a818401e3ff8384b.exe`를 사용했다. 바이너리 SHA-256은 `d240dbbb35abe4c02032686d3b26ad66962c273070f7e00b13eb149a87d0b76c`이다.

전용 작업트리의 `build/n016-owned-modal-26b3b61d-304c2f7e` 아래에서 테스트마다 다른 폐기 디렉터리를 작업 디렉터리와 해당 실행의 `APPDATA`, `LOCALAPPDATA`, `USERPROFILE`, `TEMP`, `TMP`로 지정했다. 각 테스트는 자체 Win32 소유 창을 생성한다. OS 전역 입력과 사용자 설정을 바꾸거나 제품을 다시 빌드하지 않았다.

각 행의 전체 테스트 이름을 기존 바이너리에 `--exact <이름> --ignored --nocapture`로 전달했다. 각 실행의 제한은 40초였으며 시간 초과나 강제 정리는 없었다.

| 테스트 | 관찰 | 종료 코드 | 경과 |
| --- | --- | --- | --- |
| `page_setup_dialog::tests::native_setup_validates_then_applies_or_cancels_without_mutating_the_input` | 초기값 적용, 무효 입력 취소, 방향·용지·여백 변경값 검증 | 0 | 0.24초 |
| `symbol_dialog::tests::owned_symbol_dialog_keeps_default_cancel_and_exact_unicode_selection` | 기본 취소와 한글·보충 평면 유니코드 선택 검증. 하니스의 자체 격리 자식도 통과 | 0 | 1.48초 |
| `recovery_manager::tests::native_discard_confirmation_defaults_to_no` | 실제 확인 모달의 기본 버튼이 아니요이며 폐기 동의가 반환되지 않음 | 0 | 0.15초 |

위 출력 디렉터리의 `result.json`과 `{page_setup,symbol,discard}.{stdout,stderr}.log`에 원시 결과가 있다. 이 검사는 기존 테스트 바이너리의 지정된 세 모달을 확인했다.
