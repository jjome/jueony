# NR-13 A027 · 빈 본문 구역 삭제 재검수

기준 `e462c2f5`. 현재 Jueony와 래퍼의 공개 포트는 정확한 빈 문단 캐럿과 호환되는 인접 구역을 요구한다. 중간 구역을 삭제하면 다음 구역 시작으로 이동하고, 마지막 구역을 삭제하면 앞 구역 마지막 문단의 UTF-8 끝으로 돌아간다. 래퍼는 예상 구역/쪽 수·이웃 모델·리소스를 대조하고 불일치 시 원복한다.

합성 HWP·HWPX의 중간과 마지막 빈 구역에서 디스크 원본, 같은 형식 새 파일 저장·재열기, 이웃 쪽 투영·용지, 기존 명시 쪽 나누기, 이동 캐럿과 단일 Undo를 확인한다. 내용이 있는 구역, 유일한 구역, 공백 한 글자, 다른 용지의 이웃, 다단·배경·머리말·책갈피 보호 사례를 거절한다. 중간 구역 Redo는 새 저장본 바이트와 비교한다.

재현 대상은 `cargo test --locked --offline --jobs 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --test native_remove_empty_section -- --test-threads=1 --nocapture`다. 실제 소형 Windows GNU 실행은 준비 256패치 `2d33cc40da36477e`와 오프라인 의존 산출물을 재사용했다. 원시 로그는 `build/nr13-a027-a028/a027.log`다. 정규 HWND, 외부 한글, 실제 공급자와 전체 앱 링크는 미실행이다.

최종 결과는 Windows 표적 2개 통과, 실패 0이다. 제품 코드 변경은 필요하지 않았다.
