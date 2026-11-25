# NR-19 G127 모아보기 PDF 출력 여백

기준 `d65914531fb1d20dea7ba95c06dd57f797852eb8`, 브랜치 `codex/g127-margins-d6591453`.

인쇄 미리보기에서 **2쪽씩** 또는 **4쪽씩**을 선택한 뒤 **여백 없음**, **여백 12.7 mm**, **여백 25.4 mm** 중 하나를 선택한다. 현재 선택의 버튼은 비활성화된다. 선택은 현재 미리보기 창에만 적용된다. **PDF 사본**은 저장 대화상자를 열 때의 용지, 방향, 여백과 모아보기 모드를 사용한다. 기존 16 DIP 슬롯 간격과 선택 쪽 순서를 유지한다.

`NUpLayout::with_outer_margin`은 용지 전체를 뷰포트에 맞춘 뒤 그 축척으로 안쪽 슬롯 영역을 계산한다. 화면과 PDF가 이 배치를 공유한다. 고정 버튼은 A4와 Letter의 세로·가로 모두에 유효한 세 값만 제공한다. 배치 함수는 음수, 비유한 값, 선택한 배치에서 슬롯이 남지 않는 값을 거절한다. 1쪽 보기의 렌더와 실제 인쇄 명령은 기존 경로를 사용한다.

## 재현

기존 G127의 합성 `letter-landscape.hwp`, `letter-landscape.hwpx` 및 두 문서에서 만든 `letter-landscape-hwp.pdf`, `letter-landscape-hwpx.pdf`를 빈 시험 디렉터리에 복사한다. `JUEONY_G127_OUTPUT`을 해당 절대 경로로 지정한다. PDF 재실행마다 새 디렉터리를 사용한다. Win32 시험은 별도 폐기용 프로필과 비활성 데스크톱에서 실행하며 `JUEONY_G127_PREVIEW_DIR` 없이 저장 수락·취소 경로를 실행한다.

```powershell
cargo check --locked --offline -j 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --target-dir build/g124/target --bin jueony-editor-native --tests --features native-isolated-desktop-tests,model-loopback-tests
# 같은 기능 플래그로 준비된 앱 시험 실행 파일 또는 소스 포함 경량 하네스
# --exact n_up::tests::outer_margin_preserves_paper_and_insets_both_grids
# g127_selected_margins_keep_paper_order_and_blank_slots --ignored --test-threads=1 --nocapture
# --exact print_preview::tests::owned_preview_navigates_a_real_two_page_pdf --ignored --test-threads=1 --nocapture
```

전체 앱 링크 대신 Windows GNU Rust 1.93.1에서 실제 미리보기·파일 대화상자·래스터·PDF 모듈을 포함한 별도 경량 실행 파일을 사용했다. 기본 PDF 바이트 비교에는 기준 커밋에서 추출한 `impose`를 함께 컴파일하고 두 구현에 동일한 무여백 좌표, 입력 PDF, 5→3→1 순서와 2쪽·4쪽 모드를 각각 전달했다. 합성 HWP와 HWPX 모두에서 바이트가 일치했다.

격리 Win32 시험에서 2쪽 보기의 Letter 가로와 12.7 mm를 선택하고 저장을 취소했다. 파일과 PDF 작업이 생기지 않았고 같은 설정의 4쪽 보기에서 실제 저장 대화상자를 수락해 Letter 가로 MediaBox 792×612pt의 새 사본을 만들었다.

- 작업트리 오프라인 앱·시험 타입 검사 통과. `build/g124/g127-margins-type.log` SHA-256 `645e25f314668519dd298438a9621ae7e7136f806146eb717c14406719fb1ac3`
- Win32 시험 1개 통과. `build/g124/g127-margins-ui-test.log` SHA-256 `11c883705d004623698544d4b029f3b2ae59664289de1468a719105444b792e8`
- 경량 기본 시험 17개와 양형식 PDF 매트릭스 1개 통과. 매트릭스의 8조합에서 Letter 가로 치수, 네 면의 흰 여백, 5→3→1 슬롯 순서, 마지막 빈 슬롯, 원본 바이트와 기존 대상 보존을 확인했다. `build/g124/g127-margins-tests.log` SHA-256 `c7bbbd32d46ac96181ba85e3e6131a4e8255c7ad4ab5c741d5db4089f43d6ee5`

전체 앱 링크, 실제 프린터 및 스풀러 시험은 미실행이다. 여백은 PDF와 미리보기의 2쪽·4쪽에 적용되는 네 면 공통값이며 면별 사용자 지정은 범위 밖이다.
