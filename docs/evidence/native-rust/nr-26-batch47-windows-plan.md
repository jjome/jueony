# NR-26 47차 Windows 검수 준비

기준 `e7a7b7ced`에 G038 `a8b6a856 50b8b321`을 순서대로 충돌 없이 적용했다. 준비 소스 `4f1dc687e691e53fab0280ec3b43b4d9651f020b`, 트리 `e317acd33b67e0d884dea038494e16dddddfa89c`, `build/nr26/batch47-preparation/product.tar` SHA-256 `f50ba6c363c07183927e4381e71dad290868f912dd53b65b340473f828b28c2b`. 메뉴 선언 바이트가 46차와 같다.

새 1×2 격자 `g038_native_flat_grid_style_order_{hwp,hwpx}`와 래퍼 `g038_flat_grid_style_order_roundtrips_{hwp,hwpx}`에 기존 단일 셀·미주 양형식을 더해 각각 여섯 표적을 준비했다. 실제 등록은 승인 링크 후 `--list`로 확인한다. 46차 결과·5da2d0b6 ZIP·안정 및 교정 시료를 포함한 3147개 경로를 보존 영수증에 넣었다.

PowerShell 구문 검사와 `git diff --check` 통과. 격자 정상·보호 양형식 시료 지문, G113 HWP 라틴 run 파일 증명 후보, 실행 슬롯 인계를 기다린다. 새 평문 사본 후보는 이번 입력에 없다. 타입·링크·런타임은 미실행이다.

## G113 HWP 파일 증명 추가

별도 `codex/jueony-nr26-batch47-expanded`에서 `f3f886d6d 641dc600d8bace6c73c8483dd779e1d3ea403a0e`만 추가했다. 고정 소스 `70dde698b5a8c98e695a6484374313761c6b457b`, 트리 `895207d9f96efa91b2e1dc8a8791a57a9e4a78c8`, `build/nr26/batch47-expanded/product.tar` SHA-256 `13a5cb22a8eb833e2227ac06737b848e4906d20b3f2753afcec38b7288a1d543`. 46차와 먼저 고정한 47차 입력을 포함한 3174개 경로를 별도 보존 목록에 기록했다.

`rhwp::body_fonts::hwp_proof::g113_hwp_single_latin_run_font_roundtrip_and_checkpoint_undo`를 기존 여섯 257 래퍼 후보에 추가했다. 실제 등록은 링크 후 확인한다. 양옆 참조, 허용 DocInfo raw, 원본, 저장·재열기와 Undo/Redo를 검증할 시험 전용 범위다. HWP 신규 선언 사용자 메뉴는 여전히 미연결이다. PowerShell 구문 및 `git diff --check` 통과. G038 입력·컴파일 슬롯 신호 대기 중이며 타입·링크·런타임은 미실행이다.
