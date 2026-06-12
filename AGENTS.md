# AGENTS.md — cell_rust 작업 규칙

Rust + Bevy 0.18 기반 3D 바다 진화 시뮬레이션. 셀(Cell)이 DNA 형질과
가변 토폴로지 신경망으로 살아가며 돌연변이로 진화한다. 자세한 설명은 [README.md](README.md).

## 빌드 / 실행
```bash
cargo build            # 타입 체크 + 빌드
cargo run              # 실행 (개발 빌드, 의존성은 최적화됨)
cargo run --release    # 최고 성능
```
- 변경 후에는 `cargo build`로 컴파일을 확인한다.
- 밸런스 상수는 대부분 [src/config.rs](src/config.rs)에 모여 있다.

## UI 규칙 (필수)
- **액션/조작 버튼은 글자 라벨이 아니라 간단한 아이콘(단일 글리프)으로** 만든다.
  작고 둥근 컬러 버튼 + 중앙 글리프 형태를 기본으로 한다.
- **모든 버튼·아이콘은 마우스 호버 시 안내 툴팁(설명)을 보여준다.** 아이콘만으로
  뜻이 모호할 수 있으므로 호버 안내는 생략하지 않는다.
- 패널/노드의 화면 위치·히트테스트는 `UiGlobalTransform` + `ComputedNode`로
  스크린 사각형을 구해 처리한다(`ui_node_rect`, `cursor_in_rect` 재사용).

## 코드 규칙
- 모듈은 책임별로 분리한다(`cell`/`dna`/`brain`/`physics`/`senses`/`behavior`/
  `food`/`ui`/`camera`/`environment`/`stats`/`spatial`).
- 시스템 실행 순서는 `SimSet`(Sense→Move→Life→Population→Ui)을 따른다.
- 신경망은 가변 토폴로지다 — 눈(입력 W1 컬럼)·섬모(출력 W2 블록)를 추가/삭제할 때
  반드시 가중치 행렬을 함께 수술해 `Vec` 크기 불변식을 유지한다.
