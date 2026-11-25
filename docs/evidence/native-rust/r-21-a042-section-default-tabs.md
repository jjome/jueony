# A042 구역 기본 탭 그리기 회귀

기준 15276f1222896905998329a23507923fd7d59c94. 기존 구역 기본 탭 포트와 합성 두 구역 fixture를 사용했다. 별도의 메뉴나 제품 소스 변경은 없다.

- HWP와 HWPX에서 구역 기본 간격 4000→6500 HWPUNIT 적용 후 탭을 포함한 그리기 런의 오른쪽 경계와 탭 직후 커서가 33.33 DIP 이동하는지 검사한다. 대상과 이웃의 문서 배치, 동일 형식 사본 저장·재열기, 원본 바이트, 한 Undo와 Redo를 비교한다.
- 명시 문단 탭 정지는 기본 간격 변경 및 같은 형식 사본 저장·재열기 이후에도 배치가 일치하는지 확인한다.
- 0과 허용 범위를 넘는 값, 잘못된 구역, 오래된 리비전, 책갈피가 있는 보호 문단의 거절을 각각 검사한다. 음수 문자열은 기존 Win32 경로에서 unsigned 파싱으로 거절하는 것을 소스에서 확인했다.

공식 엔진 2d33cc40da36477e의 패치 256개, 준비 소스 2,117개를 원본과 대조했다. 동일 Windows GNU 캐시에서 cargo test --release --locked --offline -j 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --test native_section_tabs -- --nocapture --test-threads=1 으로 실행한다. 로그는 build/rhwp-wrap/a041-a3f2de1a/a042-native-section-tabs.log에 있다.

Windows 릴리스 표적 4/4 통과. 초기 회귀는 한글과 탭이 별도의 그리기 런으로 분리된다고 가정해 실패했다. 실제 그리기 런의 오른쪽 경계와 별도의 탭 직후 커서 좌표로 검사 기준을 수정했다. 첫 링크는 가용 1,038,788 KiB에서 보류했고 최초 실행은 4,129,924 KiB, 최종 실행은 5,492,688 KiB에서 시작했다. Win32 모달 재실행과 전체 Cargo는 이 증거 범위에 포함되지 않는다.
