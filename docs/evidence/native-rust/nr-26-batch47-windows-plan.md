# NR-26 47차 Windows 검수 준비

기준 `e7a7b7ced`에 G038 `a8b6a856 50b8b321`을 순서대로 충돌 없이 적용했다. 준비 소스 `4f1dc687e691e53fab0280ec3b43b4d9651f020b`, 트리 `e317acd33b67e0d884dea038494e16dddddfa89c`, `build/nr26/batch47-preparation/product.tar` SHA-256 `f50ba6c363c07183927e4381e71dad290868f912dd53b65b340473f828b28c2b`. 메뉴 선언 바이트가 46차와 같다.

새 1×2 격자 `g038_native_flat_grid_style_order_{hwp,hwpx}`와 래퍼 `g038_flat_grid_style_order_roundtrips_{hwp,hwpx}`에 기존 단일 셀·미주 양형식을 더해 각각 여섯 표적을 준비했다. 실제 등록은 승인 링크 후 `--list`로 확인한다. 46차 결과·5da2d0b6 ZIP·안정 및 교정 시료를 포함한 3147개 경로를 보존 영수증에 넣었다.

PowerShell 구문 검사와 `git diff --check` 통과. 격자 정상·보호 양형식 시료 지문, G113 HWP 라틴 run 파일 증명 후보, 실행 슬롯 인계를 기다린다. 새 평문 사본 후보는 이번 입력에 없다. 타입·링크·런타임은 미실행이다.

## G113 HWP 파일 증명 추가

별도 `codex/jueony-nr26-batch47-expanded`에서 `f3f886d6d 641dc600d8bace6c73c8483dd779e1d3ea403a0e`만 추가했다. 고정 소스 `70dde698b5a8c98e695a6484374313761c6b457b`, 트리 `895207d9f96efa91b2e1dc8a8791a57a9e4a78c8`, `build/nr26/batch47-expanded/product.tar` SHA-256 `13a5cb22a8eb833e2227ac06737b848e4906d20b3f2753afcec38b7288a1d543`. 46차와 먼저 고정한 47차 입력을 포함한 3174개 경로를 별도 보존 목록에 기록했다.

`rhwp::body_fonts::hwp_proof::g113_hwp_single_latin_run_font_roundtrip_and_checkpoint_undo`를 기존 여섯 257 래퍼 후보에 추가했다. 실제 등록은 링크 후 확인한다. 양옆 참조, 허용 DocInfo raw, 원본, 저장·재열기와 Undo/Redo를 검증할 시험 전용 범위다. HWP 신규 선언 사용자 메뉴는 여전히 미연결이다. PowerShell 구문 및 `git diff --check` 통과. G038 입력·컴파일 슬롯 신호 대기 중이며 타입·링크·런타임은 미실행이다.

## 실제 고정 실행

`70dde698b5a8c98e695a6484374313761c6b457b`에서 `build/nr26/batch47-expanded/run-core-approved.ps1 -IsolatedSlotConfirmed`, 이어 `run-file.ps1`을 실행했다. 공식 257 Windows GNU 오프라인 일반·격리 타입, 단일 격리 앱 링크, 앱 드라이버 및 래퍼 빌드 모두 종료 0. 앱 **6/6**, 래퍼 **6/7**이다. G038 평면 1×2 격자, 단일 셀 및 미주의 HWP/HWPX가 앱과 래퍼 각각 6/6 통과했다.

`JUEONY_G038_GRID_FIXTURES`는 별도 읽기 전용 원본 폴더 `C:/Users/jjome/Documents/work/projects/jueony/jueony/build/nr26/preserved-g038-grid`로 지정했다. 단일 셀·미주는 기존 `JUEONY_G038_SYNTHETIC_FIXTURES` 사본을 유지했다. 새 격자 SHA-256은 정상 HWP `d7617b677e63e6a837da4c2d5eb638c8e5e5090b36aaf9e2d8ca5db91834579d`, HWPX `a2fd1153ccccb6b162a6f1d3cba987641e521cfbd7fb38718e2b5f18100de2ad`, 보호 HWP `00193a203e8cd6547f7f5a26cec1da62ecb1073c62bd3f7a43f8eda90291f589`, HWPX `eda52b2ad8f892890dddb268551e6506b6211a2ca638708aa53646821b220a2e`. 기존 결과·공식 ZIP 포함 3178개 지문은 두 실행 뒤 각각 차이 0, 읽기 전용 입력 24개도 차이 0이다.

G113 정확 `rhwp::body_fonts::hwp_proof::g113_hwp_single_latin_run_font_roundtrip_and_checkpoint_undo`는 종료 101. 양옆 old refs 및 새 run의 인메모리 ID를 확인한 뒤 HWP 사본을 저장·재열기했다. DocInfo 원시 스트림 비교는 통과했고 `body_fonts_hwp_proof.rs:333`의 Section0 원시 스트림 비교가 실패했다. 이후 재열린 참조와 Undo/Redo 단언은 이 실행에서 미확인이다. HWP 신규 선언 사용자 메뉴, 실제 한글 2024·실계정·장치·운영 설치는 미실행이다.

| build/nr26/batch47-expanded 파일 | SHA-256 |
| --- | --- |
| isolated-app-tests.exe | 26da2bf8e7b41883cef2d27c83f494e4d54f23e690aa74bacd8a4d6213eaf631 |
| optional-wrapper.exe | 5426a8fabee6472e7ea93d2bdebc6e68a1f35bf4aa2a99986675a5386d67460b |
| g113_hwp_single_latin_run_font_roundtrip_and_checkpoint_undo.log | 9d7c22dbc7c09814127827822138f4597dad33cf302a0fcab14a84a8ec123563 |
