# NR-15 G022 독립 본문 도형 속성 조사

기준 `0ea4457290a90c97f492ae1c6594e3fefe8bf67f`에서 본문 직속의 독립 사각형과 그룹을 조사했다. 래퍼의 `body_objects`는 독립 사각형을 `Shape`로 분류하며 본문 주소, 크기, 오프셋과 배치 메타데이터를 읽을 수 있다.

Win32에 연결되는 쪽 투영에서 사각형은 본문 직속에 지원되는 글상자가 있을 때에만 `PageTextBox`가 된다. 그룹의 자식은 개체 선택용 히트 영역에서 제외된다. 미리보기 개체 선택과 `P` 라우팅은 PNG·수식·글상자에 한정된다. 독립 사각형에 재사용할 선택 주소·속성 모달·편집 포트가 없으므로 제품 라우팅은 그대로 두었다.

## 검증

Windows GNU Rust 1.93.1과 준비 엔진 `51a97fdb577378f1`을 재사용했다. 래퍼 시험은 독립 사각형 및 그룹 주소를 글상자 읽기·편집에 전달하면 두 형식 모두 거절하고 인코딩 바이트를 유지하는지 확인한다. 기존 글상자 편집 뒤 같은 형식 재열기에서 독립 도형과 그룹 인벤토리도 유지됐다.

격리 Win32에서는 HWP/HWPX의 그룹 안 글상자를 실제 창 좌표로 클릭해 모달이 열리지 않고 포커스, 버전, Undo와 원본 바이트가 유지되는 것을 확인했다. 기존 직속 글상자의 선택·취소·포커스·원본과 PNG 크기·배치, 수식 정보 모달 회귀도 통과했다.

```powershell
$o = 'build/rhwp-wrap/nr15-shape-0ea'
& "$o/wrapper-tests.exe" --test-threads=1 --nocapture edits_only_the_addressed_text_box_in_both_formats
& "$o/harness.exe" --include-ignored --test-threads=1 --nocapture native_selected_textbox_modal native_equation_inspector native_selected_png_resize_modal native_selected_png_placement_modal
git diff --check
```

래퍼는 Windows GNU `cargo test --manifest-path engine/rhwp-wrap/Cargo.toml`의 같은 필터로, Win32는 준비 엔진과 격리 데스크톱 권한을 갖춘 Windows의 `cargo test --manifest-path apps/editor-native/Cargo.toml --features native-isolated-desktop-tests,model-loopback-tests --bin jueony-editor-native`에서 위 옵션과 필터를 넘겨 재현할 수 있다.

| 로그 | 결과 | SHA-256 |
| --- | --- | --- |
| `build/rhwp-wrap/nr15-shape-0ea/wrapper.log` | 1건 통과 | `aa323a93a6e238a6414ad45c22076eb34f8c851538f7e6eef4b393cd280985ee` |
| `build/rhwp-wrap/nr15-shape-0ea/win32.log` | 4건 통과 | `1d46ca31002ea31db1350d32ec848534022f545954684bbb2b8a978ca963af51` |

독립 사각형 자체의 실제 선택·모달·취소는 포트가 없어 미검증이다. 후속 구현에는 쪽 좌표와 직속 소유자를 연결하는 선택 포트 및 해당 타입의 속성 계약이 필요하다.
