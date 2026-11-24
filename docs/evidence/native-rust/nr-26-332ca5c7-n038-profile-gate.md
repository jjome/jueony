# NR-26 N038 정규 설치의 Known Folder 사전 검사

작업 17 · 비교 기준 `332ca5c72b38efdd9a3cacf24f6aefbd8fe7e6e5`

검수에 사용할 정규 편집기는 기존 `52d5d8d5b12ee9f84ad47994c47e72da32e0d8f9`의 오프라인 설치본이다. 편집기 SHA-256은 `e5a019a917d502356642ec0d254cc9e555e33c4167a8252115ecc5cda761f351`, 패키지 매니페스트 SHA-256은 `7f21aeb9247a4cc8f40f74e4734d274cc212fac1e69a769176cdd850eb3b86e3`, 엔진 입력 ID는 `51a97fdb577378f1`이다. 두 기준 사이 N038 매크로 저장소·재생·확인 대화상자, 프로필 해석 및 래퍼의 표 쪽 나눔 파일에 차이가 없었다. [기존 설치에서 확인한 승인 실패 원복](nr-26-725395e1-n038-installed-followup.md)

## 관찰 결과

제품과 같은 `SHGetKnownFolderPath(FOLDERID_LocalAppData)` 호출은 프로세스의 `LOCALAPPDATA`, `APPDATA`, `TEMP`, `TMP`를 워크트리 안으로 지정한 뒤에도 동일한 Codex 폐기 Known Folder를 반환했다. 그 경로는 워크트리 밖이다. 현재 환경에는 워크트리 내부 폴더를 실제 Known Folder로 사용하는 승인된 설정을 확인하지 못했다.

같은 디렉터리의 새 대상에 `MoveFileExW(..., 0)`으로 합성 파일을 게시했다. 두 경로 모두 바이트 범위 잠금을 얻었다. 워크트리 대조군에서는 이동이 성공하고 대상 해시가 일치했다. 공식 폐기 Known Folder에서는 Win32 오류 **5**가 반환됐다. 임시 파일이 남았고 게시 대상은 생기지 않았다. 정상 설치 기록 재시도의 사전 조건이 충족되지 않아 이번에는 정규 앱을 실행하거나 다시 빌드하지 않았다. 제품이 표시한 이전 게시 실패와 일치하는 환경 제약을 관찰했으며 제품 내부 호출의 오류 코드는 별도로 확인되지 않았다.

```powershell
$run = 'build/task17/52d5d8d5'
& ./scripts/Test-NativeInstalledRecordingProfile.ps1 `
  -PortableTestHelper "$run/source/scripts/test-native-editor-portable-install.ps1" `
  -ScratchDirectory "$run/n038-profile-332ca5c7-reproduction"
```

최종 영수증은 `build/task17/52d5d8d5/n038-profile-332ca5c7-final/result.json`이고 SHA-256은 `007b4745645badd01a5a7c5aeef2db5b5a6b388d480b8d7fc6261d04bb2a7920`이다.

## 실제 Windows 재착수 조건

별도 Windows VM의 새 로컬 시험 계정에서 Windows가 반환하는 LocalAppData를 확인한다. 테스트 계정의 실제 Known Folder가 비어 있고 동일 디렉터리 이동·잠금·바이트 확인이 성공해야 한다. 해당 VM의 전용 계정과 Known Folder를 명시해 허용하는 검수기 진입을 마련한 후, 검증된 포터블 패키지를 그 계정의 시험 폴더에 설치한다. 합성 HWPX와 두 합성 업무만 사용해 기존 실행기의 기본 성공 모드에서 취소, 정상 게시, 업무 1의 schema 9 기록, 업무 3 격리, 새 이름 저장·CLI/GUI 재열기, 원본 해시 보존을 확인한다. 호스트의 사용자 프로필과 등록 정보는 검수 범위 밖이다.
