# NR-25 오프라인 포터블 설치 위치와 파일 연결 검토

2026-11-25 Windows 독립 검수. 작업 01의 기존 정규 키트 두 개를 각각 빈 로컬 스크래치와 폐기용 Known Folder에서 검증했다. 입력은 작업 01의 `build/rhwp-wrap/package-<제품 약식 SHA>/offline-kit`이다. 키트 및 게시 사본의 매니페스트, 엔진 출처, 실행 파일 3개의 SHA-256이 기존 신뢰 기록과 일치했다.

| 제품 SHA | 준비 엔진 | 패키지 매니페스트 SHA-256 | 로컬 검수 로그와 SHA-256 |
| --- | --- | --- | --- |
| `5fc25ea0a6cd18f0a3526c350234d4faf8925bfa` | `14adbbf83c779371` / 255 | `e2610074d626e12f890e0e073ff9eebcfe595c490451222f787cd571d78ba5c4` | `build/task17/5fc25ea0/portable-location-02.log` · `dffe0d4ef8d2f82605189c6fa6b1e298250e89bb0440e4c2399521b71730ff06` |
| `27e4b1bc395f93d413b954927884db9b7e19ce8e` | `2d33cc40da36477e` / 256 | `317b6830fdb4bd1b0135902db1bb7784f96776862a27d97999198e693e87b277` | `build/task17/27e4b1bc/portable-location-03.log` · `ea4f4dd5be9244c1bddf74f7b8f5922d2b43a5373b3beac58435e52189ec35c7` |

- 양쪽 정규 설치 스크립트로 각 스크래치 아래 `Portable installation/Jueony-0.1.0-win-x64`에 설치했다. 같은 키트 재설치 2건 및 다른 제품 SHA의 동명 버전 설치 2건이 모두 기존 목적지 오류로 거절됐다. 기존 설치 파일 전체의 이름과 바이트가 유지됐고 설치 루트에 스테이징 폴더가 남지 않았다.
- 새 위치의 `jueony-doc.exe inspect`가 두 형식의 합성 문서를 각각 5쪽으로 읽었다. 설치된 GUI에 파일 경로를 직접 넘겨 각 문서의 실제 창 제목을 확인했다. 편집기 4회 모두 정상 종료 코드 0이며 합성 문서 해시가 유지됐다. 기존 합성 입력과 GUI 확인 함수를 재사용했다. 첫 27e4b1bc 시도는 검수기가 제목의 ` — Jueony` 접미사를 빠뜨려 창 대기에서 실패했다. 기존 정확 제목 검사 함수로 교체한 뒤 위 최종 로그 두 건이 정상 종료했다.
- 각 키트의 `New-NativeEditorAssociation.ps1`으로 생성한 등록·제거 파일을 검토했다. `.hwp`와 `.hwpx`의 `OpenWithProgids`가 같은 ProgID를 참조하며, 명령은 각각의 새 설치 위치에서 공백이 포함된 실행 파일 경로와 `%1`을 모두 따옴표로 감쌌다. 제거 파일은 두 확장자의 해당 ProgID 값과 ProgID 키를 제거하도록 생성됐고 `UserChoice`는 생성물에 없었다. 등록 파일 해시는 각각 `022a8a7e68ac43f6b6fa5f3f561ccb4841aa2bc4b060a21f26b88573b354f836`, `ed788dc17ef0ae7ec62e4a746bbde68349083e52c5627bd78316057d622fe5f0`이며 제거 파일은 두 키트 모두 `5bdb78ef4469b89bda2c18904bf632b455d9febfe713a06973731c5a80a7f18b`이다.

재현은 각기 새로운 폐기용 프로필에서 `scripts/Verify-NativePortableKitLocation.ps1 -KitRecord <대상 installed.json> -OtherKitRecord <다른 installed.json> -HelperScript <27e4b1bc 고정 소스/scripts/test-native-editor-portable-install.ps1> -FixtureStem <sparse-five 문서 경로에서 확장자를 뺀 값> -ScratchDirectory <새 로컬 작업 경로>`를 실행한다. `installed.json`은 각 `build/task17/<제품 약식 SHA>/`에 있고 문서 쌍은 27e4b1bc 검사 경로에 있다.

파일 연결 검수는 생성 및 검토까지다. OS 등록·기본 앱 변경·탐색기 연결 실행과 클린 OS는 미실행이다. 실제 사용자 프로필과 자료, 외부 연동, G091 재시도, 신규 빌드는 사용하지 않았다.
