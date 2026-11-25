# G129 설치 키트의 스캔 PDF OCR 검증

소스 `35d8c0c0268be05586946bdc22305e680172037d`, 엔진 `2d33cc40da36477e`와 패치 256개. 지정 `package-35d8c0c0/offline-kit`의 `kit-result.json`, 패키지 영수증, 빌드 영수증, `source.log`의 아카이브 지문과 검사·빌드·패키지 종료 코드 0을 대조했다. 소스 아카이브 SHA-256은 `48abb696d6d43e2e69a545f18ddfee08c300e5e3a16906157e82b1ae805445f8`이다.

| 파일 | SHA-256 |
| --- | --- |
| `package.json` | `890674bc9734dac1fe51620e16d372d257e36db1027d5a22041d9ba0a4d8fbeb` |
| `jueony-editor-native.exe` | `16d092e1a929806e576803da7ae13fe649e4fe30a261c0887847859fdc7205f6` |
| `jueony-doc.exe` | `ca5483df2f29581ad4342b90fa6db97d10453841eb81e769cad19e6f889c896c` |
| `jueony-workspace.exe` | `c3a78d25c2af1aab05351abcf5dc1033424204785f849ae0cd083daba6847cb9` |
| 합성 스캔 PDF | `6a68830a17786502e4c6e9ca2d326462121b101d508abf539b457c854e04dcea` |
| 승인한 HWPX | `be9e5e31dcac59007e22cac41a4099d1b2004019eb2f63d745079773e17b79d5` |
| 선점된 대상 | `07953d8bcf2a82a6bef9685cf6a4c80a5884ae196cf937c68da874d511962b2d` |

정규 설치 스크립트를 폐기 폴더에서 실행했고 설치된 세 실행 파일도 매니페스트와 대조했다. 설치된 편집기의 메뉴 `1803`으로 실제 Shell의 PDF 및 대상 선택을 거쳤다. `1 ko`를 입력해 편집기가 소유한 스캔 PDF OCR 검토 창에서 인식 결과 `대한민국 한글 문서`, 쪽·언어, SHA-256과 손실 안내를 확인했다. 취소는 사본을 쓰지 않았다. 검토 중 선점된 대상은 승인 뒤에도 해시와 탭 수가 유지됐다. 비어 있는 경로에 승인하면 새 HWPX 탭이 열렸다. 다시 실행한 편집기로 HWPX를 열고 섹션 XML의 인식 문구를 대조했다. 최초와 재열기 편집기 모두 정규 종료 코드 `0`을 반환했다. 스캔 PDF 원본과 검수용 복사본의 지문은 일치했다.

첫 검수에서 일반 `WM_COMMAND`만 보냈을 때 OCR 창의 승인 요청이 무시됐다. 정규 창은 승인 버튼의 실제 HWND도 검사하므로 최종 하니스는 소유 창의 활성 버튼 핸들을 메시지에 전달했다. 제품 코드는 변경하지 않았다. 설치 언어 추가, 네트워크, 새 빌드, 다른 키트 및 운영 링크는 사용하지 않았다.

```powershell
& ./scripts/native-verification/Test-InstalledG129Ocr.ps1 -Kit $kit -ScanPdf $verifiedScan -ScratchDirectory $newScratch
```

`$kit`은 지정 `35d8c0c0` 키트, `$verifiedScan`은 위 SHA-256의 07 합성 입력, `$newScratch`는 새 폐기 폴더다. 하니스는 비어 있는 격리 Windows Known Folder를 확인한 뒤 설치한다. 이번 결과는 `build/g129-installed-ocr/verified/result.json`, 검토 창 텍스트는 `build/g129-installed-ocr/verified/review.log`에 있다.
