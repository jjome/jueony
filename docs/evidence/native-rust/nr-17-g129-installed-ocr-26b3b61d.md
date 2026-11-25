# G129 정규 설치본의 한국어 스캔 PDF OCR

로컬 main 점검 기준 `55792f967061f965b79512efea0789541359796c`, 제품 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`, 엔진 `2d33cc40da36477e` 256패치. 작업 01의 `package-26b3b61d/offline-kit` 출처 및 제품 아카이브 SHA-256 `27097b2015e8999a01758f0b603311bb847ae3e25109504e6eedeae1b271aa72`와 검사·빌드·패키지 종료 코드 0을 확인했다. 공식 패키지·엔진 및 설치 실행 파일의 지문을 대조했다. [키트 지문 전체](nr-25-26b3b61d-installed-section-consent.md)

기존 `Test-InstalledG129Ocr.ps1`을 무시 경로에 복사했다. 제품 상수와 보조 스크립트의 루트만 정확한 제품 SHA와 `build/task17/26b3b61d/source`로 바꿨다. 빌드·키트·합성 PDF 지문 및 빈 폐기 Known Folder 가드는 유지했다. [기존 하니스 재현 명령](nr-17-g129-installed-ocr-35d8c0c0.md)

정규 Win32 메뉴 1803에서 합성 스캔 PDF를 열고 `1 ko`를 입력했다. 소유 OCR 검토 창에서 **대한민국 한글 문서**, 쪽·언어, 원본 및 검토 계획 지문, 손실 안내를 확인했다. 승인 후 새 HWPX 탭이 열렸다. 별도 편집기 프로세스에서 이를 다시 열고 섹션 XML의 문구도 대조했다. 두 편집기 종료 코드는 0이었다. 같은 하니스에 포함된 취소 및 선점 대상 보존도 통과했다.

첫 실행은 OCR 취소까지 관찰했으나 두 번째 파일 선택 뒤 `PDF OCR 쪽과 언어` 창을 기다리다 끝났다. 같은 하니스를 새 폐기 프로필과 스크래치에서 재실행해 정상 승인·재열기까지 통과했다. 최종 기록은 `build/task17/26b3b61d/g129-ocr-exact/` 아래에 있다.

| 입력 또는 산출물 | SHA-256 |
| --- | --- |
| 기존 합성 스캔 PDF 원본 및 폐기 사본 | `6a68830a17786502e4c6e9ca2d326462121b101d508abf539b457c854e04dcea` |
| `retry/ocr.hwpx` | `be9e5e31dcac59007e22cac41a4099d1b2004019eb2f63d745079773e17b79d5` |
| `retry/occupied.hwpx` | `07953d8bcf2a82a6bef9685cf6a4c80a5884ae196cf937c68da874d511962b2d` |
| `retry.log`와 `retry/result.json` | `898623a9840416667fee51165d3a962cbe280386d11853dcb95cd3875ffa1b22` |
| `retry/review.log` | `d6be751a9643ca311c8925192063a2f208f03641f009d40c3edd7b4b6c20181e` |

OCR 엔진·언어 설치/변경, 실제 사용자 설정·네트워크·새 빌드·제품 코드·공용 main·진행 문서·원격 변경은 없었다.
