# NR-17 N043 Win32 저장 선택 직후 같은 이름 교체

기준은 `9ca6fbeddf83e2c3482edf6821997574a023d311`이다. 기존 Windows GNU 오프라인 대상과 준비 엔진 `14adbbf83c779371`의 캐시를 재사용했다. 격리 Win32 데스크톱에서 HWP·HWPX 합성 문서 및 임시 프로필로 실행한다.

실제 `IFileSaveDialog`가 비어 있는 선택 경로를 반환한 직후, 테스트가 준비한 합성 문서를 그 이름으로 이동한다. 정상 응용 프로그램과 같은 파일 세션에 경로를 전달해 `TargetExists`를 확인한다. 실패 시 편집 문서의 dirty 개정과 연결 위치, 원본 및 외부 문서의 파일 ID와 SHA-256을 확인한다. 두 파일을 재열어 내용도 비교하고 별도 기존 대상의 바이트를 확인한다. 이후 기존 테스트의 메뉴 취소와 정상 저장 재시도 및 재열기로 이어진다.

```powershell
$env:CARGO_PROFILE_TEST_DEBUG = '0'
$env:TEMP = (Resolve-Path build/n001/n043-profiles).Path
$env:TMP = $env:TEMP
cargo test --offline --locked --jobs 1 --target x86_64-pc-windows-gnu --target-dir build/n001/target --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests --bin jueony-editor-native native_current_file_session_preserves_failed_saves_and_rebinds_both_formats -- --nocapture
```

첫 실행은 메뉴의 별도 파일 오류 확인을 닫는 절차가 없어 중단했다. 기존 파일을 직접 선택한 두 번째 실행에서는 저장 경로 검증이 `AlreadyExists`를 반환했다. 처음에는 선택 결과의 경로 검증 전에 파일을 이동해 `AlreadyExists`를 받았다. 최종 검사는 Shell과 경로 검증이 반환된 직후 파일을 이동하고 저장 세션을 호출한다. 오류 확인 창의 표시 자체와 별도 공유 잠금은 이번 검증 범위 밖이다. 제품 로직, 복구 writer와 메뉴 등록은 수정하지 않았다.

최종 Windows GNU 표적 1건이 통과했다. HWP와 HWPX 모두 경합 실패, 파일 보존, 정상 재시도 및 재열기를 확인했다. 로그는 build/n001/n043-picker-verified.log에 있다.

## 163차 실제 열기 선택과 저장 확인 대상

일반 파일 열기에서 저장 여부를 묻는 동안 편집 리비전이나 탭이 바뀌면 그 응답으로 새 문서를 저장하거나 이전 선택 파일을 붙이지 않는다. 현재 대상이 같고 ‘예’를 선택하면 기존 문서를 저장한 뒤 선택한 파일을 같은 탭에 연다. ‘아니요’는 원본을 그대로 두고 선택한 파일을 연다. HWP·HWPX의 실제 `IFileOpenDialog`와 소유 확인창에서 네 조건을 시험했다. 선택한 파일을 같은 바이트로 교체하는 경우와 기존 탭 닫기의 문서·리비전 변경 거절도 대조했다.

정규 264의 세 표적이 각각 실제 1건, 종료 0이었다. 통합 네 파일의 변경을 실행 소스와 대조했으며 공통 창 세 파일에는 먼저 검증한 네이티브 복구 설정과 격리 데스크톱 회귀도 들어 있다. 저장 게시 직전의 마지막 파일 확인과 교체 사이 경합은 별도 검증 항목이다.

봉인 EXE SHA-256 `0e13a63acb8e4d289e3bc0ffe7f508bb0916c366c15fddc6a7de15064acb4ad2`, 결과 SHA-256 `1bfc2f9b0fd2b62c4c377242ded9b64f57a3029e70b0bf0e3a8535c0a09629ff`. 원시 `build/nr26/preserved-batch163-r10-n043`.

## 165차 원본 최종 확인 뒤의 저장 경합

합성 HWP·HWPX에서 마지막 원본 지문 검사 뒤 같은 바이트의 다른 Windows 파일 ID를 같은 경로에 넣었다. 앱은 양형식 모두 저장 성공을 반환했다. 독립 표적 한 건의 종료 0은 이 결함을 재현했다는 뜻이다. 해당 저장 경합은 수정이 남아 있다.

원시 `build/nr26/preserved-batch165`, 합본 영수증 SHA-256 `3ff80f7d0e40846629e33d2bf0629060251f83f9fc81b71f27822e030380e537`.

## 174차 마지막 원본 확인 뒤 외부 파일 보존

