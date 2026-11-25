# A003 Agent 길이 변경과 저장 글자 모양

기준 87c71f8a34c4b402af26a86a91329b535f77951f. 공식 엔진 14adbbf83c779371의 패치 255개 해시가 일치했다. 합성 문단에 RTL과 일반·굵게/기울임 구간을 지정했다. 수정 전 HWP에서 굵게/기울임 구간 첫 글자부터 '앞한🧩'을 '나'로 줄이면 새 글자가 앞 구간의 일반 서식을 물려받았다.

Agent 제안은 선택 시작 직전의 글자와 선택의 저장 모양이 다르거나 조회로 동일함을 확인할 수 없고, 스칼라 또는 UTF-16 길이가 달라지면 ProtectedRange로 거절한다. 수동 편집 및 모델 메뉴 등록은 유지했다.

HWP·HWPX 각각에서 같은 구간 내부의 '한🧩'을 '나'로 축소하거나 '나🧪라'로 확장하는 실제 요청 조립·합성 응답·정규 승인·적용을 실행했다. 같은 형식 사본을 재열어 각 글자 모양, RTL 저장 문단 모양과 스타일 참조, 원본 바이트, 단일 Undo를 확인했다. 구간 시작에서 길이가 짧아지거나 길어지는 제안은 편집 승인 준비에서 거절했고 원본과 Undo를 유지했다. RTL에서는 일반 기하·스타일 조회가 지원되지 않아 저장된 문단 모양과 스타일 참조를 HWPX XML에서 대조했으며, HWP는 같은 형식으로 재열기한 뒤 HWPX로 내보내 방향을 확인했다.

가용 메모리 2GiB 미만에서는 새 링크를 보류했다. 최종 링크 직전 가용 메모리는 2,615,364 KiB였다. 기존 Windows 오프라인 캐시와 폐기 프로필에서 다음을 실행했다.

    cargo test --release --locked --offline --jobs 2 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --target-dir build/rhwp-wrap/native-six/cargo-target --test native_r10_context_boundary -- --nocapture --test-threads=1

R10 47건 통과, 실패 0건. 실행 로그 build/rhwp-wrap/a003-length/final.log SHA-256 c334a8e40ae8c95d09d2fe3558b9f820ab462365a092a33a497b647d2b28e349. 실제 외부 모델, 일반 릴리스 빌드, 전체 Cargo는 미실행이다.

## 8fd82535 통합 재검증

기준 8fd82535880dabefdc8143f2f60d16ae2f915993에 fa99434a의 A003 Agent 보호와 회귀를 이식했다. R10 shim의 기존 바탕쪽 삭제 메서드, 행·열 모델과 A035·A036 제품 메뉴 등록을 유지했다. 엔진 14adbbf83c779371의 255개 패치 SHA-256이 일치했다. 새 링크 전 가용 메모리는 3,522,528 KiB였다.

위 R10 명령과 동일한 Windows 오프라인 설정에서 cargo check --bin jueony-editor-native를 실행했다. R10 48건 통과, 실패 0건 및 일반 바이너리 체크 종료 코드 0. HWP·HWPX의 구간 내부 축소·확장, RTL·같은 형식 사본·단일 Undo와 시작 경계의 축소·확장 거절을 확인했다. A035·A036의 별도 메뉴 실행은 이 후보에서 재실행하지 않았다.

로그는 build/rhwp-wrap/a003-8fd82535에 있다. test.log SHA-256 7fbb0f73268717446f6ce64efd8e31ad524f728169d491a33a4bd8a1d6606db4.
