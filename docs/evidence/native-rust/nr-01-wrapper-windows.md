# NR-01 Windows 네이티브 래퍼 검증

2026-11-23 · Windows x64 GNU · Rust/Cargo 1.93.1 · 개발 빌드

소스 `1a76570e833917d15817415a53c09ad61ab3203f`에 `main`의 패치 253개를 준비했다. 준비 입력은 `1bf746d86ab660f6`, 준비 manifest SHA-256은 `817cd1afbe95a30a4190b9587476966120e989e0e82e358b43140f3ef3766bbe`, 래퍼 Cargo.lock SHA-256은 `de92b107bd00bc0a5a4ec11fcf58cf6434e7f84bcff3fe8bbc8632a88dcd5deb`이다. Cargo 메타데이터에서 rhwp 0.8.7과 `svg2pdf`가 준비한 소스 경로에서 해석되는 것을 확인했다. 첫 GNU 링커 실패는 설치된 Rust GNU 라이브러리의 `libgcc` 경로를 LLVM-MinGW에 전달해 해결했다.

```powershell
pwsh -NoProfile -File scripts/Build-RhwpWrap.ps1 -Action Test -Offline
```

래퍼만 호출하는 Windows 테스트 7개가 통과했다. 테스트 로그는 로컬 `build/rhwp-wrap/test-checkpoints.log`에 있고 SHA-256은 `471eb6d28a4c98845c4ad6571815675f058e41de211e48d4c605a49314e5936f`이다.

- 빈 A4의 본문 범위를 편집한 뒤 HWP·HWPX를 각각 인코딩하고 다시 열었다.
- 기본 표와 표의 페이지 배치가 두 형식의 재열기 뒤 보존됐다.
- 손상·보호·미지원 바이트를 구별하고, 거절한 범위 편집에서 원문이 보존됐다.
- 체크포인트에서 서식·조판을 복구했다. 다른 문서의 토큰, 폐기한 토큰은 거절했다. 체크포인트 수 한도에서도 원자적 편집에 필요한 엔진 예약 공간이 유지됐다.

래퍼가 내보내는 텍스트·표의 페이지 기하는 첫 미리보기 범위다. 글리프 정밀 배치와 특수 영역은 후속 작업에서 검증한다. [래퍼 계약](../../../engine/rhwp-wrap/.dosa/lib.md) · [작업표](../../native-rust-progress.md#nr-01)
