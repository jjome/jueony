# NR-20 07c4afce 네 공급자 회귀

검증 소스는 07c4afce3e0069bf94016f0e77b69a11d48d1234다. 고정 엔진 캐시에 연결해 Windows GNU 1.93.1 rustc --test로 다시 빌드했다. 격리 데스크톱에서 네 공급자의 rewrite 통합 검사와 native_structured_errors_preserve_document_and_approved_chat을 --include-ignored --test-threads=1로 실행했다. 5개 통과, 0개 실패. 정상 응답, 도구 검토·취소·Undo 및 잘못된 구조 응답의 상태 보존을 확인했다.

로그 build/rhwp-wrap/nr20-07c4afce-providers.log, SHA-256 f47f28f5c5f33f3e899aaa1c7ff70178404a5b24b34c089b9b3877e43fb2e241. 실계정 키, 외부 호출, 배포 패키지와 전체 테스트는 이번 범위에서 제외했다.
