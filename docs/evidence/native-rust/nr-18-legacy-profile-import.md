# NR-18 작업 09 · 구형 업무 프로필 가져오기

`WorkspaceStore::import_legacy_profile(&mut self, source: &Path) -> Result<(), WorkspaceStoreError>`는 구형 편집기의 IndexedDB `jueony-workspaces` 데이터베이스에서 `state` 저장소의 `current` 레코드를 JSON으로 내보낸 파일을 받는다. 형식은 구형 편집기의 [v1 검증 픽스처](../../../apps/editor/tests/workspace-state.test.ts)를 따른다. 원본 프로필에서 JSON을 추출하는 단계와 Windows 창의 파일 선택은 별도 연결이 필요하다.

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
- 폴더 핸들, 모델 및 인증 정보, 실행 이력·출처, 문서·복구 기록, 환경과 창 배치는 변환 범위 밖이다. 가져오기 코드는 이러한 필드를 사용해 파일이나 계정을 열지 않는다. 업무별 폴더는 네이티브에서 다시 연결해야 한다.

## 읽기와 쓰기 제한

- 원본은 호출자가 지정한 절대 경로의 JSON 파일 하나다. Windows 읽기 전용 핸들로 열고, 직접 지정한 재분석 지점은 거절한다. 가져오기가 끝날 때까지 다른 쓰기·삭제 핸들과 공유하지 않는다. 원본을 수정하거나 옮기지 않는다.
- 원본 JSON과 네이티브 스냅샷에는 각각 4 MiB 제한이 적용된다. 네이티브 저장 한도는 업무 128개, 업무별 채팅 128개, 채팅별 메시지 1,024개, 이름·제목 512 UTF-8 바이트, 메시지 64 KiB다.
- 가져오기 대상은 기존 업무 스냅샷이 없는 네이티브 프로필이다. 전환이 모두 끝난 뒤 쓰기 잠금을 잡고 저장 대상을 다시 확인한다. 임시 파일에 저장·재검증하고 기존 파일 덮어쓰기 없이 한 번에 게시한다. 성공 시 첫 네이티브 리비전은 1이다. 기존 파일, 손상된 파일, 동시 저장이 확인되면 원래 바이트를 보존한다.
- `InvalidLegacyProfile`은 구형 JSON 구조 또는 소유 관계 오류, `UnsupportedLegacyVersion(u32)`은 알 수 없는 버전, `ImportDestinationExists`는 이미 열린 네이티브 프로필에 스냅샷이 있는 경우다. 네이티브 데이터의 손상·변경에는 기존 `CorruptSnapshot`·`StaleState`를 사용한다. 원본을 다른 앱이 쓰는 중이면 Windows 공유 오류를 `Io`로 반환한다.

## 검증

표적 테스트는 임시 파일의 구형 v1 데이터를 가져온 뒤 새 테스트 프로세스에서 두 업무의 활성 채팅과 메시지, 교차 업무 조회 거절을 검증한다. 손상된 JSON과 대상, 미래 버전, 잘못된 채팅 소유 관계, 원본 잠금, 크기 초과, 동시 저장을 거절하고 원본·대상 바이트 및 별도 프로필의 격리를 확인한다.

`cargo test --offline --locked --jobs 2 --lib --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-nr18 --target x86_64-pc-windows-gnu workspaces::`에서 18건이 통과했고 실패는 없었다. 로그는 `build/rhwp-wrap/nr18-legacy-import.log`에 있다.

공개 CLI 연결 뒤에는 `cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-nr18 --target x86_64-pc-windows-gnu --test native_workspace_import`에서 2건이 통과했고 실패는 없었다. 독립 프로세스로 미리 보기, 가져오기, 재실행 후 조회를 실행했다. 임시 원본과 별도 임시 프로필에서 읽기 전용 명령의 파일 미생성, 원본 해시 불일치, 손상·기존 대상의 바이트 보존을 확인했다. 로그는 `build/rhwp-wrap/nr18-legacy-cli.log`에 있다.

같은 변경에서 업무 저장 라이브러리 검사 18건을 다시 실행했으며 모두 통과했다. 로그는 `build/rhwp-wrap/nr18-legacy-cli-store.log`에 있다.
