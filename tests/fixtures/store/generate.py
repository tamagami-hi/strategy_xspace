import ctypes
import ctypes.util
import json
import struct
from pathlib import Path


def crc32c(data):
    value = 0xFFFFFFFF
    for byte in data:
        value ^= byte
        for _ in range(8):
            value = (value >> 1) ^ (0x82F63B78 if value & 1 else 0)
    return value ^ 0xFFFFFFFF


def library(name):
    found = ctypes.util.find_library(name)
    if found is None:
        raise RuntimeError(f"reference library missing: {name}")
    return ctypes.CDLL(found)


lz4 = library("lz4")
zstd = library("zstd")
lz4.LZ4_compressBound.argtypes = [ctypes.c_int]
lz4.LZ4_compress_default.argtypes = [
    ctypes.c_void_p,
    ctypes.c_void_p,
    ctypes.c_int,
    ctypes.c_int,
]
lz4.LZ4_versionString.restype = ctypes.c_char_p
zstd.ZSTD_compressBound.argtypes = [ctypes.c_size_t]
zstd.ZSTD_compressBound.restype = ctypes.c_size_t
zstd.ZSTD_compress.argtypes = [
    ctypes.c_void_p,
    ctypes.c_size_t,
    ctypes.c_void_p,
    ctypes.c_size_t,
    ctypes.c_int,
]
zstd.ZSTD_compress.restype = ctypes.c_size_t
zstd.ZSTD_isError.argtypes = [ctypes.c_size_t]
zstd.ZSTD_versionString.restype = ctypes.c_char_p


def compress(raw, codec):
    source = ctypes.create_string_buffer(raw)
    bound = (
        lz4.LZ4_compressBound(len(raw))
        if codec == 1
        else zstd.ZSTD_compressBound(len(raw))
    )
    target = ctypes.create_string_buffer(bound)
    if codec == 1:
        size = lz4.LZ4_compress_default(source, target, len(raw), bound)
        if size <= 0:
            raise RuntimeError("reference LZ4 compression failed")
    else:
        size = zstd.ZSTD_compress(target, bound, source, len(raw), 1)
        if zstd.ZSTD_isError(size):
            raise RuntimeError("reference zstd compression failed")
    return target.raw[:size]


prices = [101, None, -9, 9223372036854775807, None, -9223372036854775808]
quantities = [0, None, 18446744073709551615, 9223372036854775808, 17, None]
cases = []
for capacity in (1024, 3600):
    for kind, logical in ((1, prices), (2, quantities)):
        for orientation, order in ((1, [0, 1, 2, 3, 4, 5]), (2, [0, 3, 1, 4, 2, 5])):
            physical = [logical[index] for index in order]
            mask = sum(
                1 << index for index, value in enumerate(physical) if value is not None
            )
            raw = bytes([mask]) + b"".join(
                struct.pack("<q" if kind == 1 else "<Q", value or 0)
                for value in physical
            )
            for codec in (1, 2):
                payload = compress(raw, codec)
                header = struct.pack(
                    "<8sHBBB3xIIIIII",
                    b"SSPXBLK\0",
                    1,
                    codec,
                    orientation,
                    kind,
                    capacity,
                    3,
                    2,
                    len(raw),
                    len(payload),
                    crc32c(raw),
                )
                envelope = header + struct.pack("<I", crc32c(header)) + payload
                cases.append(
                    {
                        "capacity": capacity,
                        "kind": kind,
                        "orientation": orientation,
                        "codec": codec,
                        "raw_hex": raw.hex(),
                        "envelope_hex": envelope.hex(),
                    }
                )
document = {
    "reference": "hand cells/physical order; C reference encoders, not ssp-core",
    "lz4": lz4.LZ4_versionString().decode(),
    "zstd": zstd.ZSTD_versionString().decode(),
    "prices": prices,
    "quantities": quantities,
    "cases": cases,
}
Path(__file__).with_name("blocks.json").write_text(
    json.dumps(document, indent=2) + "\n"
)
