# Windows 자동 복구 안내

이 문서는 [자동 복구 안내 코드](../src/recovery_prompt.rs)에 대응한다. Windows 시작 단계에서 자동 복구 초안의 보관 위치를 찾고, 검증한 초안을 열 것인지 편집기 창에서 확인한다. [스냅샷 저장소](adapters/recovery_store.md)

## 자기 계약과 사용 계약

- 현재 프로필의 Windows LocalAppData 아래 `Jueony\NativeRecovery`를 사용한다. `existing`은 시작 시 폴더를 확인하며, `ensure`는 첫 저장 시 전용 하위 폴더를 만든다. 기존 항목이 파일이거나 다른 위치를 가리키는 재분석 지점이면 경로를 거부한다. [프로필 폴더 구현](profile_directory.md) · [Windows 알려진 폴더](https://learn.microsoft.com/en-us/windows/win32/api/shlobj_core/nf-shlobj_core-shgetknownfolderpath)
- 복구 선택은 편집기의 UI 스레드와 해당 프로세스의 소유 창에서 실행한다. 예는 제목 없는 초안 열기, 아니요는 해당 항목 건너뛰기, 취소는 이번 시작의 복구 확인 종료다. 기본 선택은 취소다. 폐기는 별도 관리 작업에서 기본값이 아니요인 확인 대화상자를 사용한다. [Windows 메시지 대화상자](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-messageboxw)
- 호출자는 SHA-256을 확인한 복구 데이터를 `Jueony::open_document`에 넘긴다. 열린 초안에 새 문서 ID를 부여하고, 저장 시 새 경로 선택을 요청하며, 기존 복구본은 명시적 폐기 요청까지 보관한다.

## 로컬 IPR

1. 창을 띄운 뒤 사용자가 편집하기 전에 저장 폴더를 조회한다. 확인 가능한 항목을 읽고, 손상된 항목의 복구 실패 상태를 표시한다.
2. 하나의 복구본을 선택하면 엔진에서 데이터를 열어 새 초안으로 표시한다. HWP 또는 HWPX 형식을 다음 저장의 기본 선택으로 사용한다.
3. 복구 오류는 일반 편집 시작을 허용하는 상태로 처리한다. 폐기 요청은 사용자가 선택한 한 항목에만 적용한다.

테스트는 전용 임시 폴더에서 디렉터리 확인과 생성, 기존 파일 보호 및 각 버튼 결과를 검증한다. 손상된 복구본은 안내 대상에서 제외하고 저장 위치에 남긴다. 별도 Windows 검증 프로세스에서 실제 대화상자의 기본 취소와 기본 아니요도 확인했다.
