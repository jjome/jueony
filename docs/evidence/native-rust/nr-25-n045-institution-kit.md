# NR-25 N045 기관 키트 오프라인 자산 사전 검사

Windows PowerShell 7에서 신뢰할 수 있는 작업 트리의 검사기를 실행한다. 선언 파일은 키트 바깥에 두고, 승인된 SHA-256을 별도 신뢰 경로에서 받는다.

```powershell
pwsh -NoProfile -File scripts/Test-NativeEditorInstitutionKit.ps1 -KitDirectory <kit> -Declaration <institution.json> -ExpectedDeclarationSha256 <trusted-sha256>
```

스키마 1의 필드는 다음과 같다.

| 필드 | 선언 내용 |
| --- | --- |
| `schema` | 정수 `1` |
| `manifests` | `package`에 키트의 앱 매니페스트 SHA-256. 선택형 Poppler를 동봉하면 `poppler`에 해당 매니페스트 SHA-256을 넣고, 생략하면 `null`을 넣는다. |
| `assets` | 패키지와 Poppler 하위의 기존 관리 파일을 제외한 키트 내 모든 파일의 `{path, sha256}` 배열. 설치·검증·연결 생성 스크립트와, 동봉 시 Poppler 검사 스크립트도 여기에 포함한다. |
| `notices` | 고지 파일 경로 배열. `package/THIRD_PARTY_NOTICES.md`와, 해당 시 `poppler/THIRD_PARTY_NOTICES.txt`를 포함한다. 추가 자산의 고지가 있으면 경로를 함께 선언한다. |
| `runtimePaths` | 역할과 키트 내부 파일 경로의 매핑. `editor`는 `package/jueony-editor-native.exe`이고, Poppler 동봉 시 `poppler`는 `poppler/pdftotext.exe`다. |
| `externalUrls` | `{url, kind}` 배열. `reference`는 HTTP 또는 HTTPS 문서·라이선스 참조이고, `service`는 HTTPS 서비스 선언이다. 외부 URL이 없으면 빈 배열로 명시한다. |

경로는 키트 기준이며 구분자는 `/`다. 기존 앱·Poppler 검사기가 담당 파일과 엔진 및 런타임 매니페스트를 검증한다. 별도 검사기는 키트의 나머지 파일을 순회해 미선언 파일, 누락, 해시 불일치, 중복 자산 선언, 로컬 경로 탈출, 재분석 지점 및 빈 런타임·고지 파일을 거절한다. 성공 시 실제 비교한 세 매니페스트 지문과 선언된 URL 분류를 반환한다.

URL 검사는 선언의 형식과 지문을 확인한다. 파일에서 URL을 추출하거나 접속 정책을 설정하지 않는다. 검사 중 공급자, Poppler, 설치기를 실행하지 않는다. 실제 기관망·런타임 공급자 정책과 서명은 별도 검수다.

## 합성 검수

```powershell
pwsh -NoProfile -File scripts/test-native-editor-institution-kit.ps1 -ScratchDirectory build/n045-institution-qa
```

기준 `ad0da2bbe5ef22114ce7ec6e68e2db0b5410c65f`의 기존 패키지 회귀로 합성 키트를 만들고 새 임시 경로에서 실행했다. **14건 통과, 종료 코드 0.** 기본 키트와 선택 Poppler 키트 2건이 통과했다. 선언·자산·Poppler 및 패키지 지문 불일치, 자산 누락, 미선언 파일, 경로 탈출, 고지·런타임 누락, HTTP 서비스 URL, URL 배열 누락 및 미선언 Poppler 폴더의 12건은 각각 실패했다.

## 기존 정규 Windows 릴리스로 분리 실행

검사기 기준은 통합 커밋 `07540ef3`이다. 앱 바이너리는 [기존 NR-25 Windows x64 GNU 릴리스 패키지](nr-25-offline-kit.md)를 별도로 기록된 매니페스트 해시로 확인해 재사용했다. 해당 빌드 영수증에는 앱 소스 커밋이 없으므로 이 결과의 제품 기준은 아래 패키지 지문으로 식별한다.

```powershell
$prepared = 'C:/Users/jjome/Documents/work/projects/jueony/jueony/build/rhwp-wrap'
$fixtures = Join-Path $prepared 'native-portable-install-qa-0307fd33/합성 문서'
$options = @{
    PackageDirectory = Join-Path $prepared 'Jueony-0.1.0-win-x64-qa-e3e5e42d'
    ExpectedPackageManifestSha256 = 'ab4ee239b59cebd4719f56b378615ef7d18c947edfc7ed4c2c56eaad78835843'
    HwpFixture = Join-Path $fixtures '테스트 문서.hwp'
    HwpxFixture = Join-Path $fixtures '테스트 문서.hwpx'
    ScratchDirectory = 'build/n045-institution-release'
}
./scripts/test-native-editor-institution-release.ps1 @options
```

재현 검수는 기존 키트 빌더로 만든 별도 폴더에 합성 HWP·HWPX와 고지를 복사하고, 키트 밖에 시험용 선언을 작성한다. 사전 검사 성공 직후 설치 디렉터리가 비었고 키트 파일이 그대로인지 대조한 뒤, 기존 설치기를 명시적으로 실행한다. 이 흐름에서 사전 검사의 성공과 설치기의 호출은 별도 단계다.

실제 릴리스에서 **종료 코드 0**으로 통과했다. 설치본 문서 CLI는 합성 HWP·HWPX를 각각 2쪽으로 읽었다. 거절 시험은 승인 키트와 별도의 복제본에서 HWP만 변조했다. 사전 검사가 설치 전 거절했고, 이전 설치본, 승인 키트, 입력 패키지, 합성 원본 및 두 키트의 패키지 매니페스트 지문을 보존했다. [실행 로그](nr-25-n045-institution-release.txt)

이 실행은 Poppler 미동봉 정규 릴리스의 결과다. Poppler 동봉과 해시 거절은 위 합성 검사에서 확인했다. 실제 기관 자산·기관망, 사용자 파일 연결·서명 및 외부 배포는 이번 검수 환경에 포함되지 않았다.
