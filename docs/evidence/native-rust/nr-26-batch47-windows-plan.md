# NR-26 47차 Windows 검수 준비

기준 `e7a7b7ced`에 G038 `a8b6a856 50b8b321`을 순서대로 충돌 없이 적용했다. 준비 소스 `4f1dc687e691e53fab0280ec3b43b4d9651f020b`, 트리 `e317acd33b67e0d884dea038494e16dddddfa89c`, `build/nr26/batch47-preparation/product.tar` SHA-256 `f50ba6c363c07183927e4381e71dad290868f912dd53b65b340473f828b28c2b`. 메뉴 선언 바이트가 46차와 같다.

새 1×2 격자 `g038_native_flat_grid_style_order_{hwp,hwpx}`와 래퍼 `g038_flat_grid_style_order_roundtrips_{hwp,hwpx}`에 기존 단일 셀·미주 양형식을 더해 각각 여섯 표적을 준비했다. 실제 등록은 승인 링크 후 `--list`로 확인한다. 46차 결과·5da2d0b6 ZIP·안정 및 교정 시료를 포함한 3147개 경로를 보존 영수증에 넣었다.

PowerShell 구문 검사와 `git diff --check` 통과. 격자 정상·보호 양형식 시료 지문, G113 HWP 라틴 run 파일 증명 후보, 실행 슬롯 인계를 기다린다. 새 평문 사본 후보는 이번 입력에 없다. 타입·링크·런타임은 미실행이다.
