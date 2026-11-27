# NR-26 83차 최초 동결본 검수

**컴파일 차단, 지정 시험 0/10 실행.** 승인 제품 `803e537f8b4a54e939ee94742ad9fc7e2c1ca633`, 동결 소스 `2af73fe7c94ca86f0abbc0740961fd97c2627e7a`, 트리 `3585d240f0caa8bb34aa5bf08ff13ec6d353ac22`. Windows GNU release offline/locked/jobs 1, 공식 rhwp 257 `ccf528d99a449241`, 80차 교정의 컴파일 캐시만 재사용했다.

일반·격리 전체 타입 검사가 각각 종료 101. 둘 다 `apps/editor-native/src/layout_audit.rs:1005`에서 `E0277`을 보고했다. 시험의 `other.owner.ancestors == left` 비교는 네이티브 projected owner step과 `rhwp_wrap` owner step을 비교한다. 같은 오류 확인 뒤 일반 lib·CLI·격리 앱 링크를 시작하지 않았다. 등록 및 실제 지정 시험은 미실행이다.

원시 경로 `build/nr26/batch83`. 소스 tar SHA-256 `1540c36205b80a80c67d61834f1943bf9202e3ffcb93d445511d820f4db48efe`, 최초 격리 타입 로그 `d61924522fa9f58eeda2fcdd35fcf739b94244a9d29d7348fe012b277048ef89`, 일반 타입 로그 `3895b62590fc03a08007f8ac3ce8892dca9d0231bf8d4ce2600419b1695a43cd`.

기대 경로를 네이티브 타입으로 변환한 교정 소스 `5ec9d0b34e156f95539a9725921497a7acd19c8c`로 다시 실행한다. 최초 검수 파일 17개는 `build/nr26/preserved-batch83-first-compile`에 지문 대조 후 보존했다.
