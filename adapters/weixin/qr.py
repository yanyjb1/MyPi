# A minimal QR encoder (byte mode) and its terminal drawing; pure Python, no dependencies.

import sys

# Error correction: the name, its two format bits, and one block layout per version (1..10).
# Each layout is a list of (block count, data codewords per block); the error-correcting byte count is per block.
_LEVELS = {"L": 1, "M": 0, "Q": 3, "H": 2}

# version: level -> (ec per block, [(count, data per block), ...])
_TABLE = {
    1: {"L": (7, [(1, 19)]), "M": (10, [(1, 16)]), "Q": (13, [(1, 13)]), "H": (17, [(1, 9)])},
    2: {"L": (10, [(1, 34)]), "M": (16, [(1, 28)]), "Q": (22, [(1, 22)]), "H": (28, [(1, 16)])},
    3: {"L": (15, [(1, 55)]), "M": (26, [(1, 44)]), "Q": (18, [(2, 17)]), "H": (22, [(2, 13)])},
    4: {"L": (20, [(1, 80)]), "M": (18, [(2, 32)]), "Q": (26, [(2, 24)]), "H": (16, [(4, 9)])},
    5: {"L": (26, [(1, 108)]), "M": (24, [(2, 43)]), "Q": (18, [(2, 15), (2, 16)]), "H": (22, [(2, 11), (2, 12)])},
    6: {"L": (18, [(2, 68)]), "M": (16, [(4, 27)]), "Q": (24, [(4, 19)]), "H": (28, [(4, 15)])},
    7: {"L": (20, [(2, 78)]), "M": (18, [(4, 31)]), "Q": (18, [(2, 14), (4, 15)]), "H": (26, [(4, 13), (1, 14)])},
    8: {"L": (24, [(2, 97)]), "M": (22, [(2, 38), (2, 39)]), "Q": (22, [(4, 18), (2, 19)]), "H": (26, [(4, 14), (2, 15)])},
    9: {"L": (30, [(2, 116)]), "M": (22, [(3, 36), (2, 37)]), "Q": (20, [(4, 16), (4, 17)]), "H": (24, [(4, 12), (4, 13)])},
    10: {"L": (18, [(2, 68), (2, 69)]), "M": (26, [(4, 43), (1, 44)]), "Q": (24, [(6, 19), (2, 20)]), "H": (28, [(6, 15), (2, 16)])},
}

# The alignment pattern centres by version; version 1 has none.
_ALIGN = {
    1: [], 2: [6, 18], 3: [6, 22], 4: [6, 26], 5: [6, 30], 6: [6, 34],
    7: [6, 22, 38], 8: [6, 24, 42], 9: [6, 26, 46], 10: [6, 28, 50],
}


def _gf():
    # The GF(256) exp/log tables for the QR field (primitive polynomial 0x11d).
    exp = [0] * 512
    log = [0] * 256
    x = 1
    for i in range(255):
        exp[i] = x
        log[x] = i
        x <<= 1
        if x & 0x100:
            x ^= 0x11d
    for i in range(255, 512):
        exp[i] = exp[i - 255]
    return exp, log


_EXP, _LOG = _gf()


def _gf_mul(a, b):
    if a == 0 or b == 0:
        return 0
    return _EXP[_LOG[a] + _LOG[b]]


def _rs_remainder(data, ec_len):
    # The Reed-Solomon remainder of these data codewords, which is the block's error-correcting tail.
    gen = [1]
    for i in range(ec_len):
        factor = _EXP[i]
        nxt = [0] * (len(gen) + 1)
        for j, g in enumerate(gen):
            nxt[j] ^= g
            nxt[j + 1] ^= _gf_mul(g, factor)
        gen = nxt
    rem = list(data) + [0] * ec_len
    for i in range(len(data)):
        lead = rem[i]
        if lead:
            for j, g in enumerate(gen):
                rem[i + j] ^= _gf_mul(g, lead)
    return rem[len(data):]


def _bits_to_bytes(bits):
    out = bytearray()
    for i in range(0, len(bits), 8):
        byte = 0
        for b in bits[i : i + 8]:
            byte = (byte << 1) | b
        out.append(byte)
    return bytes(out)


def _data_capacity(version, level):
    _, groups = _TABLE[version][level]
    return sum(count * per for count, per in groups)


