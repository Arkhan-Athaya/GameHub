"""Launch the full GameHub storefront with live marketplace synchronization."""
import subprocess
import sys
from setup import main

if __name__ == "__main__":
    try:
        raise SystemExit(main(full=True))
    except (OSError, RuntimeError, subprocess.CalledProcessError, ValueError) as exc:
        print(f"Setup GameHub Full: {exc}", file=sys.stderr)
        raise SystemExit(1)
    except KeyboardInterrupt:
        raise SystemExit(130)
