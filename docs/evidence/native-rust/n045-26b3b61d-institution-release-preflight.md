# N045 기관 설치 약정 사전 검사

로컬 main 점검 기준 `ccc441c858b5f34dce58ffc094429b1b0a69ab22`, 제품 `26b3b61dbb26ee0fde3a89dba96e94f925d26e06`, 공식 엔진 `2d33cc40da36477e` 256패치. 작업 01의 `build/rhwp-wrap/package-26b3b61d/offline-kit/package`를 입력으로 사용했다. 패키지 매니페스트 SHA-256 `4ab8449547ba4aff5aef4a81433f97eecd7e3cf7d393f98bd8057f298f075f00`과 실행 파일 3개·엔진 출처 지문을 대조했다. [출처와 전체 지문](nr-25-26b3b61d-installed-section-consent.md)

고정 소스의 `scripts/test-native-editor-institution-release.ps1`만 실행했다. 스크립트와 키트 생성·감사·설치·패키지 검증 스크립트에 제품 기준과 main 기준 사이의 차이가 없었다. 합성 입력은 기존 [두 쪽 줌 시료](nr-05-26b3b61d-installed-zoom-page.md)의 HWP `59c0f4a0ede04c5433dd74d5107e4f071b84aaffa6871688e6b16b360b674a31`, HWPX `0d0dd17d34a55c5182de8346a37e5ce32c0192e77c30c146fc4f3303970a892c`였다.

```powershell
& $fixedScript -PackageDirectory $officialKitPackage -ExpectedPackageManifestSha256 $packageHash -HwpFixture $hwp -HwpxFixture $hwpx -ScratchDirectory $newScratch
```

- 합성 약정으로 시험용 키트를 생성했다. 사전 검사는 약정 자산 6개를 확인해 `OfflineAssetsVerified`를 반환했고 설치 루트는 비어 있었다.
- 별도 명시 설치 후 게시본 CLI가 HWP·HWPX를 각각 2쪽으로 읽었다.
- 후보 키트의 `institution/sample.hwp`만 교체하자 SHA-256 불일치로 사전 검사에서 거절됐다. 승인 키트·패키지·합성 원본·게시 설치 파일과 매니페스트는 보존됐다. 종료 코드 0.

근거 경로는 `build/task17/26b3b61d/n045-institution-release/`다. `run.log` SHA-256은 `c7184b3c8b80f6648822c88eef57968cd075928839787f25ead120ef43a42602`, `run/institution.json`은 `cc0937474fe28c66b8e8752eedc27f2ee03aeb9c62b9eaaaa89972d5efd3b4f7`, 고정 시험 스크립트는 `abec3849098e76f3dcbba5c48a4ed3aa561867de6e821f67be3969e92ad166e5`다.

외부 연결·기관 실정책·운영 설치·사용자 프로필·OS 정책·신규 빌드는 사용하지 않았다. 공용 main·진행 문서·원격 변경은 없었다.
