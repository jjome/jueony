# G116 대표 글꼴 프리셋 동시 변경과 쓰기 실패

기준은 `837c95c2850e6506caef52c67934fed1a50001be`다. 준비 엔진 `51a97fdb577378f1`과 기존 오프라인 Cargo 캐시를 재사용했다. [G116 작업 정의](../../features/13-state-and-preferences.md#g116)의 일곱 언어 프리셋과 저장 실패를 검증했다. G113의 새 TTF 선언 저장 검증과 구분한다.

Windows의 동일 임시 프로필 디렉터리를 서로 다른 `ViewPreferencesStore` 인스턴스로 열었다. 본문은 `한A字あ📝 끝`이며, 빈 문서에서 만든 HWPX 헤더의 기존 선언 이름만 슬롯과 ID가 포함된 합성 이름으로 바꿨다. 실제 프로필과 설치 글꼴 목록을 읽거나 글꼴을 설치할 필요가 없다.

- 일곱 번째 슬롯에 같은 이름을 가진 두 ID를 제시하면 프리셋 전체의 해석을 `Unsupported`로 거절한다.
- 두 저장소에서 얻은 오래된 스냅샷으로 쓰면 `Conflict`다. Windows에서 대상 파일의 삭제 공유를 닫은 핸들과 읽기 전용 잠금 파일은 각각 공유 및 권한 오류를 재현한다. 두 실패 뒤 선행 저장자의 값이 바이트 단위로 일치하며, 장애를 해제하고 최신 스냅샷으로 다시 쓰면 다른 저장소에서도 새 값을 읽는다.
- 저장된 이름을 문서의 슬롯별 ID로 해석해 본문에 적용한다. 적용 전에 확보한 이전 문서 리비전으로 다시 편집하면 `StaleVersion`이다. HWP 및 HWPX 각각에서 Undo본과 Redo본을 직렬화하고 새 편집기 인스턴스에서 재열어 본문, 일곱 언어의 선언·참조, 선택 밖의 글꼴을 비교한다. 입력 문서와 프로필 파일의 저장 바이트도 비교한다.

Windows GNU Rust 1.93.1에서 다음 명령으로 3건을 통과했다. 신규 통합 회귀 1건과 기존 저장소 회귀 2건이다. `TEMP/TMP`는 `build/g116/profiles`로, Cargo 출력은 기존 격리 `build/rhwp-wrap/g113-target`으로 설정했다. 로그는 `build/g116/test.log`에 있다.

```powershell
cargo test --manifest-path apps/editor-native/Cargo.toml --offline --locked -j 3 --lib representative_fonts -- --nocapture
```

기존 동작이 검사 범위를 충족해 제품 로직 수정은 없었다.

두 저장소 인스턴스와 공개 문서 편집 포트를 사용했다. 실제 두 Win32 창, 열린 팝업 내에서의 캐럿만 이동하는 경우, ACL 변경, 독립 한글 재열기는 실행 범위 밖이다. 권한 실패는 격리 파일의 Windows 읽기 전용 속성으로 검증했다.
