#!/usr/bin/env bash
# Reference machine must have no audio input or output devices.
set -euo pipefail
cd "$(dirname "$0")/.."
cli=${JAVAWC_CLI:-target/debug/javawc-cli}
release=${JAVAWC_JAVA_VERSION:-25}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/input"
python3 - "$work/input/silence.wav" <<'PY'
import sys, wave
with wave.open(sys.argv[1], "wb") as f:
    f.setparams((1, 2, 8000, 0, "NONE", "not compressed"))
    f.writeframes(bytes(1600))
PY
printf 'not a waveform' >"$work/input/invalid.wav"
cp -r "$work/input" "$work/guest"
if (( $# == 0 )); then
    set -- SampledAudioProbe SampledPcmProbe SampledControlProbe SampledTargetsProbe SampledLawProbe SampledFloatProbe SampledChannelsProbe SampledResampleProbe MidiDataProbe MidiHeadlessProbe MidiPortsProbe MidiStreamProbe MidiSequencerProbe MidiWriteProbe MidiReadProbe MidiBankProbe
    if (( release >= 25 )); then set -- SoundClipProbe "$@"; fi
fi
for probe in "$@"; do
    javac -J-XX:-UsePerfData --release "$release" -Xlint:-options -d "$work/$probe" "tests/fixtures/$probe.java"
    jar cfe "$work/$probe.jar" "$probe" -C "$work/$probe" .
    (cd "$work/input" && java -XX:-UsePerfData -Djava.awt.headless=true -Djava.util.prefs.userRoot="$work/prefs" -jar "$work/$probe.jar") >"$work/expected"
    "$cli" run --java-version "$release" --allow-dir "$work/guest::." "$work/$probe.jar" >"$work/actual"
    diff -u "$work/expected" "$work/actual"
    if [[ $probe == MidiReadProbe ]]; then cmp "$work/input/test.mid" "$work/guest/test.mid"; fi
    if [[ $probe == SampledFloatProbe ]]; then cmp "$work/input/pcm.bin" "$work/guest/pcm.bin"; fi
    if [[ $probe == SampledLawProbe ]]; then
        for file in {ALAW,ULAW}-{false,true}.bin; do
            cmp "$work/input/$file" "$work/guest/$file"
        done
    fi
    echo "PASS $probe"
done
