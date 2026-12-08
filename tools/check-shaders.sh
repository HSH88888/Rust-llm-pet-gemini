#!/usr/bin/env bash
# GLSL ES 3.00 셰이더를 진짜 컴파일러(glslang)로 검사한다.
#
# 왜 필요한가 — Adreno(Qualcomm)는 GLSL ES 3.00 의 암묵 형변환을 거부한다. 예전에
# `240.0` 이 `240`(정수 리터럴)로 찍혀 셰이더가 통째로 컴파일 실패, 화면이 검게 나온 적이 있다.
# `cargo test` 는 소수점·중괄호 같은 규칙만 보고, 실제 컴파일은 이 스크립트가 확인한다.
#
# 사용:
#   cargo test --release shaders_can_be_dumped_for_an_external_compiler   # 셰이더 파일로 내리기
#   tools/check-shaders.sh                                               # glslangValidator 로 검사
#
# glslangValidator 가 없으면 GLSLANG 환경변수로 경로를 준다.
set -eu
HERE=$(cd "$(dirname "$0")" && pwd)
DIR=${SHADER_DIR:-/workspace/scratch/shaders}
V=${GLSLANG:-$(command -v glslangValidator || true)}
[ -x "$V" ] || { echo "glslangValidator 를 찾지 못했습니다 (GLSLANG=/path/to/glslangValidator)" >&2; exit 2; }
[ -d "$DIR" ] || { echo "셰이더 덤프가 없습니다: $DIR — 먼저 테스트를 실행하세요" >&2; exit 2; }

fail=0
for f in main.vert main.frag depth.vert depth.frag sky.vert sky.frag; do
  printf '%-12s ' "$f"
  if "$V" "$DIR/$f" >/tmp/glslang.out 2>&1; then
    echo "OK"
  else
    echo "FAIL"
    cat /tmp/glslang.out
    fail=1
  fi
done
exit "$fail"