def _encode_data(data, version, level):
    # Mode, count, the bytes, a terminator, then the pad bytes, filling the version's data capacity.
    count_bits = 8 if version <= 9 else 16
    bits = [0, 1, 0, 0]
    bits += [(len(data) >> i) & 1 for i in range(count_bits - 1, -1, -1)]
    for byte in data:
        bits += [(byte >> i) & 1 for i in range(7, -1, -1)]
    capacity = _data_capacity(version, level) * 8
    bits += [0] * min(4, capacity - len(bits))
    bits += [0] * ((8 - len(bits) % 8) % 8)
    pad = [0xEC, 0x11]
    k = 0
    while len(bits) < capacity:
        bits += [(pad[k] >> i) & 1 for i in range(7, -1, -1)]
        k ^= 1
    return _bits_to_bytes(bits)


def _choose_version(length, level):
    for version in range(1, 11):
        overhead = (4 + (8 if version <= 9 else 16) + 8 * length) / 8
        if overhead <= _data_capacity(version, level):
            return version
    raise ValueError("data is too long for the versions this encoder carries")


def _interleave(codewords, version, level):
    ec_len, groups = _TABLE[version][level]
    blocks = []
    offset = 0
    for count, per in groups:
        for _ in range(count):
            blocks.append(codewords[offset : offset + per])
            offset += per
    ecs = [_rs_remainder(block, ec_len) for block in blocks]
    out = []
    for i in range(max(len(b) for b in blocks)):
        for block in blocks:
            if i < len(block):
                out.append(block[i])
    for i in range(ec_len):
        for ec in ecs:
            out.append(ec[i])
    return out


def _format_bits(level, mask):
    # BCH(15,5) over (level bits << 3 | mask), then the fixed mask of the standard.
    data = (_LEVELS[level] << 3) | mask
    rem = data
    for _ in range(10):
        rem = (rem << 1) ^ ((rem >> 9) * 0x537)
    return ((data << 10) | rem) ^ 0x5412


def _version_bits(version):
    rem = version
    for _ in range(12):
        rem = (rem << 1) ^ ((rem >> 11) * 0x1F25)
    return (version << 12) | rem


