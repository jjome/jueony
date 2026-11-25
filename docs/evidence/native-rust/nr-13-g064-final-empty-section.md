# NR-13 A027·G064 · 마지막 빈 구역 삭제

기준 `712b8287`. [A027 메뉴 검증](nr-13-a027-empty-section.md)과 [G064 중간 구역 회귀](nr-13-g064-empty-section-recheck.md)에 이어, 같은 공개 포트에서 호환되는 마지막 빈 구역 한 가지를 추가했다. 기존 구역 나누기로 합성 시료를 만들었다. 구역 합치기는 기존 계약을 사용한다.

대상은 기존과 같이 기본 서식의 빈 문단 하나, 정확한 본문 캐럿, 재구축 가능한 원본, 리소스와 배경 보호 및 고정 엔진의 한 쪽 소유 검사를 모두 충족해야 한다. 마지막 구역은 유일한 이웃인 앞 구역과 정의가 일치해야 한다. 삭제 계획과 실행 응답의 캐럿을 앞 구역 마지막 문단의 문자 끝과 대조하고, 앱에는 UTF-8 바이트 위치를 반환한다. 첫 구역과 유일한 구역은 보호된다.

합성 HWP/HWPX에서 마지막 구역 삭제 뒤 캐럿, 구역·쪽 감소, 앞 구역 설정 및 두 쪽 투영, 동일 형식 새 사본 재열기, 원본 파일 바이트와 단일 Undo를 비교한다. 기존 중간 구역과 거절 표적도 실행한다. 메뉴 및 원본 엔진은 변경 범위 밖이다.

```powershell
cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml `
  --target x86_64-pc-windows-gnu --target-dir build/b178-vendor/wrapper-target `
  --test native_remove_empty_section -- --test-threads=1 --nocapture
```

기존 Windows GNU 256패치 `2d33cc40da36477e` 캐시를 사용했다. 준비 매니페스트 SHA-256은 `f7b313c66ec97ef58b208dbf281af11678a204301c2455f8d123234d16ae3539`다. 로그는 `build/g064-final-section/test.log`다. 실제 HWND와 외부 한글은 이번 표적에서 미실행이다.

Cargo가 표적 테스트 실행 파일을 링크한 뒤 일반 GUI 바이너리 링크는 메모리 가드에 걸렸다. 방금 생성된 표적 실행 파일을 직접 실행해 양형식 마지막 및 중간 구역 표적 2개 통과, 실패 0(5.11초)을 확인했다. 직접 실행 로그는 "build/g064-final-section/target-direct.log"이다.