기존 파일에 저장할 때 쓰기·삭제 공유를 차단한 핸들에서 파일 ID와 SHA-256을 확인한다. 같은 핸들로 이전 파일을 문서 폴더의 `.jueony-save-…` 폴더에 옮기고, 스테이징한 편집본은 원래 이름이 비어 있을 때만 게시한다. 게시가 실패하고 원래 이름이 비어 있으면 같은 핸들로 복원한다. 그 이름을 다른 파일이 차지했으면 이전 파일을 보관하고 저장 충돌을 알린다. 게시 후 ID·바이트 확인에 성공하면 보관 파일을 정리한다. 읽기 확인이 막히면 이전 파일과 편집 상태를 유지한다. [Windows 핸들 이름 변경 계약](https://learn.microsoft.com/en-us/windows/win32/api/winbase/ns-winbase-file_rename_info)

HWP·HWPX의 실제 창에서 마지막 검사 전에 교체한 파일과 이전 파일을 옮긴 뒤 원래 이름으로 들어온 파일을 각각 보호했다. 파일 ID·바이트, 탭·리비전·선택 방향·복구 초안을 보존했고 다른 이름으로 저장해 편집본을 재열었다. 실제 파일 선택기, 별도 프로세스의 공유 잠금·해제 후 재시도, 새 이름 게시 뒤 교체도 포함해 창 표적 5건이 통과했다. 저장·백업 복원·암호 문서·작업 폴더 이동·이력 라이브러리 표적 26건이 통과했다. 첫 실행에서 임시 하드링크·정션 생성이 제한된 2건은 같은 실행 파일로 해당 표적만 다시 확인했다.

이전 파일을 옮기는 시점과 편집본을 게시하는 시점 사이에 원래 이름이 잠시 비어 있을 수 있다. 중단 시 이전 파일은 보관 폴더에 남는다. 단일 원자 교체 및 강제 종료 뒤 자동 복원은 검증 범위에 포함하지 않았다. `build/nr26/native-integration/b174`의 창 결과 SHA-256은 `41f38b707e6c381138384cf55324bb5f935ade81076ed92e7f1c95e7a2ea0cf1`, 라이브러리 재검증 로그 SHA-256은 `bea6826bf1883ea4aa18138d66ad0ce25edaeaa0c20a0ed60cb5ae8e1f5b0662`이다.

## 176차 원래 이름을 유지하는 원자 저장과 강제 종료 복구

로컬 NTFS에서 임시 파일 쓰기·동기화와 원본·편집본의 이름 변경을 Windows 파일 트랜잭션으로 묶었다. 먼저 이동한 항목의 파일 ID와 SHA-256을 확인하고, 검증된 편집본을 같은 이름에 등록한 뒤 커밋한다. 외부에서는 커밋 전까지 기존 파일을 읽을 수 있다. 먼저 들어온 다른 ID가 확인되면 트랜잭션을 롤백하고, 예약을 마친 뒤 들어온 외부 교체 요청은 Windows가 거절한다. [트랜잭션 격리와 잠금](https://learn.microsoft.com/en-us/windows/win32/fileio/txf-basic-concepts)

HWP·HWPX에서 커밋 직전과 직후에 저장 프로세스를 각각 강제 종료했다. 직전 종료는 기존 ID와 바이트를 유지하고 임시 파일을 롤백했다. 직후 종료는 같은 이름에서 새 저장본을 열고 읽기 확인을 기다리던 이전 원본을 보관했다. 기존 하드링크는 원본 바이트를 유지했다. 실제 창에서도 커밋 전 원래 이름 읽기, 같은 바이트의 외부 ID 보호, 복구 초안, 새 이름 저장과 실제 선택기·공유 잠금 회귀를 확인했다. 한 번의 Cargo 빌드에서 라이브러리 26건과 창 5건이 통과했다.

TxF는 실행 시 확인한다. 지원하지 않는 저장 위치에는 같은 이름 저장 오류와 새 이름 저장 안내를 표시한다. 검증 환경은 로컬 NTFS다. 새 저장 흐름에서 강제 종료 후 문서 파일은 마지막 커밋 상태로 자동 확정된다. 커밋 직후 종료해 읽기 확인을 마치지 못한 경우 이전 원본을 `.jueony-save-…`에 보관한다. [Microsoft의 TxF 지원 범위와 대안](https://learn.microsoft.com/en-us/windows/win32/fileio/deprecation-of-txf)

`build/nr26/native-integration/b176` 창 결과 SHA-256 `72e426667d35c0e3ec768d21b62ef1605f565b74a0d9d5023463e640387ed4c5`, 라이브러리 결과 SHA-256 `e15c7d6e4ba2f2cc9a439663382bbacca878865258126f6670b47c6e36ed17b9`.
