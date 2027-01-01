# Stele i486 experiments against d7ec24d

The base build uses the merged R11 flags. Lean and fast share the experimental
Rust sources. Only the bundled target C compilation differs between those two.
All three are static 486 builds, with one engine, no executable packer and
gzip -9n for transport. The base gzip matched the merged artifact byte for byte.

| build | ELF bytes | gzip bytes | spare bytes on 1,474,560 |
|---|---:|---:|---:|
| base | 3255820 | 1472022 | 2538 |
| lean (-Os -fomit-frame-pointer -fno-pic) | 2862124 | 1331881 | 142679 |
| fast (-O1 -fomit-frame-pointer -fno-pic) | 3181612 | 1436969 | 37591 |

Changing only the C flags to -Oz -fomit-frame-pointer saved 114,582 gzip
bytes against base. On identical intermediate streaming sources, changing
from that to the lean flags took gzip from 1,363,808 to 1,329,767 bytes.
Row compression itself cost 6,256 bytes at the first of those settings.
The lean gzip SHA256 is 3182c4560d2012a1283c2355290615403f6d717e562787eac9ca9792f54a10ad.

## Where the work went

Fixed output previously negotiated scrollbars and then restored the requested
width. The layout probe counts three style passes on kitchen-sink before and
one after. QEMU i386 with -cpu 486 and -d in_asm,exec,nochain gave these
estimates by summing instructions in executed translation blocks. Both traces
resolved every block. These counts exclude kernel work and do not model cycles.

| command | base instructions | lean instructions |
|---|---:|---:|
| kitchen-sink text | 77,857,997 | 29,530,206 |
| basic PNG clipped to 480 | 161,814,306 | 59,727,224 |

The intermediate basic capture with bulk opaque copies used 98,002,735
instructions. Row compression brought that to 77,070,777. Borrowing the
canvas when possible and avoiding a second full image reduced it further.
The attestations PNG median peak RSS fell from 70,996 to 11,172 KiB.
Under RLIMIT_AS the base failed at every tested ceiling through 24 MiB,
while lean succeeded at 12 and failed at 10. The outputs matched byte for
byte without the cap. The cap probe only checks exit status.

## Timings and limits

The CSVs measure the actual 32-bit musl ELFs directly on a modern Linux x86
host. The memory fixture supplies cache sizing hints only. One warmup and
nine randomized pinned trials include startup and discard output. Use the
median of user + system for CPU. Wall times are noisy on this shared host.
The Xvfb run used five trials per fixture and tag. The CPU counter for typing
14 letters has 10 ms resolution. Initial, scrolled after resize and edited hashes
matched across all three builds for every fixture at each sampled state.

The images preview regressed from 82 to 94 ms with lean despite completed
presentation improving from 220 to 157 ms. Interactive peak RSS of 22–23 MiB
still exceeds 16 MiB. The Xvfb regression holds a resource open while the window
grows. The resized shell retains the overlapping page until reflow. Verify
transient behavior and low-memory X11 on hardware before promotion.

## Repeat from the repository root

Use the pinned builder in accept.sh for each tag and save the stripped
executables to price/ under a scratch copy of this directory. For fast
change only -Os to -O1 in the target C flags. For base use the original
checkout and flags. The comparison assumes Linux IA32 support, taskset,
Python 3, a C compiler, Xvfb, xdotool and xwd. Run each timing pass alone.

```sh
lab=$(mktemp -d)
cp tools/486-lab/* "$lab/"
mkdir "$lab/price" "$lab/proof" "$lab/profiles"
# Place the three builds at $lab/price/{base,lean,fast} before proceeding.
cc -O2 "$lab/run.c" -o "$lab/run"
bash "$lab/check-layout.sh" "$lab/price/lean"
python3 "$lab/sample.py" 0 base lean fast
python3 "$lab/sample.py" 9 base lean fast
python3 "$lab/summary.py" base-lean-fast
python3 "$lab/cap.py" base lean fast
xvfb-run -a python3 "$lab/gui.py" 5 base lean fast
```

Use the canonical `RUSTC` wrapper for the i486 release. It selects the scalar
Adler-32 checksum for PNGs. Early DX2 processors trap on the runtime CPU probe
even though QEMU's 486 accepts it. A1 checks the shipped code with `objdump`.
Start with a fresh target directory when the wrapper changes, since Cargo can
reuse artifacts from a previous wrapper.



## 2026-12-30 — 486 performance experiments (packet/486-lab)

Measured the merged R11 binary against fixed-grid layout, streaming PNG,
X11 damage updates and smaller target C code. The lean build saves 140,141
gzip bytes. See [samples and limitations](README.md).

## 2026-12-31 — DX2 PNG regression (#163)

The original PR binary died with SIGILL on the first headless PNG on the
86Box DX2/66, including a 232-byte local control. The release map identified
simd-adler32's std feature check. CI now rejects CPUID in the final ELF.
The i486 build uses scalar Adler-32. The compressed artifact falls from
1,331,881 to 1,328,812 bytes. Local acceptance passed with unchanged goldens.
