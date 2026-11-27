# NR-26 80차 Windows 동결본 검수

**판정 — 컴파일 차단, 실제 시험 0/12 실행.** 승인 코드 `640469b1abc48b0ca492eed1e5ae7d67d18f2572`, 동결 소스 `1ac52f3caa24d96bb74b2adebce1f7fc1adeb958`, 트리 `281d4f97880a84783dfb61f6487b198726ed167a`. 공식 rhwp 257 `ccf528d99a449241`, Windows GNU release, offline/locked/jobs 1, 79차 캐시의 독립 사본을 사용했다.

일반·격리 전체 타깃 타입 검사와 일반 파일, 일반 lib, 격리 앱 시험 빌드가 각각 종료 101이었다. 다섯 실행 모두 같은 `E0609` 세 건을 보고했다. `apps/editor-native/src/jueony.rs:884, :918, :945`에서 `plan.paragraph()`가 이미 `model::Paragraph`를 반환하지만 호출부가 `paragraph.paragraph`를 참조한다. 해당 타입의 필드는 `section`과 `index`다. 두 생성 위치에서 반환된 `Paragraph`를 직접 사용하고 재검사 위치에서 기존 비교 대상을 `Paragraph`로 직접 비교하는 것이 좁은 보정 후보다.

등록 목록을 생성하기 전에 컴파일이 멈췄다. 일반 표적 3개, 격리 표적 9개 모두 미실행이며 HWND·자식 프로세스도 시작하지 않았다. 79차 보존 자료 50개의 SHA-256은 전후 일치했다. 실행용 합성 시료는 열거나 변경하지 않았다. 원시 경로 `build/nr26/batch80`에 실행 명령, 종료 코드, 표준 출력 및 최초 오류를 보존했다.

| 증거 | SHA-256 |
| --- | --- |
| 소스 아카이브 | `d4bcdb9b3b2e6d8bee313fa09ccc86f47ce7e189d734a6adad6d893e5d077b05` |
| 격리 전체 타입 로그 | `0c4950f990765ee33e3ad03ed6e3fb6df0a6687b62d013b22dd4f1e684a391d2` |
| 일반 전체 타입 로그 | `b6ffb68600ae3bf627421ac9a5570a659e533065b18d739bdf0a2b8047443e66` |
| 일반 파일 빌드 stderr | `03a7e14de2ff6ab56501c42126db94dd7e3d15915eb48b02d2945cc459db3baf` |
| 일반 lib 빌드 stderr | `fef0749e3372651d7137ff8a722fe6837c3010dd113f33f5d03366653e602e3d` |
| 격리 앱 빌드 stderr | `a44e6365a73e033a44f5faa2c7542c64accacef5658ac98ca5a2ff90f1e3dc5` |
