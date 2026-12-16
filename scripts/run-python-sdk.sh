#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
python_sdk_interpreter="${NEWSYSTEM_POS_PYTHON:-}"
if [[ -z "$python_sdk_interpreter" ]]; then
  for candidate in python3 python3.14 python3.13 python3.12 python3.11; do
    if command -v "$candidate" >/dev/null 2>&1 &&
        "$candidate" -c 'import sys; sys.exit(sys.version_info < (3, 11))'; then
      python_sdk_interpreter="$candidate"
      break
    fi
  done
fi
if [[ -z "$python_sdk_interpreter" ]] ||
    ! "$python_sdk_interpreter" -c 'import sys; sys.exit(sys.version_info < (3, 11))'; then
  echo "Install Python 3.11+ or set NEWSYSTEM_POS_PYTHON to that interpreter." >&2
  exit 2
fi
export PYTHONPATH="$ROOT_DIR/sdk/python/src"
export PYTHONDONTWRITEBYTECODE=1
cd "$ROOT_DIR"
exec "$python_sdk_interpreter" "$@"
