# NR-25 6cf9c673 Windows 휴대용 키트

제품 `6cf9c673b51d3176feab2b0ed1f00417812195f6`, 트리 `d381195e79648044893cae5653c02521c372c7f1`, 아카이브 SHA-256 `3CB376217F76160A59CB99E33B17B610D5DF53236E76289B0AD8B8DA5FDF89D1`. 공식 257패치 준비 엔진 `ccf528d99a449241`, 준비 매니페스트 SHA-256 `51A72CACA05A4F5C6CC8EB43A2B6FB249E511ABA24DF3D6EB08B49EFB11F0390`. 이전 최적화 캐시는 새 전용 경로로 복사했다. Windows GNU `cargo build --release --locked --offline --jobs 1`은 15분 33초, 종료 0이다. Cargo JSON에서 세 제품 EXE 각각 새 컴파일 산출물임을 확인했다.

`scripts/Package-NativeEditor.ps1`, `scripts/New-NativeEditorOfflineKit.ps1`, 키트의 공식 `Install-NativeEditorPortable.ps1`를 사용했다. ZIP의 19개 파일을 열어 압축 엔트리별 SHA-256을 키트 원본과 대조했다. 설치한 16개 파일의 크기와 SHA-256은 키트 payload와 각각 일치했고 게시 폴더를 패키저로 재검증했다. 배포 메타데이터의 버전은 0.1.0, 대상은 `x86_64-pc-windows-gnu`이며 세 PE 파일 모두 x64이다. PE 파일·제품 버전 리소스 값은 비어 있다.

| 실행 파일 | 바이트 | SHA-256 |
| --- | ---: | --- |
| jueony-editor-native.exe | 71,187,968 | `F834933040BA7285F1D4518C13308B0F97B9C7FE5204AC188608AA528E62D446` |
| jueony-doc.exe | 65,002,496 | `55E7941C687D5B16502365A8F6FB8241C012FF273A6433D392C0E4A64477A3A5` |
| jueony-workspace.exe | 64,628,224 | `71457F3AD52C768024EBB6F3C40E5A5CEA735A2D4414E6E1724D81602AA31F64` |

설치된 CLI에서 합성 HWP/HWPX를 각각 무편집 동형식 사본으로 저장하고 한 쪽으로 재열었다. 원본/사본의 inspect와 audit 출력이 각 형식에서 동일했고, 기존 사본 대상 재실행은 종료 1과 사본 SHA 보존을 확인했다. 원본 SHA도 그대로였다. 두 사본에서 각각 A4 한 쪽 PDF(595.28 × 841.86 pt)를 생성했다. 설치된 workspace CLI가 별도 합성 업무 두 개의 내보내기 미리보기, 승인 가져오기, 저장된 업무별 채팅 격리 및 원본 지문 보존을 통과했다. 폐기 설치 및 CLI 스모크 종료 0이다.

GUI는 비어 있는 폐기 Known Folder를 확인한 셸에서 전용 데스크톱 `CreateDesktopW`가 Win32 5로 막혀 실행하지 못했다. 동일 권한 호출만 따로 확인했고 편집기 프로세스는 시작하지 않았다. 운영 설치·파일 연결 등록·외부 계정·사용자 문서는 사용하지 않았다. 기존 e6d·a43·e2 ZIP과 57차 시료를 포함한 94개 경로의 전후 SHA-256이 일치했다.

원시 경로 `C:/Users/jjome/.codex/worktrees/jueony-nr26-g019-n022/jueony/build/nr25/release-6cf9c673`. 폐기 게시 위치는 이 경로의 `scratch-install/Jueony-0.1.0-win-x64`다. `zip.log`는 엔트리별 해시, `payload-hashes.json`과 `installed-hashes.json`은 배포·설치 목록, `launcher-metadata.json`은 실행 파일 지문, `document-smoke.json`과 `workspace-smoke.log`는 두 CLI 결과를 기록한다. `gui.log`는 첫 시도, `gui-desktop-probe.log`는 Win32 번호 재확인이다.

| 산출물 | 바이트 | SHA-256 |
| --- | ---: | --- |
| Jueony-0.1.0-win-x64-portable-6cf9c673.zip | 77,688,637 | `E7D180978FE9E66D9E190D9F8836DA19D3490440EED11B5CDDEC3B9997FE73E2` |
| kit/package/package.json | 2,926 | `E9021887744EBA810CB8C0E7626C91F90491ECA217AE4AB482319F3A4C3DBF71` |
| receipt.json | 484 | `3BB46AD108A58F28C7FB4B667702C8AC51C32AA2DE356003873F3F6E2C0B6AD6` |
