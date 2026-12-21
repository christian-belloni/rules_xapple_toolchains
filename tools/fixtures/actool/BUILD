package(default_visibility = ["//visibility:public"])

# Tracked catalog inputs. Recorded `expected/` outputs are produced on a Mac
# and are not checked in, so they are deliberately not part of these targets.
filegroup(
    name = "simple_image",
    srcs = ["simple/Simple.xcassets/Image.imageset/Image.png"],
)

filegroup(
    name = "simple_catalog",
    srcs = glob(["simple/**"]),
)
