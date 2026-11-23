# NR-18 작업 09 · 구형 업무 프로필 가져오기

`WorkspaceStore::preview_legacy_profile(source)`와 `import_previewed_legacy_profile(&mut self, source, sha256)`는 호출자가 지정한 전용 JSON 내보내기 파일을 받는다. 아래 `state`의 업무·채팅 필드는 구형 편집기의 [v1 검증 픽스처](../../../apps/editor/tests/workspace-state.test.ts)에 대응한다. 가져오기 코드에는 WebView나 IndexedDB를 여는 기능이 없다.

## 내보내기 형식

파일은 UTF-8 JSON으로 저장한다. `format`은 고정 문자열, `exportVersion`과 `state.version`은 각각 버전 1이다. 예시는 합성 데이터다.

```json
{
  "format": "jueony-webview-workspace-export",
  "exportVersion": 1,
  "state": {
    "version": 1,
    "activeWorkspaceId": "a",
    "workspaces": [{"id": "a", "name": "예제 업무", "activeChatId": "ca"}],
    "chats": [{
      "id": "ca",
      "workspaceId": "a",
      "title": "예제 채팅",
      "messages": [{"id": "m", "role": "user", "text": "합성 메시지"}]
    }]
  }
}
```

외부 내보내기 도구는 위의 지원 필드만 골라 파일을 만들어야 한다. 래퍼 없는 저장 레코드, 다른 형식, 알 수 없는 필드, 중복 필드는 거절한다. 두 가지 버전은 각각 `UnsupportedLegacyExportVersion(u32)`와 `UnsupportedLegacyVersion(u32)`로 구분한다. 메시지 역할은 `user`와 `assistant`다. SHA-256은 파일 전체 바이트에 대한 미리 보기 확인값이다.

## 공개 Windows CLI

Windows에서 `cargo build --bin jueony-workspace --manifest-path apps/editor-native/Cargo.toml`로 실행 파일을 빌드한다. 절대 경로를 지정한다.

```powershell
jueony-workspace preview <export.json>
jueony-workspace import <export.json> <existing-empty-profile-directory> <preview-sha256>
jueony-workspace inspect <existing-profile-directory>
```

`preview`는 대상 프로필을 받지 않으며 원본만 읽는다. 변환될 업무 순서, 활성 업무와 채팅 제목, 채팅·메시지 수, 원본 SHA-256을 JSON으로 출력한다. 메시지 본문은 출력하지 않는다. `import`는 사용자가 선택한 기존 디렉터리를 사용하고, 미리 보기에서 받은 소문자 SHA-256과 현재 원본 바이트가 같을 때만 게시한다. 내용이 같더라도 원본 바이트가 달라지면 `LegacySourceChanged`를 반환한다. `inspect`는 저장된 프로필의 동일한 업무 요약을 JSON으로 읽으며 파일을 생성하지 않는다. 실패 시 오류는 표준 오류로 전달되고 종료 코드는 0이 아니다.

## 변환 범위

- 업무 이름과 순서, 활성 업무, 각 업무의 채팅 제목과 순서 및 활성 채팅을 가져온다. 메시지의 역할과 본문은 순서대로 복원한다. 구형 문자열 ID는 업무·채팅 관계를 확인하는 데 쓰며 네이티브 ID는 새로 할당한다. 업무 이름과 채팅 제목에는 네이티브의 양끝 공백 정리 규칙이 적용된다.
- 활성 채팅은 반드시 해당 업무에 속해야 한다. 소유 업무가 없는 채팅, 중복 업무·채팅 ID, 한 채팅 내 중복 메시지 ID, 없는 활성 업무나 채팅, 잘못된 메시지 역할은 가져오기 전체를 거절한다. 업무가 비어 있으면 활성 업무가 비어 있어야 한다.
- 폴더 핸들, 모델 및 인증 정보, 실행 이력·출처, 문서·복구 기록, 환경과 창 배치는 변환 범위 밖이다. 원본 저장 레코드에서 지원 필드를 내보낼 때 해당 필드를 제외한다. 업무별 폴더는 네이티브에서 다시 연결해야 한다.

## 읽기와 쓰기 제한

- 원본은 호출자가 지정한 절대 경로의 `.json` 파일 하나다. Windows 읽기 전용 핸들로 열고, 직접 지정한 재분석 지점과 대체 데이터 스트림 이름은 거절한다. 가져오기가 끝날 때까지 다른 쓰기·삭제 핸들과 공유하지 않는다. 원본을 수정하거나 옮기지 않는다.
- 원본 JSON과 네이티브 스냅샷에는 각각 4 MiB 제한이 적용된다. 네이티브 저장 한도는 업무 128개, 업무별 채팅 128개, 채팅별 메시지 1,024개, 이름·제목 512 UTF-8 바이트, 메시지 64 KiB다.
- 가져오기 대상은 기존 업무 스냅샷이 없는 네이티브 프로필이다. 전환이 모두 끝난 뒤 쓰기 잠금을 잡고 저장 대상을 다시 확인한다. 임시 파일에 저장·재검증하고 기존 파일 덮어쓰기 없이 한 번에 게시한다. 성공 시 첫 네이티브 리비전은 1이다. 기존 파일, 손상된 파일, 동시 저장이 확인되면 원래 바이트를 보존한다.
- `InvalidLegacyProfile`은 구형 JSON 구조 또는 소유 관계 오류, `UnsupportedLegacyVersion(u32)`은 알 수 없는 버전, `ImportDestinationExists`는 이미 열린 네이티브 프로필에 스냅샷이 있는 경우다. 네이티브 데이터의 손상·변경에는 기존 `CorruptSnapshot`·`StaleState`를 사용한다. 원본을 다른 앱이 쓰는 중이면 Windows 공유 오류를 `Io`로 반환한다.

