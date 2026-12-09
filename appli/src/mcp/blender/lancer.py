"""Lance le serveur officiel de Blender depuis ses sources, sans rien construire. Écrit par Aria Atrium."""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent / "source" / "mcp"))

import blmcp

blmcp.main()
