# NR-26 N038 정규 설치 후속 검수

작업 17 · 소스 비교 기준 `725395e14d0e083b0660f5aed023305e5c3c6ef2`

정규 실행은 기존 `52d5d8d5b12ee9f84ad47994c47e72da32e0d8f9` 오프라인 포터블 설치의 편집기 SHA-256 `e5a019a917d502356642ec0d254cc9e555e33c4167a8252115ecc5cda761f351`을 사용했다. 준비 엔진 입력 ID는 `51a97fdb577378f1`, 패키지 매니페스트 SHA-256은 `7f21aeb9247a4cc8f40f74e4734d274cc212fac1e69a769176cdd850eb3b86e3`이다. 비교 기준까지 매크로 라이브러리·저장소·재생·확인 대화상자·래퍼 표 쪽 나눔 파일은 동일했다. `window.rs` 및 `preview.rs`의 N038 명령 분기와 캡처·승인 경로도 동일했다. 새 제품 빌드는 실행하지 않았다. [기존 설치와 격리 하니스](nr-26-52d5d8d5-installed-table-style-macro.md)

## 확인한 두 단계

1. 이전 자동 검수의 고정 좌표에서는 셀 문자 캐럿이 잡히지 않았다. `WM_INITMENUPOPUP`으로 실제 편집 메뉴를 갱신하고 **병합 시작 셀 지정**과 **표 제목행 및 쪽 나눔 1548**이 모두 활성화된 위치를 선택했다. 기존 합성 HWPX에서는 페이지 좌표 `(145,159)`에서 확인 창이 열렸다. 정규 편집기에서 새로 만든 2×2 표에서도 재현했다.
2. 매크로 목록의 업무 `합성 A`(ID 1), 유일한 정의 `합성 정의`, 메뉴 동작 `639`를 확인했다. 목록과 확인 창의 Win32 owner는 열린 편집기 HWND였다. 확인 창은 **나누지 않음 → 행 단위로 나눔**을 표시했다. 취소 뒤 기록이 없었다. 승인 뒤 활성 업무의 `recordings.lock`은 있었지만 업무 1·3 모두 기록 JSON이 없었다. 실제 창 상태 메시지는 **업무 기록을 저장하지 못해 표 행 나눔 변경을 취소했습니다.**였다.

별도 실행에서 승인 실패 후 정규 파일 저장·닫기·CLI 검사·GUI 재열기를 완료했다. 저장 HWPX의 표는 `pageBreak=NONE`을 유지했고 합성 원본과 두 업무 정의의 해시도 유지됐다. 이는 저장 실패 후 원복을 확인한 결과다. 성공한 승인 기록 게시와 행 단위 저장·재열기는 미확인이다.

별도 빈 폐기 Known Folder의 Win32 파일 시험은 바이트 범위 잠금을 통과했으나 같은 디렉터리의 새 대상에 `MoveFileExW(..., 0)`을 호출하면 오류 **5**가 났다. 임시 파일은 남고 대상은 생성되지 않았다. 제품은 새 기록에 `persist_noclobber`를 사용한다. 이 결과는 해당 환경에서 원자적 게시가 막힐 수 있음을 보여 준다. 제품 내부의 개별 OS 오류는 일반 정규 UI에서 확인할 수 없어 동일 호출이 직접 실패 원인인지는 미확인이다.

## 재현 및 증거

정규 설치 메뉴·저장·재열기는 한 번에 하나의 빈 폐기 Known Folder를 사용한다. `Verify-NativeInstalledRowBreakRecording.ps1`에 기존 설치 디렉터리와 편집기 해시, `narrow-table.hwpx` 및 새 작업 폴더를 지정한다. `-CreateTableFixture`는 정규 편집기에서 만든 새 2×2 표를 대신 사용한다. `-ExpectPublicationRollback`는 이번에 확인한 실패와 원복을 판정한다. 기본 실행은 정상 게시를 기대한다.

| `build/task17/52d5d8d5/` 증거 | SHA-256 |
| --- | --- |
| `n038-owner.log` | `9ccb6018bb06f7a891027f8eb8ea7947cabb94be1abfdd5ba251a3fcb876322e` |
| `n038-rollback.log` | `6bd872962ec345be8413c845ba810be3b11983b7f90462bb76a83c1750e7b93e` |
| `n038-rollback/publication-status.png` | `e79ad7582f20f563885e3f3a64fbb3dc585499853f94c7eca30a1b51bdab89de` |
| `n038-rollback/input.hwpx` | `d6ae9b6f46eee5ec764abff262e576f96a4ce67a086358f6d3e3eb2c9354e7a0` |
| `n038-rollback/approved.hwpx` (원복 뒤 새 이름 저장) | `564119b3e4a1601694fc3e1899d60d9d923d4e7973be2d1582a5770192a9b162` |
| `n038-atomic-probe.json` | `5a7f0da324187e736ac2ef733a72dd90c0928c0004e79dce34e6dab414addc0d` |

정상 게시 재검수에는 실제 사용자 경로와 분리되고 같은 디렉터리의 원자적 파일 이동을 허용하는 Windows 프로필이 필요하다. HWP 정규판 N038, 외부 계정·서비스 및 사용자 환경은 미실행이다.
