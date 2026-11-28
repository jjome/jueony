# NR-25 N045 휴대 키트 오프라인 사전 검사

`8a5090aef` Windows x64 ZIP에 기존 기관 키트 검증기를 실행했다. ZIP SHA-256 `02d41b1197d108016d8fc2ccd85bbac8442257c5bdda9665013b65953754f167`. 새 작업 디렉터리에 키트를 풀고 합성 정책과 선언 파일을 추가했다. 키트에는 Poppler가 포함되지 않았다.

동일한 서비스 주소 선언은 `OfflineAssetsVerified`로 통과했다. 포트가 다른 선언, 경로의 대소문자만 다른 선언, 같은 주소를 참고용으로 선언한 경우는 모두 거절됐다. 검수 전후 원본 ZIP과 준비한 파일 20개의 SHA-256이 일치했다. 결과는 작업 트리와 로컬 `main`에서 각각 재현됐다.

재현 명령은 [N045 검사 스크립트](../../../scripts/test-native-editor-n045-portable-preflight.ps1)에 기존 ZIP 폴더와 아직 생성되지 않은 작업 폴더를 전달한다. 검증 범위는 오프라인 자산과 선언 대조까지다. 실제 기관 정책을 사용하는 런타임과 네트워크 검수는 대기 중이다.

## 기관 정책 업로드 종류 대조

`91354724f` 기준의 기존 키트 감사는 업로드 종류가 빈 배열이어도 통과했다. Rust의 기관 정책 읽기는 이 입력을 거절한다. 키트 감사에서도 각 규칙에 비어 있지 않은 배열을 요구하도록 맞췄다. [키트 검사기](../../../scripts/Test-NativeEditorInstitutionKit.ps1) · [앱 정책 검증](../../../apps/editor-native/src/model_runtime/institutional_policy.rs)

같은 합성 Win64 키트와 목적지 선언에서 각 정책 파일의 SHA-256을 검증했다. `uploads: ["prompt"]`는 `OfflineAssetsVerified`로 통과했고, `uploads: []`는 정책 배열 검사에서 거절됐다. 두 시험의 합성 실행 파일 SHA-256은 `a3dc129f6df7009236e99ee7ef83fae4a90985672beb5ebecabed5888b878b4f`로 같았다. 외부 연결 없이 검수했다.

로컬 `main` 작업 사본에서 [기관 키트 회귀](../../../scripts/test-native-editor-institution-kit.ps1)를 새 작업 폴더로 실행해 20개 확인과 종료 코드 0을 기록했다. 원시 `build/nr25/n045-uploads-audit-91354724.log`의 SHA-256은 `f8b89d2da9d01ab382265ac5bcb6d5e6df6825c9686b21b1996077cec73ece3b`다. 위 휴대 키트 ZIP과 현재 합성 감사 결과는 각각의 실행 자료다.

후속 감사에서 `prompt`, `selected_body`, `reference_excerpt`의 문자열과 대소문자를 확인하고 같은 규칙 안의 중복을 거절했다. 세 값을 모두 넣은 합성 정책은 통과했다. 미등록 문자열, 대문자, 정수, 중복의 각 대조군은 정책 지문을 확인한 뒤 거절됐다. 공급자별 모델 및 목적지 정규화와 여러 규칙에 걸친 중복까지는 이번 대조가 다루지 않았다. 전체 회귀는 종료 0과 `PASS` 기록 29행이었다. 원시 `build/nr25/n045-upload-classes-159e.log`의 SHA-256은 `3928116dcf876a6735a77c82c400b16acd9b7239efd7ef480468376c0567c31d`다.

## 같은 모델과 목적지에 걸친 중복 규칙 대조

같은 목적지 URL, 모델 이름, 업로드 종류의 세 값이 다른 규칙에서 반복되는 경우를 거절하도록 키트 감사에 추가했다. 같은 목적지·모델에 서로 다른 종류를 각각 설정하거나 모델 이름의 대소문자가 실제로 다르면 통과했다. 동일한 `prompt`를 중복한 합성 정책은 정책 SHA-256 확인과 함께 거절됐고 실행 파일 지문은 유지됐다. 목적지와 모델의 검사는 정확한 문자열로 진행했다. 공급자별 모델 이름 검증과 목적지 산출은 앱이 담당한다.

로컬 `main` 작업 사본의 전체 회귀는 종료 0과 `PASS` 기록 33행이다. 원시 `build/nr25/n045-cross-rule-uploads-b15b/test.log`의 SHA-256은 `8a280bb754946a9870ffce39c31428e7fd3f88d277c678766cfebe41acaf988b`이다.
