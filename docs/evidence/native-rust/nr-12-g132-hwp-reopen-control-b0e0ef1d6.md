# G132 HWP 재열기 조판 대조군 및 원복

기준은 `b0e0ef1d6`이고, 동일한 256패치 준비 엔진 `2d33cc40da36477e`를 재사용했다. 기존 합성 불균등 중첩 표와 부모 캡션 파생본만 사용했다.

기준의 Windows 직접 포트에서 HWP·HWPX 무편집 새 파일 저장과 재열기 전체 페이지가 원본과 일치했다. HWP 병합·분할은 최초 적용과 Undo→Redo에서 같은 좌표를 냈지만, 재열기에서 뒤따르는 본문과 별도 이웃 표가 4 DIP 위로 이동했다. 중첩 셀 글자는 같은 위치에 남았다. HWPX의 같은 비교에서 이동은 없었다. 이 차이는 무편집 재저장의 일반 현상으로 재현되지 않았다. 기준 로그는 `build/nr12-g132-control/domain.log`에 있다.

래퍼는 한 쪽 HWP의 깊이 1 중첩 가로 병합·분할을 기존 원자 트랜잭션 안에서 같은 형식으로 직렬화하고, 재열기 쪽 투영을 대조한다. 쪽 수·내용 손실·투영 검사에 실패하면 커밋 전에 엔진 스냅샷으로 복구한다. 여러 쪽 HWP는 이 좁은 가드에서 사전 거절한다. HWPX 편집과 기존 구조·소유자·자원 지문 대조는 유지한다. 엔진 원본과 사용자 파일은 변경하지 않았다.

`build/nr12-g132-rollback/run.ps1`로 독립 Windows 직접 포트 표적을 한 작업씩 빌드했다. 2개가 통과했다. HWP는 캡션 유무별로 병합·분할 총 네 사례의 무편집 대조군, 거절 뒤 전체 페이지·같은 형식 인코딩·원본 파일 바이트, 빈 Undo/Redo를 확인했다. HWPX는 같은 두 시료의 병합·분할 직후와 Redo 및 재열기의 전체 페이지 일치, 불균등 셀 구조, 재병합 거절과 원본 보존을 확인했다. 결과는 `build/nr12-g132-rollback/domain.log`에 있다. Cargo 재현 타깃은 `cargo test --offline --locked -j 1 --target x86_64-pc-windows-gnu --manifest-path apps/editor-native/Cargo.toml --test native_nested_span_boundary -- --nocapture`다.

기존 G132 중 한 쪽 HWPX 가로 편집은 완료 범위다. HWP의 관찰된 조판 차이는 안전 거절로 처리하며, 같은 범위의 적용 성공은 미완료다.

메모리 회복 뒤 `build/nr12-g132-rollback/hwnd.ps1`로 격리 HWND 표적 `nested_horizontal_span_menus_round_trip_both_formats` 1개도 통과했다. HWP는 캡션 유무 두 조건에서 병합 명령의 현재 쪽·리비전·원본과 Undo 불변을 확인했다. HWP 분할 거절은 직접 포트에서 실행했다. HWPX는 두 조건에서 실제 메뉴 병합·분할과 재열기·Undo/Redo를 확인했다. 로그는 `build/nr12-g132-rollback/hwnd.log`에 있다. 설치본과 독립 한글 앱은 실행하지 않았다.
