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

## 정규 258 실행 파일의 경로 재현

[101차 검수용 실제 EXE](nr-26-batch101-windows.md#실제-실행-파일의-양형식-시작과-pdf)를 지문 확인 후 폐기 토큰에서 같은 합성 HWP와 작업 폴더로 실행했다. 143자 경로의 편집기는 예상 제목을 표시하고 정상 종료했다. 187자 ASCII 경로의 동일 파일은 제목을 표시하기 전에 `0xC0000409`로 종료했다. 같은 소스의 문서 CLI는 두 길이 모두 `inspect`를 정상 실행했다.

동일한 로컬 Rust GNU 도구로 빌드한 최소 `main` 표식 프로그램 두 개도 같은 실행기로 대조했다. `console`과 `windows` 하위 시스템 모두 143자 및 187자에서 표식을 출력하고 정상 종료했다. Jueony 편집기의 시작 표식을 추가한 빌드에서 최초 종료 지점을 좁히는 검증이 남았다.

| 기록 | SHA-256 |
| --- | --- |
| `build/nr26/b101-path-e11fea8b/path-receipt.json` | `d6d2880a4f3479fbc0b5604419d0003d49d28dcb80e55674560f0da0df9cd68c` |
| `build/nr26/b101-cli-path-c1de8111/path-receipt.json` | `a5f9e1bbbf6c6e7342e30ba4a96081b8a0b549db9f20c01a8f4a5e652672f786` |
| `build/nr26/subsystem-925defbd/probe-results.json` | `904f2c33cd0cefecb745abf3315d3e91a102a8431df9df9d79c5172b6e6f9501` |

같은 187자 실행 파일을 문서 인수 없이 다시 시작했을 때는 `Jueony` 창을 관측하고 닫기를 요청한 뒤 `0xC0000409`를 기록했다. 이후 같은 실행 파일에서 창 제목을 관측하고 1.5초 기다린 대조는 143자·187자와 빈 문서·HWP 조합 네 건 모두 정상 종료했다. 187자에서 즉시 닫기와 1.5초 후 닫기를 다시 대조한 네 건도 모두 정상 종료했다. 같은 절대 경로에서 성공과 실패가 모두 관측됐으며, 종료 원인과 정확한 시점은 미확정이다.

| 후속 기록 | SHA-256 |
| --- | --- |
| `build/nr26/b101-path-e11fea8b/path-no-document-receipt.json` | `9f075e0cb72bac0a111f729ffd5933b658a52579f6e4b51943fe89e0d3f41040` |
| `build/nr26/b101-path-e11fea8b/window-timing-receipt.json` | `916ed47c6aafc2c837502198b3762e618793ff8d617aa15c4185264c19309bc6` |
| `build/nr26/b101-path-e11fea8b/window-close-delay-receipt.json` | `e5baae3259f45cd321e77767967f1efc8edfe9c65c0bc513b1a35b587d4f43a2` |
