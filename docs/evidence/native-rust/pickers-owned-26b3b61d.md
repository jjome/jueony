# 26b3b61d Windows 파일·폴더·PNG 선택기

근거 기준 `42f5365c7cbb4d15c035a3ffe1e329ac82064b6a`, 검증 제품 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`. `validation-26b3b61d/test.log` 980행의 `jueony_editor_native-a818401e3ff8384b.exe`를 재사용했다. 바이너리 SHA-256은 `d240dbbb35abe4c02032686d3b26ad66962c273070f7e00b13eb149a87d0b76c`이다.

각 테스트는 `<바이너리> --exact <전체 테스트 이름> --ignored --nocapture`로 별도 실행했다. `build/pickers-owned-26b3b61d` 아래의 사례별 폐기 디렉터리를 작업 디렉터리 및 `APPDATA`, `LOCALAPPDATA`, `USERPROFILE`, `TEMP`, `TMP`에 절대 경로로 지정했다. 선택기 입력은 자체 하니스 창과 해당 디렉터리의 합성 자료로 제한했다.

| 테스트 | 결과 |
| --- | --- |
| `file_dialog::modal_test::windows_dialog_cancel_and_absolute_paths` | 종료 0, 1.61초. 파일 선택 취소와 합성 파일의 절대 경로 계약을 검증했다. |
| `folder_picker::tests::native_owned_picker_cancels_and_selects_an_existing_folder` | 종료 0, 0.71초. 취소, 기존 합성 폴더 선택 및 폴더 안 원본 마커 보존을 확인했다. |
| `image_file_dialog::tests::native_picker_filters_png_cancels_and_returns_an_existing_local_file` | 종료 0, 0.68초. PNG 필터, 취소 및 기존 로컬 PNG 반환을 확인했다. |

세 하니스의 자식 실행도 각각 통과했다. 접근 거부, 시간 초과 및 외부 강제 정리는 없었다. 전역 입력, 사용자 파일 접근, 정책 변경 또는 새 빌드 없이 검증했다. 원시 로그는 위 출력 디렉터리의 `result.json`과 `{file,folder,png}.{stdout,stderr}.log`에 있다.
