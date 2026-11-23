# Windows 연결 폴더 선택

## 자기 계약과 사용 계약

`pick_folder`는 소유 창이 현재 프로세스의 호출 스레드에 속하는지 확인한 뒤 Windows 폴더 선택 대화상자를 연다. 사용자가 폴더 한 개를 고르면 파일 시스템의 Windows 드라이브 절대 경로를 반환한다. 취소는 `Ok(None)`이고, 창·대화상자·경로 오류는 별도 타입으로 전한다. 폴더 연결과 재분석 지점 검사에는 업무 저장소의 연결 명령을 사용한다. [폴더 선택 코드](../src/folder_picker.rs) · [업무 폴더 연결](workspaces/linked_folders.md)

폴더용 `IFileOpenDialog`에는 폴더 선택, 기존 파일 시스템 항목, 현재 작업 디렉터리 유지 옵션을 적용한다. Windows는 전용 클라이언트 ID로 폴더 선택 상태를 기억한다. COM 수명과 Shell 결과 메모리 해제는 문서 경로 선택기와 같은 함수를 사용한다. 폴더 선택 결과는 호출자에게 경로로 전달한다. [공유 경로 처리](file_dialog.md) · [Windows 폴더 옵션](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/ne-shobjidl_core-_fileopendialogoptions)

## 로컬 IPR

| 의도 | 의사 코드 | 구현 |
| --- | --- | --- |
| 편집기 소유 창에서만 폴더를 선택한다 | 창의 프로세스·스레드를 검사한 뒤 STA를 얻고 Windows 폴더 대화상자를 연다. | `validate_owner`, `pick_folder`, `configured_picker` |
| 취소와 폴더 선택을 구분한다 | Shell의 취소와 실패 값을 전달한다. 성공한 절대 경로가 Windows 드라이브 형식인지 확인한다. | `selected_folder`, `is_drive_path` |
| 임시 폴더에서 실제 선택을 검증한다 | 테스트 자식 프로세스의 창을 소유자로 만든다. 취소와 폴더 확정을 각각 실행하고 원본 바이트를 비교한다. | `native_owned_picker_cancels_and_selects_an_existing_folder` |