def _mask_bit(mask, x, y):
    if mask == 0:
        return (x + y) % 2 == 0
    if mask == 1:
        return y % 2 == 0
    if mask == 2:
        return x % 3 == 0
    if mask == 3:
        return (x + y) % 3 == 0
    if mask == 4:
        return (x // 3 + y // 2) % 2 == 0
    if mask == 5:
        return x * y % 2 + x * y % 3 == 0
    if mask == 6:
        return (x * y % 2 + x * y % 3) % 2 == 0
    return ((x + y) % 2 + x * y % 3) % 2 == 0


class _Matrix:
    def __init__(self, version, level):
        self.version = version
        self.level = level
        self.size = 17 + 4 * version
        self.mod = [[False] * self.size for _ in range(self.size)]
        self.fn = [[False] * self.size for _ in range(self.size)]
        self._functions()

    # Mark one module as a fixed shape, so the data walk skips it.
    def _set(self, x, y, dark):
        self.mod[y][x] = dark
        self.fn[y][x] = True

    def _functions(self):
        size = self.size
        for i in range(size):
            self._set(6, i, i % 2 == 0)
            self._set(i, 6, i % 2 == 0)
        for cx, cy in ((3, 3), (size - 4, 3), (3, size - 4)):
            self._finder(cx, cy)
        centers = _ALIGN[self.version]
        for i, cx in enumerate(centers):
            for j, cy in enumerate(centers):
                if (i == 0 and j == 0) or (i == 0 and j == len(centers) - 1) or (i == len(centers) - 1 and j == 0):
                    continue
                self._alignment(cx, cy)
        self._reserve_format()
        if self.version >= 7:
            self._reserve_version()

    def _finder(self, cx, cy):
        for dy in range(-4, 5):
            for dx in range(-4, 5):
                x, y = cx + dx, cy + dy
                if 0 <= x < self.size and 0 <= y < self.size:
                    d = max(abs(dx), abs(dy))
                    self._set(x, y, d not in (2, 4))

    def _alignment(self, cx, cy):
        for dy in range(-2, 3):
            for dx in range(-2, 3):
                self._set(cx + dx, cy + dy, max(abs(dx), abs(dy)) != 1)

    def _reserve_format(self):
        for i in range(9):
            if not self.fn[8][i]:
                self._set(i, 8, False)
            if not self.fn[i][8]:
                self._set(8, i, False)
        for i in range(8):
            self._set(self.size - 1 - i, 8, False)
            self._set(8, self.size - 1 - i, False)

    def _reserve_version(self):
        for i in range(6):
            for j in range(3):
                self._set(self.size - 11 + j, i, False)
                self._set(i, self.size - 11 + j, False)

    def draw_codewords(self, data):
        size = self.size
        i = 0
        total = len(data) * 8
        right = size - 1
        while right >= 1:
            if right == 6:
                right = 5
            for vert in range(size):
                for j in range(2):
                    x = right - j
                    upward = ((right + 1) & 2) == 0
                    y = (size - 1 - vert) if upward else vert
                    if not self.fn[y][x] and i < total:
                        self.mod[y][x] = ((data[i >> 3] >> (7 - (i & 7))) & 1) == 1
                        i += 1
            right -= 2

    def apply_mask(self, mask):
        for y in range(self.size):
            for x in range(self.size):
                if not self.fn[y][x] and _mask_bit(mask, x, y):
                    self.mod[y][x] = not self.mod[y][x]

    def _penalty(self):
        size = self.size
        score = 0
        for line in (self.mod, [[self.mod[y][x] for y in range(size)] for x in range(size)]):
            for row in line:
                run = 1
                for i in range(1, size):
                    if row[i] == row[i - 1]:
                        run += 1
                    else:
                        if run >= 5:
                            score += 3 + (run - 5)
                        run = 1
                if run >= 5:
                    score += 3 + (run - 5)
                for i in range(size - 10):
                    seq = row[i : i + 11]
                    if seq == [True, False, True, True, True, False, True, False, False, False, False]:
                        score += 40
                    if seq == [False, False, False, False, True, False, True, True, True, False, True]:
                        score += 40
        for y in range(size - 1):
            for x in range(size - 1):
                if self.mod[y][x] == self.mod[y][x + 1] == self.mod[y + 1][x] == self.mod[y + 1][x + 1]:
                    score += 3
        dark = sum(row.count(True) for row in self.mod)
        total = size * size
        k = abs(dark * 20 - total * 10) // total
        score += k * 10
        return score

    def choose_mask(self):
        best, score = 0, None
        for mask in range(8):
            self.apply_mask(mask)
            self._draw_format(mask)
            p = self._penalty()
            if score is None or p < score:
                best, score = mask, p
            self.apply_mask(mask)
        return best

    def _draw_format(self, mask):
        bits = _format_bits(self.level, mask)
        for i in range(6):
            self._set(8, i, (bits >> i) & 1 == 1)
        self._set(8, 7, (bits >> 6) & 1 == 1)
        self._set(8, 8, (bits >> 7) & 1 == 1)
        self._set(7, 8, (bits >> 8) & 1 == 1)
        for i in range(9, 15):
            self._set(14 - i, 8, (bits >> i) & 1 == 1)
        for i in range(8):
            self._set(self.size - 1 - i, 8, (bits >> i) & 1 == 1)
        for i in range(8, 15):
            self._set(8, self.size - 15 + i, (bits >> i) & 1 == 1)
        self._set(8, self.size - 8, True)

    def _draw_version(self):
        if self.version < 7:
            return
        bits = _version_bits(self.version)
        for i in range(18):
            bit = (bits >> i) & 1 == 1
            self._set(self.size - 11 + i % 3, i // 3, bit)
            self._set(i // 3, self.size - 11 + i % 3, bit)

    def build(self):
        return self

    def finish(self, codewords, mask):
        self.draw_codewords(codewords)
        self.apply_mask(mask)
        self._draw_format(mask)
        self._draw_version()

    def grid(self):
        return [row[:] for row in self.mod]


def encode(text, level="M"):
    # The QR matrix for one byte-mode payload, as rows of booleans: True is a dark module.
    data = text.encode("utf-8") if isinstance(text, str) else bytes(text)
    version = _choose_version(len(data), level)
    codewords = _interleave(_encode_data(data, version, level), version, level)
    # Build once to learn the mask, then finish on a fresh matrix with the same data and mask.
    probe = _Matrix(version, level)
    probe.draw_codewords(codewords)
    mask = probe.choose_mask()
    final = _Matrix(version, level)
    final.finish(codewords, mask)
    return final.grid()


def terminal(matrix, quiet=2):
    # The matrix drawn with two characters a module, and a quiet zone, so a phone reads it from a terminal.
    size = len(matrix)
    line = "  " * quiet
    rows = []
    for _ in range(quiet):
        rows.append(line + "  " * size + line)
    for row in matrix:
        body = "".join("██" if cell else "  " for cell in row)
        rows.append(line + body + line)
    for _ in range(quiet):
        rows.append(line + "  " * size + line)
    return "\n".join(rows)


def show(text, level="M"):
    # Write one payload's QR code to standard output.
    sys.stdout.write(terminal(encode(text, level)) + "\n")
