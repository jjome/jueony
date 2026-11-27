# NR-25 휴대용 GUI 프로필 사전 검사

기존 휴대 키트 실행 전 조건을 확인하는 [읽기 전용 검사](../../../scripts/Test-NativeEditorGuiProfile.ps1)를 추가했다. 현재 프로세스 토큰의 LocalAppData 경계, 그 아래 Jueony 항목의 존재, 상속된 기관 정책 변수 여부를 확인한다. 실패 코드는 실제 경로와 프로필 내용을 포함하지 않는다.

PowerShell 7에서 구문 검사를 통과했다. 현재 검사 프로세스의 기본 호출은 종료 0이었다. 범위 밖 루트를 지정하면 `KNOWN_FOLDER_OUTSIDE_DISPOSABLE_ROOT`, 합성 기관 정책을 상속하면 `INSTITUTION_POLICY_INHERITED`로 각각 종료 1이었다. Jueony 항목이 이미 있는 분기는 소스를 확인했다.

## 8a5090aef 배포 GUI 재검수

[8a5090aef 휴대 키트](nr-25-8a5090aef-windows-kit.md)의 ZIP을 검증해 풀고 현재 토큰의 깨끗한 폐기 Known Folder로 실행했다. 기본 설치와 모의 업그레이드 설치의 CLI는 합성 HWP·HWPX를 각각 열어 한 쪽으로 읽었다. 기존 GUI 검수는 첫 창 제목을 확인하기 전에 프로세스가 `0xC0000409`로 종료했다.

같은 임시 설치본을 사용해 출력 스트림을 수집하며 두 형식을 다시 열었다. 기본 `0.1.0` 설치본은 HWP와 HWPX에서 정확한 창 제목을 표시하고 정상 종료했다. 모의 업그레이드 `0.1.0-install.qa.2026`은 두 형식에서 제목을 표시하기 전에 `0xC0000409`로 종료했다. 설치 실행 순서를 바꿔도 결과가 같았다. 두 폴더의 GUI 실행 파일은 검증된 ZIP 바이너리와 동일했다. 원본 ZIP과 합성 문서의 지문도 유지됐다.

모의 업그레이드 폴더의 이름과 매니페스트를 유지하고 동일한 파일 16개를 새 임시 위치로 복사해 지문을 대조했다. 실행 파일의 절대 경로가 143자인 복사본에서 HWP와 HWPX 모두 창을 표시하고 정상 종료했다. 경로가 187자인 새 ASCII 폴더의 복사본은 같은 HWP를 열 때 기존 종료 코드 `0xC0000409`를 재현했다. 실제 경로 제한과 종료 원인은 미확정이다.

| 기록 | SHA-256 |
| --- | --- |
| 기본 설치 우선 `gui-captured-retry.json` | `469796ebf266c23cf8be6500dd28110a71ac31168c5001f9d6794027eaba9e14` |
| 모의 업그레이드 우선 `gui-captured-reverse-order.json` | `ee9d664c8006b9453d073766f7929542867d2d72ae930e495bc3419daf9ca295` |
| 143자 경로 HWP `gui-captured-short-path.json` | `d4522d6c8bacb36919a5ed4944d759b1e67a7c882f31e045048520a079ae1251` |
| 143자 경로 HWPX `gui-captured-short-path-hwpx.json` | `8dc0cc462624ab6623945bbcf9def0a09ceed4628b1d714715ece220dd819d7d` |
| 187자 ASCII 경로 HWP `gui-captured-long-ascii-path.json` | `2ac9617795b65441f2b6498719b3557b352dcb61c1f016b5bf86253b189f9080` |

실행 결과는 `build/nr25/portable-gui-8a5090aef-63b1a459d4454864a68ff0ce96b7978b`에 보관했다. 작업공간·복구·탭 메뉴의 배포 GUI 검수는 남았다.
