# NR-25 8a5090aef Windows x64 휴대용 키트

2026-11-28. 승인 소스 `8a5090aef46deb7d19fff515b4d8391ae0ea129e`, 트리 `1314a086fd3c7f88965bf2fdea65e3699e3387e7`로 빌드했다. 공식 rhwp 257 `ccf528d99a449241`, Windows GNU release, locked offline jobs 1을 사용했다. 테스트 feature 없이 15분 44초에 빌드됐다. 엔진·래퍼와 세 실행 파일은 이 소스의 새 산출물이다.

| 산출물 | 크기 | SHA-256 |
| --- | ---: | --- |
| `Jueony-0.1.0-win-x64-portable-8a5090aef.zip` | 78,055,848 B | `02d41b1197d108016d8fc2ccd85bbac8442257c5bdda9665013b65953754f167` |
| `package.json` | 2,926 B | `9773e3515ebc5f37d6523fa2904c1643b77120741d779ade35d496415d185df6` |
| `native-build.json` | 484 B | `a3ad5f22c1cdb12c1b9818b3c4e1b4d869ad73076944343b946da229bec114af` |

작업 저장소 `build/nr25/release-8a5090aef`에 ZIP, 매니페스트와 영수증을 보관했다. ZIP 파일 엔트리 19개의 크기와 SHA-256을 키트 원본에 각각 대조했다. 폐기 설치의 파일 16개는 페이로드와 일치했으며 편집기·문서 CLI·업무 CLI 세 PE는 x64였다. 검수 기록 22개와 handoff를 같은 경로의 `verification`에 해시 대조 후 복사했다. 이전 자료 89개의 전후 지문도 일치했다.

합성 HWP·HWPX의 저장 사본과 재열기 audit, 기존 파일 덮어쓰기 거절, 두 양형식 A4 1쪽 PDF 및 독립 합성 업무·채팅 두 개를 확인했다. PDF는 두 형식에서 이전 `ea405a3f…`와 동일했고, D2Coding 미설치 경고가 있었다. [같은 PDF의 이전 시각 검수](nr-25-aa5c7837-windows-kit.md#pdf-시각-재검수)

독립 GUI 확인은 `Empty disposable Known Folder required before launching GUI`로 종료 1이었다. 편집기는 실행 단계에 도달하지 않았다. 일반·격리 앱 검수와 휴대용 GUI 시동 검수는 각 결과로 기록한다. 파일 연결, 운영 설치 및 사용자 프로필은 사용하지 않았다. [같은 제품 범위의 최근 Windows 검수](nr-26-batch94-95-app-windows.md)

이후 폐기 프로필 재검수에서 기본 설치와 143자 경로의 모의 업그레이드가 HWP·HWPX GUI를 열고 정상 종료했다. 같은 설치 파일의 187자 경로에서는 창을 열기 전에 `0xC0000409`를 재현했다. [휴대용 GUI 재검수](nr-25-portable-gui-profile-preflight.md#8a5090aef-배포-gui-재검수)
