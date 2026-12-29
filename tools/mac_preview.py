"""Keep the original preview command while using the versioned package builder."""
import sys
from pathlib import Path
from package import package

if __name__ == "__main__":
    package(Path(sys.argv[1]).resolve(), preview=True)
