# NR-18 G116 대표 글꼴 설정 보호

기준 커밋은 `9d255e6e06766b96e3ba48f92356bef4ff174d3b`다. 이전 WebView의 이름 있는 목록과 다른 네이티브 범위에서, 한 프로필에 일곱 언어 슬롯의 대표 글꼴 한 세트를 지원한다. 편집 메뉴의 언어별 본문 글꼴 팝업에 저장과 적용이 있다. 저장은 일곱 슬롯이 균일한 한 문단의 선택을 사용한다. 적용은 기존 본문 글꼴 팝업을 열 수 있는 범위에서 현재 문서의 선언으로 일곱 슬롯을 한 번에 해석한다. 저장과 적용에는 선언 이름의 정확한 일치가 필요하며, 같은 슬롯에서 같은 이름이 여러 선언을 가리키거나 이름이 없으면 거절한다. 시스템 폰트 설치, 선언 추가, 셀과 여러 문단, 레거시 이름 있는 목록 가져오기는 이 범위 밖이다.

프로필 보기 설정의 `representative-fonts.json` 스키마 1은 문서별 선언 번호 대신 이름을 저장한다. 팝업에서 설정을 읽은 후 다른 창이 저장하면 오래된 변경을 거절한다. 적용도 사용자가 팝업을 연 때의 스냅샷과 명령 직전의 스냅샷이 같을 때 진행한다. 쓰기는 전용 잠금, 스냅샷 비교, 동기화된 같은 디렉터리 임시 파일과 원자적 교체를 사용한다. 손상·크기 제한 초과·구형 번호 0·미래 번호는 거절하고 기존 바이트를 보존한다. 설정 실패 후 선택을 유지하므로 저장소 문제가 해소되면 같은 선택으로 재시도할 수 있다. 최근 목록이나 새 문서 기본값은 대표 글꼴 저장·적용에서 사용하지 않는다.

Windows GNU Rust 1.93.1에서 잠금 오프라인 Cargo와 작업 트리의 독립 빌드 출력·합성 TEMP를 사용했다. 고정 기준에서 준비 패치 목록의 변경은 없으며 이미 적용된 추가 페이지 캐시 패치의 역적용 검사도 성공했다.

```powershell
cargo test --offline --locked --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target-dir build/rhwp-wrap/target-r14 --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests --lib --bin jueony-editor-native representative_fonts
```

저장소 2건과 격리 Win32 1건이 통과했다. 저장소 검사는 합성 선언의 일곱 슬롯, 누락·중복 이름, 두 저장소 인스턴스의 stale save, Windows 공유 거부로 인한 교체 실패와 같은 입력 재시도, 별도 프로필, 구형·미래·손상·크기 초과 스냅샷 바이트 보존을 확인했다. Win32는 실제 팝업에서 선택의 글꼴을 저장한 다음 HWP와 HWPX 양쪽에서 팝업이 열린 동안의 설정 변경과 현재 문서에서 지원되지 않는 이름을 거절했다. 그동안 선택, 문서 리비전, 바뀐 설정 및 입력 파일 바이트를 보존했다. 유효 설정으로 재시도한 뒤 Undo/Redo 키를 실행하고 별도 출력 파일을 다시 열어 일곱 선언과 범위 밖의 원래 선언을 확인했다.

동일 Cargo 옵션에서 `--bin jueony-editor-native font_menu` 2건과 `--bin jueony-editor-native new_document_defaults` 1건이 통과했다. 로그는 작업 트리의 `build/rhwp-wrap/nr18-g116-representative_fonts.log`, `build/rhwp-wrap/nr18-g116-font_menu.log`, `build/rhwp-wrap/nr18-g116-new_document_defaults.log`에 있다. 실제 볼륨 quota 고갈과 한글 2024 화면 비교는 미실행이다. 저장 실패는 공유 거부로, 입력 한도는 크기 제한을 초과한 합성 파일로 검증했다. 실제 사용자 프로필에 접근하지 않았다.
