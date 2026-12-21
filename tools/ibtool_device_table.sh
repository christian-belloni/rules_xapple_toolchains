#!/bin/bash
# Records the storyboard canvas size Xcode's ibtool lays out for each device id.
#
# Usage: ibtool_device_table.sh <xctoolrunner-binary> <output.json>
#
# Must run on a Mac (it drives xcrun ibtool). The nibs are parsed by
# xctoolrunner, so the shell only has to drive Apple's compiler.
set -euo pipefail

tool="$1"
output="$2"

work=$(mktemp -d "${TMPDIR:-/tmp}/ibtool-devices.XXXXXX")
trap 'rm -rf "$work"' EXIT

# A view-only storyboard: the only view bounds in the compiled nib is the
# view controller's root view, which ibtool sizes to the device canvas.
cat > "$work/Probe.storyboard.in" <<'XML'
<?xml version="1.0" encoding="UTF-8"?>
<document type="com.apple.InterfaceBuilder3.CocoaTouch.Storyboard.XIB" version="3.0" toolsVersion="25098" targetRuntime="iOS.CocoaTouch" propertyAccessControl="none" useAutolayout="YES" launchScreen="YES" useTraitCollections="YES" useSafeAreas="YES" colorMatched="YES" initialViewController="vc-1">
    <device id="@DEVICE@" orientation="portrait" appearance="light"/>
    <scenes>
        <scene sceneID="s-1">
            <objects>
                <viewController id="vc-1" sceneMemberID="viewController">
                    <view key="view" contentMode="scaleToFill" id="v-1">
                        <rect key="frame" x="0.0" y="0.0" width="393" height="852"/>
                        <autoresizingMask key="autoresizingMask" widthSizable="YES" heightSizable="YES"/>
                        <viewLayoutGuide key="safeArea" id="g-1"/>
                    </view>
                </viewController>
                <placeholder placeholderIdentifier="IBFirstResponder" id="fr-1" sceneMemberID="firstResponder"/>
            </objects>
        </scene>
    </scenes>
</document>
XML

devices=(retina4_7 retina5_5 retina5_9 retina6_1 retina6_5 retina6_7 retina6_9 retina6_12)

probe() {
  local id="$1"
  local storyboard="$work/$id.storyboard"
  local out="$work/$id"
  sed "s/@DEVICE@/$id/" "$work/Probe.storyboard.in" > "$storyboard"
  mkdir -p "$out"
  xcrun ibtool \
    --compilation-directory "$out" \
    --errors --warnings --notices \
    --minimum-deployment-target 18.0 \
    --target-device iphone \
    --module Probe \
    "$storyboard" >/dev/null
  local nib
  nib=$(find "$out" -name '*-view-*.nib' | head -1)
  "$tool" --xapple-canvas-size "$nib"
}

entries=()
for id in "${devices[@]}"; do
  read -r width height < <(probe "$id")
  entries+=("$(printf '"%s": [%s, %s]' "$id" "$width" "$height")")
done
# Xcode's fallback canvas for ids it does not know.
read -r default_width default_height < <(probe unknown_device)

joined=""
for entry in "${entries[@]}"; do
  if [ -n "$joined" ]; then
    joined+=$',\n'
  fi
  joined+="    $entry"
done

mkdir -p "$(dirname "$output")"
{
  echo '{'
  echo '  "comment": "Storyboard canvas sizes in points (portrait), generated from Xcode ibtool by //tools:package_sdks.",'
  echo '  "devices": {'
  printf '%b\n' "$joined"
  echo '  },'
  printf '  "default": [%s, %s]\n' "$default_width" "$default_height"
  echo '}'
} > "$output"
echo "recorded $output" >&2
