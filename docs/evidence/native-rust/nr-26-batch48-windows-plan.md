# NR-26 48차 Windows 검수 준비

기준 `e2b459cd6`에 B128 `6f5f27647 b7b086297 1104ce2c 910a80a2b`, G129 `e78b86f95`, N029 `bee1bdb95`, G038 증명 `e865899f6`를 순서대로 충돌 없이 적용했다. 준비 소스 `a29e8d1786cd951dd5ce2bb1dd3be5325dcd08da`, 아카이브 SHA-256 `cfb40a6ba6c56673b9fda26164d42110c62cf2845784f690150da4d288767f57`. 별도 확대 ref에서 시험 전용 G113 `07e831d51 70dde698b e1da813eb0cfacc9268483844017120bbc7b0a7b`만 추가했다. 최종 준비 소스 `351c059b266cbf092ea0dbdf3f8e11426ae8f558`, 트리 `2d2050fcec8c6f43c408ca58eff1087761e9cefb`, 아카이브 SHA-256 `f612f08049024a99c68ede9641dedc316f49c2d4c3d67748395fe2c9c9bcab6a`. 47차의 최초 raw 실패와 기존 키트·안정 시료·준비본을 포함한 3305개 경로를 보존 목록에 기록했다.

앱 후보 11건은 새 암호 없는 사본·기존 암호 변경과 보호 사본 양형식, N029 열 너비·A033·명명 이력, G038 기존 평면 격자 양형식이다. 암호 없는 사본은 보호 열기 창 버튼 123을 사용하고 주 메뉴 enum은 47차와 동일하다. 기본 라이브러리 1건, 기본 `--test native_docx_table_copy` 8건(새 `direct_bold_runs_reopen_without_changing_text_or_approval` 포함), 공식 257 래퍼 7건을 준비했다. 래퍼는 B128 두 쪽 표·책갈피 대조, G038 제품 미연결 중첩 증명과 평면 대조, G113 라틴 run의 `g113_hwp_single_latin_run_font_roundtrip_and_checkpoint_undo`다. G113은 36바이트 PARA_LINE_SEG의 지정 비트 한 개를 대조하며 HWP 사용자 메뉴는 범위 밖이다.

`build/nr26/batch48-expanded`의 PowerShell 실행기 구문 및 `git diff --check` 통과. #16 릴리스 종료와 슬롯 신호를 기다린다. 타입·링크·런타임 및 실제 EXE 등록 검사는 미실행이다.
