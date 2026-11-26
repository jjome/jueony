# NR-05 B120 가운데 구역 쪽 나누기 경계 재현 준비

기준은 `027363e845ceb965328bae931298ebaabd658e34`이고 준비 엔진은 기존 256패치 `2d33cc40da36477e`다. 기존 B120 시험은 첫 구역의 본문을 나누고 같은 구역에서 뒤따르는 표 및 다음 구역의 PNG를 대조한다.

별도 합성 입력은 A4 세로 / Letter 가로 / A4 세로 세 구역으로 구성한다. 가운데 구역 본문 안에서 쪽을 나누면 새 쪽은 Letter 가로를 유지하고, 마지막 구역은 별도의 물리 쪽으로 한 칸 이동해야 한다. 앞 구역의 모든 쪽 머리말이 가운데 새 쪽에도 같은 주소에서 상속되고, 마지막 구역 꼬리말은 자신의 선언 주소를 유지해야 한다. HWP와 HWPX에서 라이브 배치와 동형식 재열기를 확인하도록 하고, 체크포인트로 이전 3쪽 배치를 되돌린다. 전체 적용 범위의 기본 합체와 홀짝 의존 렌더링은 이번 시료에서 제외했다.

준비 엔진을 연결한 Windows 작업트리의 표적 명령은 `cargo test --offline --manifest-path engine/rhwp-wrap/Cargo.toml break_in_middle_section_preserves_adjacent_story_owners_and_paper -- --test-threads=1 --nocapture`다. 고정 준비 매니페스트 및 잠금 파일을 확인하고 오프라인 캐시에서 래퍼 표적 하나를 실행했다.

첫 실행은 꼬리말 선언 컨트롤을 포함한 마지막 구역 문단에 일반 본문 캐럿을 조회해 `UnsupportedContent`를 받았다. `initial.log` SHA-256은 `a1f2adbf0696171991fc5d2af1b1f96e786ad878df11e11d58c05820a9a6ba14`다. 마지막 쪽 경계는 해당 물리 쪽의 `sectionIndex`로 확인하고 앞뒤 페이지 투영 및 머리말·꼬리말 선언 주소도 별도로 비교했다.

수정한 표적 1개가 통과했다. HWP/HWPX 모두 라이브·동형식 재열기와 체크포인트 원복을 확인했다. 제품 결함은 재현되지 않았다. 합성 입력만 사용했으며 기존 코퍼스와 실제 앱은 실행하지 않았다. `build/nr05-b120-boundary/wrapper.log` SHA-256은 `c78da0a2be9dea45f0787d6ea6be2541b9b668771cb9dc64ab4d0487ab6f4234`다.
