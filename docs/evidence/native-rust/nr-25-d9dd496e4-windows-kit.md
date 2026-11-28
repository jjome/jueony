# NR-25 정규 259 Windows x64 휴대용 키트

2026-11-28. 소스 `d9dd496e446906c63d518c79de13184d6e771ee6`, 트리 `7ba356d00bd2dbf43406116c97b067fa7ef1f92d`. 준비 엔진 259 `41f7050456583572`, 매니페스트 SHA-256 `5c8742db797993e987d434fbb6c3c48d081228f35488124e3091ce8b8054c492`. 보존한 소스 TAR와 정규 엔진 파일 2,118개의 지문을 대조했다. Windows GNU locked/offline/jobs 1 release에서 엔진·래퍼·세 실행 파일의 최적화 수준 3과 새 산출물을 Cargo 영수증으로 확인했다.

| 산출물 | SHA-256 |
| --- | --- |
| `Jueony-0.1.0-win-x64-portable-d9dd496e4.zip` | `bd81154a11c5cc046b1b4c672fd3517a8dd4d24bd6d2ff1960691bdf48560bef` |
| `package.json` | `c7758d4e26785b5bf846bea31e5b73fc4a3ac75d8242b61f2b805fe8502046fc` |
| `native-build.json` | `7cf20f2dc9ed77e4e45a5b55e793ab606c4bf56fdcd81afade91e89f62a95b70` |
| `jueony-editor-native.exe` | `861b5d4c7eb67726968f8745350161585b2643bd2bd45e03a45db3b7edf21beb` |
| `jueony-doc.exe` | `21c0803592089dc990a421e0163071f2795662c619db5fe293649499c5a68626` |
| `jueony-workspace.exe` | `52658318d957fe07e95604e4f12bb982ebb0688ad0a32d77e5def64fb0794f1b` |

ZIP 크기는 81,053,273 B이며 파일 19개를 담는다. 패키지 파일 16개의 크기·SHA-256을 ZIP, 임시 설치 및 GUI 실행용 네 복사본에서 대조했다. 실행 전후 ZIP, 세 원본 실행 파일, 설치 파일과 합성 문서의 지문을 보존했다. 동봉 스크립트 지문은 빌드에 사용한 동결 소스와 대조했다. Windows 작업 사본의 줄끝 차이 때문에 중단된 초기 대조에서는 GUI를 실행하지 않았다.

## 143자·187자 경로의 창과 다시 그리기

| 실행 파일 절대 경로 길이 | HWP | HWPX |
| --- | --- | --- |
| 143자 ASCII | 통과 | 통과 |
| 187자 ASCII | 통과 | 통과 |

각 경우 정확한 문서 제목, 소유 HWND의 갱신 영역과 동기 `WM_PAINT` 응답, 갱신 영역 소진, 정상 종료를 확인했다. 폐기 Known Folder가 비어 있는 것을 확인한 뒤 첫 합성 실행이 `Jueony` 디렉터리를 생성하는 것을 기록했다. 이후에도 같은 폐기 경계에서 합성 파일을 사용했다. 실제 사용자 프로필과 제품 파일 연결은 검수 범위 밖이다. 187자 재현 환경의 AMD 초기화 원인과 제품 변경은 [최초 조판 대상 검수](nr-25-amd-software-hwnd-startup.md)에 있다.

## CLI와 기관 선언

- 두 합성 형식의 원본을 읽고 한 쪽을 PDF로 내보냈다. Poppler가 두 파일을 A4 1쪽으로 읽었다. 범위 밖 요청과 이미 있는 파일 덮어쓰기는 거절됐고 원본과 패키지 지문은 유지됐다. 두 출력의 SHA-256은 `74022453661076bc3f1b0596cd68a3d58eeda203ba38cfe2a796005eba208d78`이며 글꼴 대체 경고가 있었다.
- 업무 CLI는 합성 v1 내보내기의 두 업무를 작업용 저장소에 가져왔고, 별개 저장소가 비어 있는 것을 확인했다.
- 이 ZIP을 대상으로 오프라인 기관 선언을 대조했다. 같은 서비스 목적지만 통과했고 다른 포트, 경로 대소문자 차이, 참고 전용 목적지는 거절됐다. ZIP과 준비한 파일 20개의 지문을 보존했다.

| 원시 기록 | SHA-256 |
| --- | --- |
| `build/nr25/p259guid9b/results.json` | `45f82b291b5e30ca62486127cdffb8957e71a3870ff006e0f5334667d118d428` |
| `build/nr25/release-d9dd496e4/pdf-cli/release-check.json` | `9827139884d13369cb759ad939c79d4406605280980904f3e83d3d8ab823b85e` |
| `build/nr25/release-d9dd496e4/workspace-cli.log` | `3110e2280085e7c18eb4b8e5b311452e22a7f00fdf79633b24937642c177ccbe` |
| `build/nr25/release-d9dd496e4/institution-preflight.log` | `1231bdbeab6b29ac800ebbc44ed92b330802c0d9b5194dd2340489f103e2865c` |

ZIP과 빌드 영수증은 로컬 `build/nr25/release-d9dd496e4`에 있다. 실제 기관망, 독립 한글 2024 조판, 물리 인쇄, 깨끗한 별도 Windows 설치 및 다른 GPU의 렌더링은 후속 검수 범위다.
