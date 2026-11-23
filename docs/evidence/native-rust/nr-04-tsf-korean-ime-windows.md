# NR-04 Windows TSF와 실제 두벌식 조합

2026-11-23 · Windows x64 GNU · Rust/Cargo 1.93.1 · 개발 빌드

TSF 텍스트 저장소와 실제 Windows 컨텍스트 검증 6개에서 UTF-16 대리쌍 경계, 잠금 재진입과 쓰기 잠금 대기, 같은 버전의 다른 문단 거절, 취소·동기화, 조합을 한 번의 편집 이력으로 반영하는 경로를 확인했다. 로컬 `build/rhwp-wrap/test-editor-tsf-isolated.log`의 SHA-256은 `2751fbf5a596b0ea5fdb5903763b52750957c040fa4516bf5e4f497aac821970`이다.

창과 연결한 Windows 실측에서 검수 창이 포그라운드인지 각 입력 전에 확인했다. 활성 키보드 프로필은 한국어 `0x0412`이었다. 두벌식 `G K S` 입력으로 TSF에서 한글을 조합하는 동안 본문은 빈 상태였다. Space로 조합을 끝내자 본문이 `한 `이 됐다. 확정 문자가 두 번 입력되지 않았다. `build/rhwp-wrap/korean-ime-smoke-desktop.log`의 SHA-256은 `5a303cd4468671e4520819635414af8afc8b81ac64e85a8ddc0c191bcb91593f`다.

이 결과는 본문의 실제 두벌식 한 음절 조합·확정 경로를 다룬다. 화면과 조합창의 위치, 넓은 범위 선택, 셀과 창 사이 포커스 변경, 복합 한글 문단 입력은 다음 검증 범위다. [TSF 계약](../../../apps/editor-native/.dosa/tsf.md) · [텍스트 저장소](../../../apps/editor-native/.dosa/text_store.md)
