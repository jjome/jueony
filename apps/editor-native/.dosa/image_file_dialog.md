# Windows PNG 그림 선택

## 자기 계약과 사용 계약

`open_png`는 현재 프로세스의 호출 스레드가 소유한 편집기 창에서 기존 PNG 파일 한 개를 고른다. 사용자가 취소하면 `Ok(None)`을 반환한다. 성공하면 Windows가 파일 시스템에서 반환한 로컬 드라이브의 절대 경로를 넘긴다. 경로의 마지막 확장자는 대소문자와 관계없이 `.png`여야 한다. 그림 데이터의 검증과 문서 삽입은 경로를 받은 호출자가 맡는다. [그림 선택 코드](../src/image_file_dialog.rs) · [공유 Shell 경로 처리](file_dialog.md)

Windows 파일 열기 대화상자는 `*.png` 필터 하나를 사용하고 그림 선택 전용 클라이언트 ID로 상태를 기억한다. 현재 작업 디렉터리는 유지된다. 선택기는 경로와 드라이브 종류를 검사한다. [Windows 파일 형식 필터](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-ifiledialog-setfiletypes) · [Windows 드라이브 종류](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-getdrivetypew)

## 로컬 IPR

| 의도 | 의사 코드 | 구현 |
| --- | --- | --- |
| 편집기의 소유 창에서 그림 파일을 고른다 | 프로세스와 스레드를 확인한다. STA에서 Shell 열기 대화상자를 만들고 기존 PNG 한 개를 선택할 수 있게 한다. | `open_png`, `validate_owner`, `configured_picker` |
| 취소 결과와 사용할 경로를 구분한다 | 공용 경로 처리기를 사용한다. 성공한 경로의 확장자와 드라이브 종류를 검증하고 호출자에 반환한다. | `selected_png`, `validate_png_path` |

Windows 검증은 테스트 자식 프로세스에서 실제 소유 창을 연다. PNG 필터 설정, 취소, 한글·이모지와 대문자 확장자가 포함된 임시 파일 경로를 확인한다. 두 임시 원본의 바이트와 작업 디렉터리를 비교한다. [공용 대화상자 테스트 방식](file_dialog.md)

실제 Windows 테스트 5개가 통과했다. 소유 창에서 한글·이모지 파일명의 대문자 PNG를 선택하고 별도 실행에서 취소했다. 원본 바이트와 작업 디렉터리가 유지됐다. `build/rhwp-wrap/test-editor-image-file-dialog.log` SHA-256은 `8244310abf9404b2a57f9bbfd0fc452f2826a07b630ed503ca9bc27623726665`다.
