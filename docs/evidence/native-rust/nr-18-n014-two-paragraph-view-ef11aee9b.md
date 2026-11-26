# NR-18 N014 글상자 두 문단 읽기 전용 보기

기준 `ef11aee9b4ef714d78db809f8668ee5f72502f83`. 메뉴 1838은 현재 표시된 쪽에서 선택한 최상위 Rectangle 글상자의 평문 두 문단을 읽기 전용 Win32 EDIT에 표시한다. 기존 P/1522 마지막 문단에는 별도 보기 레코드가 계속 적용된다.

정확히 두 시각 줄에서 두 끝점의 x/y가 EDIT 표시 영역 안에 있어야 하고, 실제 캐럿 위치가 한쪽 끝점을 식별해야 한다. 접힌 범위는 양쪽 좌표가 같은 유효 캐럿으로 확인한다. 문단은 표시용 CRLF 한 개로 결합하며 CRLF 내부 및 UTF-16 surrogate 내부 위치를 버린다. 보기 저장소의 별도 파일 `text-box-two-paragraphs.json`에 기존 지문 및 원자 발행 계약을 사용한다. 동일 문서·탭·선택과 정확한 파일 지문이 다시 확인된 뒤에만 보기 상태가 기록된다. 문서 텍스트나 조판에는 쓰지 않는다.

```powershell
cargo test --offline -j 1 --release --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native -- window::window_tabs_test::window_table_caption_test::n014_reverse_selection_in_the_saved_second_text_box_paragraph --exact --nocapture --test-threads=1
```

오프라인 Windows 링크는 #16의 `8390895be8a2cb1ae6f4980a1035227191140029` 릴리스 receipt를 확인한 뒤 준비 엔진 `2d33cc40da36477e`의 캐시로 제한한다. 시험 스크립트와 로그는 `build/n014-cross-view/`에 있다.

최종 링크 시작 시 가용 메모리는 3,903,700 KiB였다. 격리 데스크톱의 표적 3건이 각각 1 통과, 0 실패, 종료 코드 0으로 완료됐다.

- `Directed-run.log`는 HWP/HWPX의 실제 메뉴 1838에서 읽기 전용 EDIT, 캐럿, UTF-16 정방향 `(1, 7)` 및 역방향 `(7, 1)`을 확인한다. 창 재생성 후 같은 방향, 취소, 이웃 개체와 다른 파일, 확인 중 탭 전환, 새 파일 지문, 원본 바이트 및 기존 P 범위를 검증했다.
- `Empty-run.log` 및 `Legacy-run.log`는 빈 마지막 문단과 단일 문단의 양형식 P 복원 회귀다.

표시 영역 밖이나 줄바꿈으로 셋 이상의 시각 줄이 된 끝점은 코드에서 거절한다. 이 조건은 별도의 HWND 표적으로 재현하지 않았다. 설치 환경의 복구 타이머와 다중 모니터는 시험하지 않았다.