## 검증

표적 테스트는 임시 파일의 구형 v1 데이터를 가져온 뒤 새 테스트 프로세스에서 두 업무의 활성 채팅과 메시지, 교차 업무 조회 거절을 검증한다. 손상된 JSON과 대상, 미래 버전, 잘못된 채팅 소유 관계, 원본 잠금, 크기 초과, 동시 저장을 거절하고 원본·대상 바이트 및 별도 프로필의 격리를 확인한다.

`cargo test --offline --locked --jobs 2 --lib --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-nr18 --target x86_64-pc-windows-gnu workspaces::`에서 18건이 통과했고 실패는 없었다. 로그는 `build/rhwp-wrap/nr18-legacy-import.log`에 있다.

공개 CLI 연결 뒤에는 `cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-nr18 --target x86_64-pc-windows-gnu --test native_workspace_import`에서 2건이 통과했고 실패는 없었다. 독립 프로세스로 미리 보기, 가져오기, 재실행 후 조회를 실행했다. 임시 원본과 별도 임시 프로필에서 읽기 전용 명령의 파일 미생성, 원본 해시 불일치, 손상·기존 대상의 바이트 보존을 확인했다. 로그는 `build/rhwp-wrap/nr18-legacy-cli.log`에 있다.

같은 변경에서 업무 저장 라이브러리 검사 18건을 다시 실행했으며 모두 통과했다. 로그는 `build/rhwp-wrap/nr18-legacy-cli-store.log`에 있다.

전용 WebView 내보내기 계약 적용 후 같은 CLI 검사에서 3건이 통과했다. 래퍼 없는 JSON, 다른 형식, 미지원 버전, 중복 키, 지원하지 않는 필드, 객체 대신 위치 배열을 넣은 입력, `.json` 외의 원본을 거절했다. 잘못된 JSON의 SHA-256을 정확히 제공해도 대상에 파일을 만들지 않았고 원본을 보존했다. CLI 로그는 `build/rhwp-wrap/nr18-webview-export-cli.log`, 저장 계층 로그는 `build/rhwp-wrap/nr18-webview-export-store.log`에 있다. 검사에는 합성 내보내기와 임시 프로필만 사용했다.

### 합성 내보내기 왕복 검사

```powershell
pwsh -NoProfile -File scripts/Test-NativeWorkspaceExport.ps1 -Executable <jueony-workspace.exe>
```

독립 PowerShell 검사기는 메모리에서 구형 레코드를 만들고, 공개 형식의 지원 필드만 골라 UTF-8 JSON으로 쓴다. 같은 실행기로 `preview`, `import`, 새 프로세스의 `inspect`를 호출한다. PowerShell에서 계산한 원본 SHA-256과 미리 보기의 값, 새 프로세스의 업무 요약, 메시지 소유 관계, 별도 프로필 격리와 원본 보존을 검사한다. 실제 테스트는 통과했다. 로그는 `build/rhwp-wrap/nr18-synthetic-export.log`이며 생성된 합성 파일은 로그의 `evidenceDirectory`에 남는다.

이 검사기는 합성 파일만 만든다. 기존 WebView 설치에서 실제 사용자 레코드를 추출하는 내보내기 기능은 지원되지 않는다.

### Windows 편집기에서 가져오기

업무 및 채팅 창의 **이전 업무 가져오기**에서 v1 JSON 파일을 선택한다. 미리 보기 대화상자는 업무·채팅·메시지 수와 최대 6개 업무의 이름을 보여 준다. 기본 버튼은 취소다. 확인하면 미리 보기에서 계산한 해시로 같은 파일을 검증한 뒤 현재 네이티브 프로필에 게시한다. 저장 파일이 이미 있거나 승인 전에 원본이 달라졌으면 업무 창에 오류가 표시된다.

Win32 회귀 검사 `legacy_import_native_preview_cancel_approve_and_conflict`는 임시 JSON 경로로 실제 미리 보기 대화상자를 열어 취소·확인·기존 저장 파일 거절을 시험한다. 원본과 기존 스냅샷 바이트를 비교하고 다시 연 업무의 채팅 격리를 확인한다. 파일 선택기 조작은 이 테스트에서 생략하고 합성 경로를 직접 전달한다.

별도 Win32 검사 `windows_dialog_cancel_and_absolute_paths`는 실제 JSON 파일 선택기에 임시 폴더와 파일명을 자동 입력한다. 취소 시 경로가 없고, 확인 시 선택한 절대 경로가 읽기 전용 미리 보기까지 전달되며 원본 바이트가 같은 것을 확인했다. 로그는 `build/rhwp-wrap/nr18-4a65-picker.log`에 있다.

오프라인으로 빌드한 `jueony-workspace --help`의 형식·버전·해시 인수를 합성 내보내기와 대조하고 왕복 검사를 통과했다. 로그는 `build/rhwp-wrap/nr18-4a65-contract.log`에 있다.
