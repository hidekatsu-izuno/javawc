"""Build a classfile using the bytecode that early javac emitted for finally."""

import struct
import sys
from pathlib import Path


def u2(value):
    return struct.pack(">H", value)


def u4(value):
    return struct.pack(">I", value)


class Pool:
    def __init__(self):
        self.items = []

    def entry(self, tag, data):
        self.items.append(bytes([tag]) + data)
        return len(self.items)

    def text(self, name):
        data = name.encode("ascii")
        return self.entry(1, u2(len(data)) + data)

    def class_(self, name):
        return self.entry(7, u2(self.text(name)))

    def bytes(self):
        return u2(len(self.items) + 1) + b"".join(self.items)


class Body:
    def __init__(self):
        self.code = bytearray()
        self.labels = {}
        self.branches = []

    def op(self, *values):
        self.code.extend(values)

    def label(self, name):
        self.labels[name] = len(self.code)

    def branch(self, opcode, name, width=2):
        self.branches.append((len(self.code), name, width))
        self.op(opcode, *([0] * width))

    def attribute(self, stack, locals_, handlers):
        for offset, target, width in self.branches:
            delta = self.labels[target] - offset
            self.code[offset + 1:offset + 1 + width] = delta.to_bytes(width, "big", signed=True)
        table = b"".join(
            u2(self.labels[start]) + u2(self.labels[end]) + u2(self.labels[target]) + u2(0)
            for start, end, target in handlers
        )
        return u2(stack) + u2(locals_) + u4(len(self.code)) + self.code + u2(len(handlers)) + table + u2(0)


def bump(body, field, amount):
    body.op(0xB2, *u2(field), 0x10, amount, 0x60, 0xB3, *u2(field))


def shared(field):
    body = Body()
    body.label("try")
    body.op(0x1A)  # iload_0
    body.branch(0x9B, "throw")  # iflt
    body.op(0x1A)
    body.branch(0x99, "zero")  # ifeq
    body.op(0x08, 0x3C)  # iconst_5, istore_1
    body.branch(0xA8, "finally")
    body.op(0x1B, 0xAC)  # iload_1, ireturn
    body.label("zero")
    body.op(0x01, 0x4C)  # aconst_null, astore_1
    body.branch(0xC9, "finally", width=4)
    body.op(0x10, 20, 0xAC)
    body.label("throw")
    body.op(0x01, 0xBF)  # aconst_null, athrow
    body.label("handler")
    body.op(0x4C)
    body.branch(0xA8, "finally")
    body.op(0x2B, 0xBF)  # aload_1, athrow
    body.label("finally")
    body.op(0x4D)  # astore_2
    bump(body, field, 1)
    body.op(0xA9, 2)
    return body.attribute(2, 3, [("try", "handler", "handler")])


def nested(field):
    body = Body()
    body.branch(0xA8, "outer")
    body.op(0xB1)
    body.label("outer")
    body.op(0xC4, 0x3A, *u2(300))  # wide astore
    body.branch(0xC9, "inner", width=4)
    bump(body, field, 10)
    body.op(0xC4, 0xA9, *u2(300))  # wide ret
    body.label("inner")
    body.op(0x4C)
    bump(body, field, 100)
    body.op(0xA9, 1)
    return body.attribute(2, 301, [])


def repeat(field):
    body = Body()
    body.label("loop")
    body.op(0x1A)
    body.branch(0x9E, "done")  # ifle
    body.branch(0xA8, "finally")
    body.op(0x84, 0, 0xFF)  # iinc 0, -1
    body.branch(0xA7, "loop")
    body.label("done")
    body.op(0xB1)
    body.label("finally")
    body.op(0x4C)
    bump(body, field, 1)
    body.op(0xA9, 1)
    return body.attribute(2, 2, [])


def escape(field):
    body = Body()
    body.branch(0xA8, "outer")
    body.op(0xB1)
    body.label("outer")
    body.op(0x4B)  # astore_0
    body.branch(0xA8, "inner")
    bump(body, field, 40)
    body.op(0xA9, 0)
    body.label("inner")
    body.op(0x4C)
    bump(body, field, 4)
    body.op(0xA9, 0)
    return body.attribute(2, 2, [])


def retry(field):
    body = Body()
    body.op(0x03, 0x3B)  # iconst_0, istore_0
    body.label("try")
    body.op(0x1A)
    body.branch(0x99, "call")
    body.op(0x01, 0xBF)
    body.label("call")
    body.branch(0xA8, "finally")
    body.op(0xB1)
    body.label("handler")
    body.op(0x4D, 0x04, 0x3B)  # astore_2, iconst_1, istore_0
    body.branch(0xA8, "finally")
    body.op(0xB1)
    body.label("finally")
    body.op(0x4C, 0x1A)  # astore_1, iload_0
    body.branch(0x9A, "done")
    body.label("throw")
    body.op(0x01, 0xBF)
    body.label("done")
    bump(body, field, 9)
    body.op(0xA9, 1)
    return body.attribute(2, 3, [("try", "handler", "handler"), ("throw", "done", "handler")])


def branch_without_frames():
    body = Body()
    body.op(0x1A)  # iload_0
    body.branch(0x9A, "nonzero")
    body.op(0x05, 0xAC)  # iconst_2, ireturn
    body.label("nonzero")
    body.op(0x06, 0xAC)  # iconst_3, ireturn
    return body.attribute(1, 1, [])


def counter_value(field):
    body = Body()
    body.op(0xB2, *u2(field), 0xAC)  # getstatic, ireturn
    return body.attribute(1, 0, [])


def generate(version):
    pool = Pool()
    owner = pool.class_("LegacyFinally")
    parent = pool.class_("java/lang/Object")
    counter = pool.text("counter")
    integer = pool.text("I")
    field_type = pool.entry(12, u2(counter) + u2(integer))
    field = pool.entry(9, u2(owner) + u2(field_type))
    code = pool.text("Code")
    methods = []
    for name, descriptor, body in (
        ("shared", "(I)I", shared(field)),
        ("nested", "()V", nested(field)),
        ("repeat", "(I)V", repeat(field)),
        ("escape", "()V", escape(field)),
        ("retry", "()V", retry(field)),
        ("branch", "(I)I", branch_without_frames()),
        ("counterValue", "()I", counter_value(field)),
    ):
        methods.append(u2(9) + u2(pool.text(name)) + u2(pool.text(descriptor))
                       + u2(1) + u2(code) + u4(len(body)) + body)
    return (bytes.fromhex("cafebabe") + u2(0) + u2(version) + pool.bytes()
            + u2(0x21) + u2(owner) + u2(parent) + u2(0)
            + u2(1) + u2(9) + u2(counter) + u2(integer) + u2(0)
            + u2(len(methods)) + b"".join(methods) + u2(0))


if __name__ == "__main__":
    Path(sys.argv[1]).write_bytes(generate(int(sys.argv[2])))
