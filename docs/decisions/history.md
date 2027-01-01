# 완료 단계 이력

> 역할: 2026-12-27 `STATUS.md`에 기록된 완료 작업 단계와 과거 상태를 보존하는 이력 문서
> 기준 버전: v0.1.0 (상태 스냅샷 2026-12-27)
> 연관 문서: [decisions README](README.md), [status](../status.md), [architecture](../architecture.md)

이 문서는 현재 구현 규범이 아니라 완료 이력이다. 현행 규칙은 [docs/index.md](../index.md)의 정본 문서를 참조한다.

## 1. 완료된 작업 (2026-12-27 스냅샷)

| 단계 | 내용 | 진단/핵심 |
|---|---|---|
| 1단계 | Span 무효화 정적 검사(로컬 백킹 뮤테이션·`c_str` 탈출·`inout` 전달) | `E0445`/`E0418` |
| 2단계 | `inout` 앨리어싱(필드 경로 단위) | `E0446` |
| 3단계 | `dyn I` 스코프 이탈 차단 | `E0447` |
| 4단계 | 스레드 소유권 가드 + `arena.claim()`, `RingBufferF32` claim, `thread_id()`/`rt_trap()` | 디버그 trap |
| 5단계 | `match` 스크루티니 뮤테이션·평가 순서 정적 차단, 수치 가드(debug trap) | `E0448`/`E0449` |
| 6단계 | `@pas` 토큰 스캔 + `@pas_effect` 선언, 전역 쓰기 경고 | `E0450`/`W0451` |
| 7단계 | const 제네릭: 데이터 전용 struct + 함수(타입 혼합, 명시적 인수) | `E0452` |
| 플랫폼 | FPC 하한 3.2.2 선언, `-CfSSE42` x86_64 호스트 분기, CI 매트릭스(linux × FPC {3.2.2, 최신} + macos-13), 문서 표기 갱신 | — |
| 8단계 | const-generic struct **메서드**: const 튜플별 모노마이즈 + 본문 1회 검사·캐시, `mutating`/`@realtime` 지원 | `FnKey::MonoMethod` |
| 확장 | **교차 함수 전역 백킹 뮤테이션**: 함수별 직접 뮤테이션 전역 집합 → 호출 그래프 전이 폐쇄 → 호출 지점의 살아있는 전역 borrow와 겹치면 차단(`dyn`/함수 포인터는 보수적) | `E0445` 확장 |
| 사후 검증 | 새 prefix 설치 시나리오 실측: 설치본 `lib/` 탐색 정상(소스 `lib`을 숨기고도 설치본 유닛 컴파일됨). `pawift run main.sw`(디렉터리 없는 상대명) 패닉 버그 발견·수정(`resolve_entry` 정규화) | `bb08d79` |
| 배포 | GitHub `Seokju71/PawiftProject`에 푸시, CI 첫 실행 시작(결과 대기 중) | — |

## 2. 당시 상태 메모

- 2026-12-27 시점 테스트 158개 통과, 빌드 경고 0, Linux x86_64에서 FPC 3.2.2/3.2.4 계열 경고 0 확인.
- macOS Intel은 지원 선언 및 CI(`macos-13`) 정의만 있고 실기 검증 결과는 미확인(queued)이었다.
- 위 수치와 CI 대기 상태는 과거 스냅샷이며, 현재 상태는 [status.md](../status.md)에서 관리한다.
