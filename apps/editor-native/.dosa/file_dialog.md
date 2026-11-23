# Windows 문서 경로 선택

이 문서는 [파일 대화상자](../src/file_dialog.rs)의 호출 경계와 결과를 기록한다. 창은 열린 파일을 고르거나 새 HWP/HWPX 파일 이름을 입력받는다. 선택의 효과는 경로 반환이다. 경로 선택 뒤의 읽기·저장·파일 권한 확인은 Jueony 파사드와 저장 어댑터가 맡는다.

## 자기 계약과 사용 계약

- `open_document`는 UI 스레드에서 소유 창을 넘겨 기존 파일 하나를 고른다. `save_new_document`는 같은 방식으로 HWP/HWPX 기본 확장자를 제시하고 아직 존재하지 않는 이름을 고른다. 사용자가 취소하면 `Ok(None)`이고 편집 세션을 바꾸지 않는다.
- Windows Common Item Dialog에서 `SIGDN_FILESYSPATH`로 받은 경로를 사용하고 파일 시스템의 절대 경로와 지원 확장자를 검증한다. 선택한 파일 유형은 확장자 기본값을 정한다. 저장 결과 형식은 확정한 경로의 확장자로 결정한다.
- 새 파일 저장 선택에서 이미 존재하는 파일이나 다른 항목을 거절하며 이름 확인을 위해 파일을 생성하지 않는다. 선택 후 다른 프로세스가 파일을 만들 수 있으므로 실제 저장은 파일을 덮어쓰지 않는 `save_new_file` 경로를 사용한다. 기존 바인딩의 일반 저장은 `save_document` 경로를 사용한다.
- `save_new_pdf`는 `.pdf` 확장자를 하나만 제시하고 새 파일 경로를 반환한다. PDF 저장 어댑터가 확인된 현재 버전의 출력 파일을 쓰고 검증한다. [PDF 저장 계약](adapters/pdf_file.md)
- 폴더 선택기는 STA와 Shell 경로 수명 처리를 공유한다. 폴더용 옵션과 Windows 드라이브 확인은 폴더 선택기가 맡는다. [폴더 선택기](folder_picker.md)

## 로컬 IPR

1. 현재 UI 스레드에서 STA를 획득하고 소유 창을 가진 파일 열기 또는 파일 저장 대화상자를 만든다. 대화상자와 Shell 결과 사용 뒤에 STA를 해제한다.
2. 대화상자 옵션과 파일 유형을 적용한다. 최종 선택을 받은 경우에만 경로를 복사하고 COM 할당을 해제한다. 취소와 Windows 실패를 별도로 반환한다.
3. 지원 경로인지 확인하고 새 파일 선택에서는 기존 항목이 있는지 검사한다. 정상 값은 열린 문서나 파일 내용을 바꾸기 전에 호출자에게 반환한다.

경로 규칙과 파일 이름 충돌 시 원본 보존은 모듈 테스트로 확인한다. 대화상자 표시와 취소, 절대 경로 확인은 `-IncludeIgnored`의 [Windows 실측 테스트](../src/file_dialog/modal_test.rs)를 사용한다. 테스트는 임시 문서와 자신이 소유한 창만 사용하며 같은 테스트 실행 파일을 최대 40초 동안 실행한다. 저장 경합과 실제 파일 생성은 저장 어댑터 검수에서 확인한다. [Microsoft Windows Common Item Dialog](https://learn.microsoft.com/en-us/windows/win32/shell/common-file-dialog) · [IShellItem 경로 메모리 소유권](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-ishellitem-getdisplayname)
