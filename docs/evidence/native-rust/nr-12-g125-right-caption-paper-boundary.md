# NR-12 G125 오른쪽 표 캡션과 종이 경계

기준 `bce64234814c2c6d2bb094d7b1fc86dfa8feaa89`. 기존 표 셀 감사에 오른쪽 표 캡션의 별도 결과를 연결한다. 본문 렌더 분기와 캡션 태그, 구역·문단·컨트롤에 해당하는 표, 모델 원문과 캡션 문자 컨텍스트가 일치해야 한다. 같은 쪽의 전체 일반 표 격자, 쪽 절단 조각 없음, 검증 가능한 한 문단·한 가시 런을 요구한다. 머리말·꼬리말·바탕쪽·글상자·중첩 표 경로는 제외한다. 가시 런 시작점은 종이 안이고 오른쪽 끝만 종이 밖에 있을 때 보고한다.

GUI는 기존 감사에서 캡션 시작점을 화면에 드러내기만 한다. 열려 있던 감사의 편집기, 개정, 쪽 및 파일 바인딩과 다시 투영한 결과가 그대로여야 한다. CLI 감사의 `right_table_caption_issues`는 주소와 좌표를 내보내며 캡션 문자열은 넣지 않는다.

합성 시료는 저장소의 object-stories HWPX 사본에서 캡션을 1문단으로 만들고 오른쪽 간격을 850 또는 3,500 HWPUNIT으로 지정한다. 기존 정규 CLI로 양형식의 PDF 좌표를 독립 측정했다. 종이 오른쪽은 595.28pt다. 간격 850에서 마지막 단어 끝 584.15pt까지 읽혔고 3,500에서 첫 단어는 X 542.41–579.58pt에 남았으며 넘어간 뒷단어는 PDF 텍스트 추출에서 제외됐다. 네 소스의 해시는 전후 동일했다. 이 측정은 새 감사 기능 실행과 구별된다.

## 재현

Windows GNU Rust 1.93.1, 준비 엔진 `2d33cc40da36477e` (256패치), 오프라인 캐시와 폐기용 프로필을 사용한다. 지정 릴리스 영수증이 생긴 뒤 빌드를 시작했다.

```powershell
$target = 'x86_64-pc-windows-gnu'
$common = @('--release','--locked','--offline','-j','1','--config','profile.release.opt-level=0',
    '--manifest-path','apps/editor-native/Cargo.toml','--target',$target,
    '--target-dir','build/rhwp-wrap/g125-caption/target','--features','native-isolated-desktop-tests')
cargo test @common --lib --no-run
$common[-1] = 'native-isolated-desktop-tests,model-loopback-tests'
cargo test @common --bin jueony-editor-native --bin jueony-doc --no-run
```

라이브러리 바이너리에는 `layout_audit::`, GUI에는 `native_g125_right_caption_menu_reveals_visible_start_without_edit`, CLI에는 `g125_cli_reports_right_caption_geometry_without_text`를 각각 `--test-threads=1 --nocapture`로 실행한다.

여러 문단·런이나 한 쪽에 완전히 나타나지 않는 캡션, 실제 사용 환경, 외부 모델과 한글 2024는 범위 밖이다.

## 확인 결과

독립 배치 감사 13건, 실제 격리 Win32 캡션 이동 및 일반 셀 이동 회귀 각 1건, CLI 감사 1건이 통과했다. 양형식에서 간격 850은 경고 0건이고 간격 3,500은 첫째 쪽 본문 문단 1의 표에 경고 1건이었다. 300% 표시에서 캡션 시작점으로 스크롤했고, 같은 바이트의 새 파일로 바인딩을 교체하면 경고 선택이 화면을 움직이지 않았다. 원본 바이트, 개정과 Undo를 대조했다. 쪽 나눔을 선언한 합성 표에는 캡션 경고가 없었다. 기존 병합·중첩·일반 셀 감사도 통과했다.

GUI 바이너리 SHA-256은 `141b1445fd391c05f208ee40abfa84822e79160a3537f8d65eefdc7426fd6a19`, CLI는 `adf0339661d9f040fb12f9299adf89c03ea2e05dc218e18ae8dc98df26c8263b`이다. 로그 디렉터리는 `build/rhwp-wrap/g125-caption`이다.

- `fixture-pdf-geometry.log` SHA-256 `7e4a0e9ce97f20286599f9fe5aa28333427c69c0bc2ed0a71fb2d8a6d8b6e685`
- `lib-run-final.log` SHA-256 `7dd3c15eae828de4169769a2fcbd33a4f79bdbeb2b128f9ace58f575b1ff70c8`
- `gui-cli-build-final.log` SHA-256 `6a387c123a06b79398fcd220f328b8e1e0d51afaba02fbe005a5afc5d476bee3`
- `native_g125_right_caption_menu_reveals_visible_start_without_edit.log` SHA-256 `daa58e1fbaabe0b168892b3bf8014f31eb45f155ca94a3311a3e42ddc403a751`
- `native_g125_audit_menu_follows_only_current_ordinary_cell.log` SHA-256 `3bac780b6e77494f847171a27a4c88c954f887df4163bfe551e1ef0179253ea9`
- `cli-run.log` SHA-256 `a282383079963dbafd940a150f670fd9f117cd02c810475b3593f6e1387e1905`

래퍼 표적 `same_address_caption_is_refused_in_header_footer_and_cut_cell_projections`도 통과했다. 양형식의 정상 본문 렌더 노드를 복제해 동일 캡션 태그를 가진 머리말·꼬리말 분기로 바꾸고, 별도 경우에서 같은 표의 셀 투영을 쪽 절단 조각으로 표시했다. 세 경우 모두 재사용 가능한 캡션 좌표가 없었다. 이 시험은 내부 렌더 투영을 재현한다.

래퍼 시험은 앱 표적에서 준비한 Windows GNU `librhwp.rlib`와 `png 0.18.1`, `serde 1.0.229`, `serde_json 1.0.151`, `sha2 0.11.0` RLIB를 재사용했다. `rustc --edition 2021 --test engine/rhwp-wrap/src/lib.rs --target x86_64-pc-windows-gnu`에 동일 LLVM-MinGW 링커, Windows 및 호스트 `release/deps` 검색 경로, 위 다섯 `--extern`을 사용했다. 래퍼 바이너리 SHA-256은 `4fc920f9cab2cd7c75d5e0d33531e60246f45f00f549070e4837fcd3c806694d`, `wrapper-run.log` SHA-256은 `1a2ce6ee9dd16529da6d9fdfb3faa0af92688ee41db0dde038279d6474f79167`이다.
