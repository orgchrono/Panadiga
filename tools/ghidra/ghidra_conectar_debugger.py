# Ghidra Script: Panasonic DMR-EH55 Connect GDB Debugger (Backward-Compatibility Wrapper)
# @category Forensics.Panasonic
# @author Panadiga Engineering Team
import os
import sys

_here = os.path.dirname(os.path.abspath(__file__))
if _here not in sys.path:
    sys.path.insert(0, _here)

from ghidra_connect_debugger import print_connection_instructions


if __name__ == "__main__":
    print_connection_instructions()
