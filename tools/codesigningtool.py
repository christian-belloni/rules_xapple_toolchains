"""Code signing placeholder.

Signing is intentionally not performed yet. This tool accepts the arguments
rules_apple passes to its codesigning tool and exits successfully so that the
rest of the bundling pipeline can be exercised.
"""

import sys


def main(argv):
    # rules_apple passes a long list of options (--codesign, --identity,
    # --entitlements, --directory_to_sign, ...). Nothing is validated here on
    # purpose: signing will be implemented in a separate step.
    if "--directory_to_sign" in argv:
        target = argv[argv.index("--directory_to_sign") + 1]
        print(
            "xapple: skipping code signing of %s (signing not implemented yet)" % target,
            file=sys.stderr,
        )
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
