# NR-22 R07 네이티브 자료·검색 경계

기준 `cb53826188bd14ac020b1745167634f6f68eedb8`, 공식 Windows 257패치 `ccf528d99a449241`. [원래 R07](../../features/16-architecture-and-validation.md#r07)과 [네이티브 마이그레이션 행](../../native-rust-migration.csv)을 제품 포트와 대조했다.

| 계약 | 현재 제품 구현 | 실제 근거와 범위 |
| --- | --- | --- |
| HWP/HWPX/TXT/MD | `TemporaryReferences::attach`가 명시 파일을 열고, 두 문서 형식은 엔진 색인을, UTF-8 TXT/MD는 `ReferenceIndex::attach_text`를 사용한다. 빈 입력이나 잘못된 파일은 기존 포트에서 검사한다. | 양형식의 정확 문단·셀과 MD 명시 선택은 이번에 재실행했다. TXT·MD 혼합 최신/구본·선택 범위는 기존 [코퍼스 실행](nr-22-r07-reference-source.md)과 저장소의 `native_rag_corpus` 입력으로 대조했다. 최신 키트에서 TXT UI는 재실행하지 않았다. |
| 명시 선택, 범위·한도 | `reference_source`는 전달받은 업무 프로필을 사용한다. `ReferenceIndex`와 `ReferenceTransferReview`가 선택한 범위와 결과·첨부 한도, 중복·빈 승인 및 승인 크기를 검사한다. | 양형식 명시 선택 및 빈·중복·한도 초과의 정확 라이브러리 표적을 재실행해 통과했다. |
| 임시 수명 | `TemporaryReferences::remove`/ `close`가 색인과 승인 출처를 무효화한다. 정규 승인 호출의 `review_temporary`는 별도 확인 전후 업무 개정을 다시 읽는다. | 첨부 제거·채팅 종료 뒤 무효화 표적을 재실행해 통과했다. 이 결과는 임시 색인의 수명이며 재시작 후 영구 캐시 복원을 의미하지 않는다. |
| 열린 미저장 자료 우선 | `OpenReferenceSnapshot`과 `OpenReferencePair`가 열린 탭 메모리를 사용한다. 닫힌 저장본 별도 디스크 포트와 업무·쪽·파일 소유권을 대조한다. | 35차 EXE에서 같은 업무의 열린 두 미저장 탭과 닫힌 저장본 한 건의 선택·전송 원문, 탭/원본 변경 시 거절을 다시 실행해 통과했다. [지원 조합](nr-22-r07-two-dirty-one-saved.md)은 한 연결 폴더의 HWP/HWPX다. |
| 다른 업무 차단과 최신 자료 | `reference_approval`이 활성 업무·개정 및 원본 핸들·SHA를 재검증한다. `WorkspaceStore::relink_folder`는 선택 개정과 활성 업무를 확인하고 같은 폴더 ID를 보존한다. Excel 승인은 발급 개정에 바인딩한다. | 35차 EXE의 재연결·오래된 인용 거절과 33차 EXE의 C2 업무 왕복 거절을 재실행했다. [35차](nr-26-batch35-windows-plan.md)의 Excel C2 → 예산 셀 → 명명 이력도 양형식 통과했다. Word/PDF의 유사 승인 보강은 36차 검증 항목이다. |

**구현 판정.** 원래 R07의 네이티브 기본 범위와 위에서 입증한 미저장 우선 조합은 구현돼 있다. 여러 형식이나 폴더를 가로지르는 미저장 자료의 일반 합성은 별도 지원 범위다. 코드상 두 미저장+닫힌 자료 특수 분기는 HWP/HWPX와 최대 세 경로를 요구하며 미저장 비활성 탭이 둘 이상이면 해당 분기를 사용하지 않는다. 이 범위를 일반 보장으로 판정하지 않는다.

**검증 판정.** 지문을 확인한 기존 EXE에서 7개 정확 표적이 모두 통과했다. 35차 최종 `83396f2f`의 대상 자료·선택·재연결 소스와 33차 최종 `095eefb4`의 대상 임시 자료·인용·Excel 소스는 이번 기준과 해당 경로에서 일치했다. 새 링크나 전체 앱 빌드는 없었다. 실제 운영 모델의 응답 품질, 설치본에서의 TXT UI 및 지원 범위 밖 미저장 조합은 이번 검증에 포함하지 않는다.

검증 기록은 `build/rhwp-wrap/r07-audit-cb538261/run.ps1`, `run.log`와 `limits.log`다. EXE SHA-256은 35차 `e07b5a6c33280b18267e8670c211a9120e6be6d17c597a74b0b99aa6ba2e9cf0`, 33차 `962efb8ca210d90fdb9058abb2633b7f4fd9060f716cd290f7e5748f305e46b8`이다. 원시 로그 SHA-256은 각각 `0cfff3ac63d3af6ce06605a1d36c5e8474383a9744028a3039690c65d94f7165`, `a61756a14fd9e98f5054cd910279ab19bc37abd7b1de2f080f92509a578872d0`다. 표적마다 새 합성 프로필과 `--exact --test-threads=1 --nocapture`를 사용했다. 격리 앱 실행에는 `--include-ignored`를 추가했다.
