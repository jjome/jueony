# N045 26b3b61d 정규 설치 GUI의 손상 정책 거절

로컬 main 점검 기준 `beacf1e78d3cbae717fc628662311191ac7596c0`, 정규 설치 제품 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`, 엔진 `2d33cc40da36477e` 256패치. 공식 패키지와 기존 설치본의 매니페스트, 엔진 출처, 실행 파일 3개 지문을 재확인했다. GUI SHA-256은 `d44455ac601c85703b39251dd6f2cbd2eb4f56c53576d45490877ecb44e0e2d2`다. [설치 지문](nr-25-26b3b61d-installed-section-consent.md) [별도 사전 검사](n045-26b3b61d-institution-release-preflight.md)

실행 전 고정 `window.rs`에서 정책 오류가 키 저장 확인보다 먼저 반환되고, 새 합성 키를 넣으면 키 저장 확인이 반환되기 전에는 제공자 작업을 생성하지 않음을 확인했다. 고정 `model_dialog.rs`에서 비어 있지 않은 합성 키는 교체 키로 해석된다. 기존 하니스는 예상 밖 키 저장 창을 발견하면 버튼에 응답하지 않고 검수 소유 편집기만 종료한다.

빈 폐기 프로필에 합성 업무·채팅만 설정하고, 프로세스 전용 `JUEONY_INSTITUTION_POLICY`에 불완전한 JSON을 지정했다. 정규 메뉴 1702에서 합성 본문을 선택하고 임시 합성 키로 외부 전송 확인을 열었다. 확인 직후 주 창에 **기관 전송 정책 구성이 올바르지 않습니다.**가 표시됐다. 키 저장 창·응답 창·자격증명 디렉터리는 나타나지 않았다. 원본·작업 사본·업무 상태·정책 JSON 지문이 보존됐고 편집기와 실행기는 종료 코드 0을 반환했다.

```powershell
& ./scripts/Verify-NativeInstalledPreviews.ps1 -Probe MalformedPolicy -SourceRoot $fixedSource -InstallDirectory $installed -EditorSha256 $editorHash -ScratchDirectory $newScratch
```

합성 HWPX SHA-256 `a37b95ece1cf3557e537fc4b2c50c04bc282a0e35effe93c679055f1e02e5c70`. `build/task17/26b3b61d/n045-malformed-runtime.log` SHA-256 `9cdb1507cab00ce1994d799e6b62b1d10dd19087c070bfb979744818f5f26bcd`, `n045-malformed-runtime/malformed-policy-notice.png` SHA-256 `a958e48d82cf0ba7b63f0ea5bd56a01dab2afce3936915296d691afe0be247f4`.

외부 연결·패킷 계측, 운영 키와 기관 실정책, 실제 사용자 프로필, 제품 변경·새 빌드·새 설치는 미실행이다. 공용 main·진행 문서·원격은 변경하지 않았다.
