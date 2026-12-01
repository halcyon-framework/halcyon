# Inter Medium

Inter-Medium.ttf is the upright static Medium (500) instance of the adjacent InterVariable.ttf version 4.001, revision 9221beed3. The optical-size axis stays at its source default of 14. The source and derived face are under [SIL OFL 1.1](Inter-LICENSE.txt).

Run this procedure from the repository root with HarfBuzz 15.2.0 and Python 3. HarfBuzz instantiates the retained outlines and metrics. The second step updates the static face's name records and SFNT checksums while retaining copyright, license and character records.

```python
from hashlib import sha256
from pathlib import Path
from struct import pack, pack_into, unpack_from
from subprocess import check_call
from tempfile import TemporaryDirectory

directory = Path("assets/fonts/Inter")
source = directory / "InterVariable.ttf"
assert sha256(source.read_bytes()).hexdigest() == "4989b125924991b90d05b2d16e0e388c48f7d5bb8b30539bbf9c755278d0ccaf"
with TemporaryDirectory() as temp:
    intermediate = Path(temp) / "medium.ttf"
    check_call(["hb-subset", "--keep-everything", "--variations=wght=500,opsz=14",
                str(source), "-o", str(intermediate)])
    data = intermediate.read_bytes()

count, = unpack_from(">H", data, 4)
tables = {}
for index in range(count):
    tag, _, offset, size = unpack_from(">4sIII", data, 12 + 16 * index)
    tables[tag] = data[offset:offset + size]
assert b"fvar" not in tables and unpack_from(">H", tables[b"OS/2"], 4)[0] == 500
name = tables[b"name"]
fmt, count, start = unpack_from(">HHH", name)
assert fmt == 0
replacements = {
    1: "Inter", 2: "Medium", 3: "4.001;git-9221beed3;RSMS;Inter-Medium",
    4: "Inter Medium", 6: "Inter-Medium",
}
records, strings = bytearray(), bytearray()
for index in range(count):
    platform, encoding, language, name_id, size, offset = unpack_from(">6H", name, 6 + 12 * index)
    value = name[start + offset:start + offset + size]
    if name_id in replacements:
        codec = "utf-16-be" if platform in (0, 3) else "ascii"
        value = replacements[name_id].encode(codec)
    records += pack(">6H", platform, encoding, language, name_id, len(value), len(strings))
    strings += value
tables[b"name"] = pack(">HHH", 0, count, 6 + len(records)) + records + strings
tables[b"head"] = tables[b"head"][:8] + bytes(4) + tables[b"head"][12:]

def checksum(data):
    padded = data + bytes(-len(data) % 4)
    return sum(int.from_bytes(padded[i:i + 4], "big") for i in range(0, len(padded), 4)) & 0xFFFFFFFF

font = bytearray(data[:12] + bytes(16 * len(tables)))
for index, (tag, value) in enumerate(sorted(tables.items())):
    offset = len(font)
    pack_into(">4sIII", font, 12 + 16 * index, tag, checksum(value), offset, len(value))
    font += value + bytes(-len(value) % 4)
    if tag == b"head":
        adjustment = offset + 8
pack_into(">I", font, adjustment, (0xB1B0AFBA - checksum(font)) & 0xFFFFFFFF)
(directory / "Inter-Medium.ttf").write_bytes(font)
```

## Inter Medium 475

`Inter-Medium475.ttf` uses the same source, license, HarfBuzz version, and procedure. Set `wght=475` and keep `opsz=14`. Assert the parsed weight is 475. Keep name ID 1 as `Inter`, set ID 2 to `Medium 475` and ID 4 to `Inter Medium 475`, and use `Inter-Medium475` for ID 6 and as the final part of ID 3. Write the result to `Inter-Medium475.ttf`. The static face supplies the lighter stock Light PropertyEditor captions.
