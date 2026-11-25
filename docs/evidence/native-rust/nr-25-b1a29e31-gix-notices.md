# NR-25 Windows Gitoxide 배포 고지

기준 b1a29e311ecf29f61d0a6b0fee7ffbc1477efb60. 제품의 이력 어댑터는 gix 0.87.1의 기본 기능을 끄고 sha1을 켠다. 제품 Cargo.lock의 gix 및 gix-* 43개 레지스트리 아카이브의 SHA-256을 대조했다. 로컬 공식 Cargo 패키지 메타데이터에서 43개 모두 MIT OR Apache-2.0임을 확인했고, 캐시에 풀린 원문 LICENSE의 해시를 비교해 서로 다른 두 전문을 자산에 넣었다. 이 목록은 제품 잠금 파일에 있는 Gitoxide 계열 보수적 범위다. 실제 Windows 릴리스의 활성 전이 크레이트 전체나 기존 바이너리의 전체 라이선스 목록은 이 범위에서 확정하지 않았다. 독립 이력 어댑터의 로컬 Cargo 메타데이터에는 제품 잠금과 다른 bitflags 버전도 있어 전체 제품 그래프 증거로 사용하지 않았다.

패키지 생성과 검증은 Cargo.lock에 gix가 있을 때 NATIVE-GIX-NOTICES.md를 파일 인벤토리에 포함한다. 기존 키트 생성기와 설치기는 검증된 인벤토리로 이 파일을 전달한다.

기존 712b8287 키트를 업데이트된 검증기로 검증했다. 폐기 사본에는 현재 Cargo.lock을 넣고 테스트 매니페스트와 빌드 영수증의 잠금 해시를 갱신했다. 고지가 없으면 Package-NativeEditor.ps1 -VerifyDirectory가 인벤토리 불일치로 거절했다. 원문 고지와 해당 해시를 넣으면 New-NativeEditorOfflineKit.ps1과 Install-NativeEditorPortable.ps1이 통과했고, 설치된 고지의 SHA-256이 원본과 일치했다. 이 사본의 실행 파일은 구형 키트의 것이며 실행하지 않았다. 정규 릴리스 재빌드 및 원격 배포는 미실행이다.

로그 build/nr25/gix-b1a29e31/run.log. 합성 매니페스트 SHA-256 09aede3d37beb6100982e35a4d013aae85f10753de77692c6b3de489f99cabcd.
