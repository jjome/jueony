# NR-10 본문 찾기 입력 검증

2026-11-23 · Windows x64 GNU · 고정 rhwp 엔진

검색에 사용할 일반 본문을 구역 순서와 원래 문단 번호로 순회한다. 빈 일반 본문을 포함하고 표 컨트롤 문단과 셀을 건너뛴다. HWP·HWPX 재열기, 두 구역, 한글·이모지와 검색 결과 바이트 범위의 본문 대응을 확인했다. 래퍼 단위 7개와 통합 1개가 통과했다. 창의 찾기·바꾸기, 표 검색은 후속 작업이다. [본문 순회 통합 검사](../../../engine/rhwp-wrap/tests/editable_body.rs)

`build/rhwp-wrap/editable-body-qa`의 `integration.log` SHA-256은 `0b03925030fb69cf45aec9ead9690c04788f25a7f0a07f2d585d884b0614bb43`이고 `unit.log` SHA-256은 `7c404963a2cf31b5bd1e11d421ef8bd7d37e12ba509a733730a24106e3368c17`다.

본문 여러 범위의 일괄 교체는 원래 바이트 위치를 기준으로 처리하고 실제 변경 건수를 반환한다. 겹치는 범위나 표 문단 범위를 사전에 거절한다. 이후 범위의 편집을 강제로 실패시켜 앞 변경을 되돌리고 HWP·HWPX 원래 바이트가 유지됨을 확인했다. 실제 두 형식 재열기를 포함한 단위 검사 8개와 통합 검사 2개가 통과했다. `build/rhwp-wrap/body-replacements-qa`의 `unit.log` SHA-256은 `64485ff79212f9fba02534005c73232b92045c38d0c062e3f2e1dccaeff93ac4`이고 `integration.log` SHA-256은 `dfa34baf95e7c2a38b39340360a9e51961009dadd618d534e0d14eb3d4cce098`다. [본문 일괄 교체 통합 검사](../../../engine/rhwp-wrap/tests/body_replacements.rs)

앱의 일반 본문 찾기에서 오래된 버전과 빈 검색어를 거절하고, 검색 결과 상한을 알린다. Windows 라이브러리 상한 검사와 HWP·HWPX 재열기 통합 검사에서 한글과 이모지의 비중첩 UTF-8 범위 순서를 확인했다. 로그는 `build/rhwp-wrap/test-editor-native-integration.log`다. [앱 본문 찾기 통합 검사](../../../apps/editor-native/tests/native_body_search.rs)

앱의 모두 바꾸기에서 두 문단의 한글·이모지 범위를 한 변경으로 교체하고, 단일 Undo와 Redo로 되돌리고 다시 적용했다. 오래된 버전과 줄바꿈 삽입을 거절하고, 같은 검색어·교체어와 불일치에서 버전이 유지되는 것도 확인했다. 두 형식 저장·재열기를 포함한 Windows 통합 검사 2개가 통과했다. `build/rhwp-wrap/test-editor-body-replacement.log` SHA-256은 `e4a25999b732f9e25ca7621d46e1df80a8da3ee412378d72fb69a03952fba1bd`다.

`Ctrl+F`와 `Ctrl+H`를 Windows 찾기·바꾸기 창에 연결했다. Windows 바이너리 검사 59개가 통과했다. 실제 HWND에서 `한📝글`의 UTF-16 TSF 선택, 한 건·모두 바꾸기의 버전 변경, Esc 닫기와 다른 모달 중 문서 보존을 확인했다. 별도 검사에서는 역방향·순환 검색과 다음 쪽의 실제 검색 결과로 이동해 그 쪽에서 편집했다. 표와 중첩 영역은 일반 본문 검색 범위에서 제외한다. `build/rhwp-wrap/test-editor-find-workflow.log` SHA-256은 `c07c46d5d09d9b60bbe4ff3a7e839e912692e45d710fa6cbb19525c7eaf27142`다. [Win32 찾기 대화상자](../../../apps/editor-native/.dosa/find_dialog.md)
