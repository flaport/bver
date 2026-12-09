import sys

from bver_cli._bver import cli as _cli


def main():
    sys.exit(_cli(sys.argv))
