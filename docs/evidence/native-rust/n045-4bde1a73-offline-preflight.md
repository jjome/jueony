# NR-25 N045 고정 257패치 키트 기관 사전 검사

제품 `4bde1a73077857d6b1cbd5c802e2eba786611eba`, 엔진 준비 ID `ccf528d99a449241`, 패치 257개. 공식 ZIP SHA-256 `8b8425a13b99a3f082af0bfa51f37718670179009c8bdfb5b9bb8a926e26e6a7`과 패키지 매니페스트 `36f66a3662a552badf00e3c0af9b95ae4fe4e9b41c86db3b66757ac506519177`을 대조했다.

- ZIP을 새 폐기 경로에 풀고 `Package-NativeEditor.ps1 -VerifyDirectory` 및 `Test-NativeEditorInstitutionKit.ps1`을 실행했다. 정책과 서비스 선언이 정확히 `https://localhost:9443/v1/responses`일 때 `OfflineAssetsVerified`였다. 포트만 변경한 선언, 서비스 URL fragment, 필수 정책 누락, 정책의 NTFS 하드 링크를 거절했다. 하드 링크는 최초 샌드박스 실행에서 OS가 거절하여 승인된 폐기 경로 실행에서 재현했다. 고지 9개를 포함한 추출 파일 20개와 원본 ZIP의 해시를 보존했다.
- 추출된 제품 `jueony-doc.exe inspect <합성 문서> 1`로 HWP·HWPX 두 형식이 통과했다. 원본과 폐기 사본의 해시가 일치했다.
- 22차 `optional-lib.exe` SHA-256 `101daf13c658220963a6cf38c63fcbc0bc181024e7e1014f07713f2d5fdad1e8`를 기록 매니페스트와 대조했다. 아래 제품 정책 단위 표적 세 개가 모두 통과했다. 실제 WinHTTP 시험에서 금지 입력은 로컬 리스너에 연결하지 않았고, 허용 및 비관리 요청은 합성 응답을 받았다. 키트의 합성 HTTPS 주소는 정적 정책 선언 대조에 사용했고, 런타임 시험은 제품의 모델 목적지 검증과 TCP localhost 시험 전송을 분리해 사용했다.

```text
model_runtime::institutional_policy::tests::rejects_bad_configuration_and_exact_destination_mismatches
model_runtime::institutional_policy::tests::blocks_unapproved_and_mixed_payloads_before_dispatch
model_runtime::tests::configured_institution_policy_blocks_dispatch_and_preserves_unmanaged_loopback
```

재현 스크립트는 `build/rhwp-wrap/n045-kit-4bde1a73/kit.ps1`에 있다. 런타임 표적은 각각 `--exact <이름> --include-ignored --test-threads=1 --nocapture`로 실행한다. 같은 폴더의 `kit.log`, `runtime.log`, `cli.log`에 근거가 있다. 운영 기관망·인증·장치, Poppler 동봉, 설치 및 GUI는 이번 범위에서 시험하지 않았다.
