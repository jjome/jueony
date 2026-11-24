# NR-25 G002 제3자 고지의 포장·설치 보존

검사 코드 기준은 `86798a66e981a9f527b99ab66ff2c1918e5ed69a`다. 앱은 [기존 정규 Windows x64 GNU 휴대 패키지](nr-25-offline-kit.md)를 사용했다. 패키지 매니페스트 SHA-256은 `ab4ee239b59cebd4719f56b378615ef7d18c947edfc7ed4c2c56eaad78835843`이다. 해당 빌드 영수증에는 앱 소스 커밋이 없다. 시험 업데이트는 기존 바이너리와 고지를 그대로 두고 임시 복제본의 버전 라벨만 바꿨다.

## 실제 입력

아래 경로는 `C:/Users/jjome/Documents/work/projects/jueony/jueony/build/rhwp-wrap` 기준이다. 입력 폴더는 읽기 전용으로 사용했다.

| 자산 | 실제 경로와 범위 |
| --- | --- |
| 앱 | `Jueony-0.1.0-win-x64-qa-e3e5e42d`. 앱 라이선스와 제3자 총괄 고지, rhwp 라이선스와 제3자 고지, Rust 라이브러리 저작권, svg2pdf Apache·MIT 라이선스와 NOTICE의 총 8개 파일. |
| 합성 문서 | `native-portable-install-qa-0307fd33/합성 문서/테스트 문서.hwp` 및 `테스트 문서.hwpx`. |
| 선택형 Poppler | `native-cli-pdf-poppler-probe/poppler/Library/bin/pdftotext.exe`. 실행 파일 지문 `1d1007cd28967c616282a6b29c2daac7902d68ba4563f8c57fcc8e153bb0466f`. |
| Poppler 라이선스 | 같은 폴더의 `poppler-26.07.0-h6618ce5_3.conda`에서 `info-poppler-26.07.0-h6618ce5_3.tar.zst`를 꺼내 내부 `info/licenses/COPYING`을 추출했다. 아카이브 지문 `3fdbb4caf50ecae4fa447cb7a7d6d5b521a39ae8d4de4f6565e0ce9cd6d7f903`, COPYING 지문 `ab15fd526bd8dd18a9e77ebc139656bf4d33e97fc7238cd11bf60e2b9b8666c6`. |

worktree의 `build/g002-86798a66/poppler-qa`에 실행 파일과 원본 COPYING의 사본인 `poppler-COPYING.txt`를 넣었다. `THIRD_PARTY_NOTICES.txt`는 원본 COPYING을 가리키는 QA 인벤토리 안내다. 이 세 파일의 단순 이름과 SHA-256으로 스키마 1 `poppler.json`을 만들었다. 이 세트에는 실행 의존 DLL이 없으며 Poppler를 실행하지 않았다.

## 재현

```powershell
$prepared = 'C:/Users/jjome/Documents/work/projects/jueony/jueony/build/rhwp-wrap'
$fixtures = Join-Path $prepared 'native-portable-install-qa-0307fd33/합성 문서'
$options = @{
    PackageDirectory = Join-Path $prepared 'Jueony-0.1.0-win-x64-qa-e3e5e42d'
    ExpectedManifestSha256 = 'ab4ee239b59cebd4719f56b378615ef7d18c947edfc7ed4c2c56eaad78835843'
    PopplerDirectory = 'build/g002-86798a66/poppler-qa'
    ExpectedPopplerManifestSha256 = '3ede03d028d3120c1b9cacadc5962e62dfc1041602c6d5548e220d63d97e72b7'
    HwpFixture = Join-Path $fixtures '테스트 문서.hwp'
    HwpxFixture = Join-Path $fixtures '테스트 문서.hwpx'
    ScratchDirectory = 'build/g002-86798a66/run-new'
}
./scripts/test-native-editor-notice-preservation.ps1 @options
```

검수기는 기존 키트 빌더와 휴대 설치 회귀를 사용한다. 독립 자산 사전 검사에는 미확인 파일 `institution-unavailable.dat`을 요구하는 별도 선언을 전달했다. 이 선언은 실제 파일을 추가하지 않고 누락을 재현한다. 공급자 정책 파일, 사용자 프로필, 키는 사용하지 않았다.

## 결과와 남은 범위

- 미확인 자산 선언은 설치 전 거절됐다. 승인 선언은 앱 설치와 재시도 뒤에도 두 매니페스트와 함께 검증을 통과했다.
- 앱 공지 8개의 SHA-256이 입력 패키지, 오프라인 키트, 최초 설치본, 게시 직전에 중단된 스테이징, 재시도로 게시한 설치본에서 모두 일치했다. 기존 회귀는 제3자 공지 변조도 거절했고, 최초·재시도 설치본의 CLI가 양형식 합성 문서를 각각 2쪽으로 읽었다.
- 선택형 Poppler는 기존 설치 계약대로 키트의 `poppler`에 남는다. 앱 설치와 재시도 뒤 실행 파일·COPYING·QA 고지·매니페스트의 SHA-256이 선택형 입력과 일치했다. [실행 로그와 파일별 지문](nr-25-g002-notice-preservation.txt)

스크립트는 종료 코드 0이었다. 정션 생성 제한으로 기존 회귀의 입력·출력 정션 두 건은 미실행이었다. 기관별 전체 자산 목록, Poppler 실행 의존 DLL과 그 고지, 최종 배포분의 법적 검토, 서명 및 외부 배포는 이 결과에 포함되지 않는다.
