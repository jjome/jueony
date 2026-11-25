# N006 동일 단어의 중첩 부모 범위

기준 `057f5fc655fda69e46c8c6d5810e71896f7b26e9`. 기존 정규 N006 읽기 1700과 중첩 단어 교체는 별도 경로다. 후자는 승인 시 정확한 `NestedCellAddress`, 현재 문서 리비전, 업무/채팅과 원문을 재검사하고 기존 단일 Find/Replace 포트를 통해 한 편집을 수행한다. 이미 있는 기능을 재사용해 제품과 메뉴 등록은 바꾸지 않았다. 별도 편집 전 저장 사본 preflight는 현재 포트에 없으며 이번 회귀에서 추가하지 않았다.

두 바깥 부모 셀의 동일한 안쪽 행·열·문단에 같은 단어가 보이는 합성 문서를 작성한다. 회귀는 두 번째 부모에 대한 취소와 승인 후 첫째 부모로 이동한 경우의 거절, 두 번째 부모만의 정상 교체, 보호 셀 비노출과 표시 보존, HWP/HWPX의 사본 재열기와 원본 바이트 및 단일 Undo를 단언한다.

공식 준비 캐시 `2d33cc40da36477e`에서 일반 Windows GNU `cargo check --release --offline --locked -j 1 --manifest-path apps/editor-native/Cargo.toml --target x86_64-pc-windows-gnu --features native-isolated-desktop-tests,model-loopback-tests --tests` 통과. 로그 `build/rhwp-wrap/a042-ai/n006-distinct-parent-check.log`. 01 릴리스 suite와 다른 대형 링크를 병행하지 않는 조건으로 런타임 재검증은 대기한다. 링크 허용 후 같은 옵션에서 `cargo test --bin jueony-editor-native -- n006_equal_words_in_distinct_parents_keep_approval_bound_in_both_formats --test-threads=1 --nocapture`로 실행한다. 실계정·실자료는 사용하지 않았다.

## 메뉴 적용의 사본 사전 검사

기존 메뉴가 승인 객체를 소비하는 경로에서 같은 형식 격리 Jueony 사본을 생성한다. 사본에서도 원래 부모·행·열·문단과 바이트 범위가 같은 검색 결과만 사용한다. 대상이 제안 원문으로 정확히 바뀌고 다른 셀의 원문·교체 문자열 검색 위치가 유지되는지 검사한다. 사본을 저장·재열기 전후에 페이지 배치, 대상과 그 검색 위치를 대조한다. 원본 파일을 전후 검사하며, 성공 후에 실제 열린 문서를 기존 포트로 한 번 편집한다. 64자, 한 단계 중첩, 기존 업무·채팅 및 리비전 승인을 유지한다. 검색 결과가 잘린 경우는 안전하게 거절한다.

같은 부모 경계 회귀에서 승인된 사본의 저장 경로를 합성 파일로 선점해 실제 TargetExists를 주입하는 분기를 추가했다. 열린 문서의 바이트·리비전·Undo와 원본 보존을 단언한다. 위의 오프라인 Windows GNU cargo check를 사본 사전 검사 추가 후 다시 실행해 종료 코드 0을 확인했다. 로그는 build/rhwp-wrap/a042-ai/n006-preflight-check.log다. 대형 링크 제한에 따라 새 런타임 검사와 Win32 메뉴 재실행은 보류했다.

## 검색 상한과 사본 검사 비용

후속 변경은 다른 셀의 단어 검색 목록을 만드는 여섯 번의 검색과 그에 따른 has_more 거절을 제거했다. 기존 승인에서 원문을 찾는 최대 결과 수는 유지하며, 격리 사본에서는 동일 주소·바이트 범위의 검색 결과를 한 번 다시 얻는다. 교체 단어의 문서 전체 빈도는 검사하지 않는다. 공개 API는 추가하지 않았다.

도메인은 리비전·보호된 정확한 주소·원문 범위를 재검증한다. 래퍼는 그 주소의 문단에만 삭제/삽입을 요청하고 결과 문자열을 검사하며 오류 시 엔진 스냅샷을 복원한다. 성공의 일반적인 주소 밖 모델·리소스 해시 비교는 하지 않는다. 기존 사본 검증은 양쪽 저장 왕복의 페이지 배치와 정확한 대상 텍스트를 비교하며, 영속화 검사의 범위와 별개로 회귀가 같은 단어의 다른 부모 및 보호 셀을 확인한다. 오프라인 Windows GNU cargo check --tests 성공, 로그 build/rhwp-wrap/a042-ai/n006-preflight-bounded-check.log. 새 런타임 실행은 링크 제한으로 보류했다.
