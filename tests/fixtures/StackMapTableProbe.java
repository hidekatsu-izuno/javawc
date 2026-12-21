import java.lang.classfile.*;
import java.lang.classfile.attribute.*;
import java.lang.classfile.attribute.StackMapFrameInfo.*;
import java.lang.classfile.instruction.LabelTarget;
import java.util.List;

public class StackMapTableProbe {
    static class Sample extends java.util.ArrayList<String> {
        Sample(boolean b) { super(b ? 1 : 2); }
        static Object make(boolean b) { return new String(b ? "a" : "b"); }
        // Long branches force extended offset deltas with an empty or single-item stack.
        static int extended(boolean b) {
            if (b) return new int[] {0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16}.length;
            return 0;
        }
        static int[] extendedStack(boolean b) {
            return b ? null : new int[] {0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16};
        }
        Object choose(boolean b, String a, String other) {
            if (b) return a;
            return other;
        }
        int sum(long x, double y, int[] values, float z) {
            if (x < y) return 0;
            int sum = 0;
            try {
                for (int i = 0; i < values.length; i++) sum += values[i];
            } catch (NullPointerException e) {
                return -1;
            }
            return sum;
        }
    }

    static int position(CodeAttribute code, Label label) {
        for (CodeElement element : code) {
            if (element instanceof LabelTarget target && target.label() == label)
                return code.labelToBci(label);
        }
        throw new AssertionError("missing shared label");
    }

    static void show(ClassModel model, CodeAttribute code, List<VerificationTypeInfo> items) {
        System.out.println("items " + items.size());
        for (var item : items) {
            System.out.println(item.tag());
            if (item instanceof ObjectVerificationTypeInfo obj) {
                var entry = obj.className();
                var pool = entry.constantPool();
                if (pool == model.constantPool()) {
                    if (pool.entryByIndex(entry.index()) != entry
                            || pool.entryByIndex(entry.name().index()) != entry.name())
                        throw new AssertionError();
                } else {
                    if (pool == null || entry.name().constantPool() != pool) throw new AssertionError();
                    try {
                        pool.entryByIndex(entry.index());
                        throw new AssertionError();
                    } catch (UnsupportedOperationException expected) {}
                }
                System.out.println(entry.asInternalName() + " " + entry.index() + " " + entry.name().index());
                System.out.println(obj.classSymbol().descriptorString());
                if (ObjectVerificationTypeInfo.of(obj.className()).className() != obj.className())
                    throw new AssertionError();
                System.out.println(ObjectVerificationTypeInfo.of(obj.classSymbol()).className().asInternalName());
            } else if (item instanceof UninitializedVerificationTypeInfo uninit) {
                System.out.println(position(code, UninitializedVerificationTypeInfo.of(uninit.newTarget()).newTarget()));
            } else if (item != SimpleVerificationTypeInfo.values()[item.tag()]) {
                throw new AssertionError();
            }
        }
    }

    static void inspect(byte[] bytes, boolean codeFirst) {
        var model = ClassFile.of().parse(bytes);
        for (var method : model.methods()) {
            System.out.println(method.methodName().stringValue());
            var code = method.findAttribute(Attributes.code()).orElseThrow();
            if (codeFirst) System.out.println(code.elementList().size());
            var table = code.findAttribute(Attributes.stackMapTable()).orElseThrow();
            for (var frame : table.entries()) {
                System.out.println(frame.frameType() + " at " + position(code, frame.target()));
                show(model, code, frame.locals());
                show(model, code, frame.stack());
                if (method.methodName().equalsString("choose")) {
                    var self = (ObjectVerificationTypeInfo) frame.locals().get(0);
                    var a = (ObjectVerificationTypeInfo) frame.locals().get(2);
                    var b = (ObjectVerificationTypeInfo) frame.locals().get(3);
                    if (self.className() != model.thisClass() || a.className() == b.className()
                            || a.className().constantPool() != b.className().constantPool()
                            || a.className().constantPool() == model.constantPool())
                        throw new AssertionError();
                }
                var copy = StackMapFrameInfo.of(frame.target(), frame.locals(), frame.stack());
                var generated = StackMapTableAttribute.of(List.of(copy));
                System.out.println(generated.attributeName().stringValue() + " " + generated.entries().get(0).frameType());
                if (copy.target() != frame.target() || generated.entries().get(0) != copy)
                    throw new AssertionError();
            }
        }
    }

    public static void main(String[] args) throws Exception {
        for (var type : SimpleVerificationTypeInfo.values())
            System.out.println(type.name() + " " + SimpleVerificationTypeInfo.valueOf(type.name()).tag());
        var bytes = StackMapTableProbe.class.getResourceAsStream("sample.bin").readAllBytes();
        inspect(bytes, false);
        inspect(bytes, true);
    }
}
