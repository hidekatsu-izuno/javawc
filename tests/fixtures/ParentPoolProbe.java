import java.lang.classfile.*;
import java.lang.classfile.constantpool.*;
import java.util.List;
import java.util.function.IntUnaryOperator;

public class ParentPoolProbe {
    static class Sample {
        static final long L = -5000000001L;
        static final double D = -2.75;
        static final float F = -1.5f;
        static final int I = 1234567;
        static final String TEXT = "日本語\u0000\ud800";
        int value;
        int apply(int n) {
            IntUnaryOperator add = x -> x + value;
            return add.applyAsInt(n);
        }
        String join(int n) { return "x=" + n; }
    }

    static PoolEntry request(ConstantPoolBuilder b, PoolEntry e) {
        if (e instanceof Utf8Entry utf) return b.utf8Entry(utf.stringValue());
        if (e instanceof IntegerEntry i) return b.intEntry(i.intValue());
        if (e instanceof LongEntry l) return b.longEntry(l.longValue());
        if (e instanceof FloatEntry f) return b.floatEntry(f.floatValue());
        if (e instanceof DoubleEntry d) return b.doubleEntry(d.doubleValue());
        if (e instanceof StringEntry s) return b.stringEntry(s.utf8());
        if (e instanceof ClassEntry c) return b.classEntry(c.name());
        if (e instanceof MethodTypeEntry t) return b.methodTypeEntry(t.descriptor());
        if (e instanceof MethodHandleEntry h) return b.methodHandleEntry(h.kind(), h.reference());
        if (e instanceof NameAndTypeEntry p) return b.nameAndTypeEntry(p.name(), p.type());
        if (e instanceof FieldRefEntry f) return b.fieldRefEntry(f.owner(), f.nameAndType());
        if (e instanceof MethodRefEntry m) return b.methodRefEntry(m.owner(), m.nameAndType());
        if (e instanceof InterfaceMethodRefEntry i)
            return b.interfaceMethodRefEntry(i.owner(), i.nameAndType());
        if (e instanceof InvokeDynamicEntry i) return b.invokeDynamicEntry(i.bootstrap(), i.nameAndType());
        throw new AssertionError();
    }

    static void verify(byte[] bytes, boolean visitFirst) {
        var model = ClassFile.of().parse(bytes);
        if (visitFirst) System.out.println(model.thisClass().index());
        var b = ConstantPoolBuilder.of(model);
        var parent = model.constantPool();
        var sibling = ConstantPoolBuilder.of(model);
        int size = parent.size();
        int count = parent.bootstrapMethodCount();
        if (b.size() != size || b.bootstrapMethodCount() != count
                || !b.canWriteDirect(parent) || !b.canWriteDirect(b) || b.canWriteDirect(sibling))
            throw new AssertionError();
        for (var e : parent) {
            if (b.entryByIndex(e.index()) != e || request(b, e) != e) throw new AssertionError();
            System.out.println(e.index() + " " + e.tag());
            if (e.width() == 2) {
                try {
                    b.entryByIndex(e.index() + 1);
                    throw new AssertionError();
                } catch (ConstantPoolException expected) {}
            }
        }
        for (int i = 0; i < count; i++) {
            var bootstrap = parent.bootstrapMethodEntry(i);
            if (b.bootstrapMethodEntry(i) != bootstrap
                    || b.bsmEntry(bootstrap.bootstrapMethod(), bootstrap.arguments()) != bootstrap)
                throw new AssertionError();
        }
        if (b.size() != size || b.bootstrapMethodCount() != count) throw new AssertionError();
        var wide = b.longEntry(123456789123L);
        var extra = b.utf8Entry("additional");
        if (wide.index() != size || extra.index() != size + 2 || b.size() != size + 3
                || wide.constantPool() != b || extra != b.utf8Entry("additional"))
            throw new AssertionError();
        var handle = parent.bootstrapMethodEntry(0).bootstrapMethod();
        var appended = b.bsmEntry(handle, List.of(wide));
        if (appended.bsmIndex() != count || appended.bootstrapMethod() != handle
                || appended.constantPool() != b || b.bootstrapMethodEntry(count) != appended
                || sibling.size() != size || parent.size() != size
                || sibling.bootstrapMethodCount() != count || parent.bootstrapMethodCount() != count)
            throw new AssertionError();
        System.out.println(b.size() + " " + b.bootstrapMethodCount());
    }

    static void largePool(byte[] bytes) {
        var model = ClassFile.of().parse(bytes);
        var builders = new ConstantPoolBuilder[32];
        for (int i = 0; i < builders.length; i++) {
            var b = ConstantPoolBuilder.of(model);
            if (b.size() != 32773 || b.bootstrapMethodCount() != 0 || !b.canWriteDirect(b))
                throw new AssertionError();
            builders[i] = b;
        }
        // Add a local entry before accessing any of the inherited entries.
        var first = builders[0].longEntry(-1234567890L);
        if (first.index() != 32773 || builders[0].entryByIndex(32773) != first)
            throw new AssertionError();
        var last = builders[1].intEntry(32767);
        var parent = model.constantPool();
        if (last != parent.entryByIndex(32772) || last.constantPool() != parent)
            throw new AssertionError();
        for (int i = 0; i < builders.length; i++) {
            var b = builders[i];
            int before = b.size();
            var added = b.intEntry(-i - 1);
            if (added.index() != before || b.entryByIndex(before, IntegerEntry.class) != added
                    || b.intEntry(32767) != last || b.intEntry(i) != parent.entryByIndex(i + 5)
                    || b.entryByIndex(1) != parent.entryByIndex(1)
                    || b.size() != before + 1 || added.constantPool() != b)
                throw new AssertionError();
        }
        try {
            builders[0].entryByIndex(first.index() + 1);
            throw new AssertionError();
        } catch (ConstantPoolException expected) {}
        if (parent.size() != 32773) throw new AssertionError();
        System.out.println("shared " + builders.length + " " + builders[0].size() + " " + builders[1].size());
    }

    // Optional Wasmtime measurement, separate from the Java output comparison.
    static void measure(byte[] bytes) {
        var model = ClassFile.of().parse(bytes);
        var builders = new ConstantPoolBuilder[32];
        var runtime = Runtime.getRuntime();
        long before = runtime.totalMemory() - runtime.freeMemory();
        for (int i = 0; i < builders.length; i++) builders[i] = ConstantPoolBuilder.of(model);
        long after = runtime.totalMemory() - runtime.freeMemory();
        System.out.println("slots=" + builders[0].size() + " builders=" + builders.length
                + " heapDeltaBytes=" + (after - before));
    }

    public static void main(String[] args) throws Exception {
        var bytes = ParentPoolProbe.class.getResourceAsStream("sample.bin").readAllBytes();
        if (args.length > 0) {
            measure(bytes);
            measure(ParentPoolProbe.class.getResourceAsStream("large.bin").readAllBytes());
            return;
        }
        verify(bytes, false);
        verify(bytes, true);
        largePool(ParentPoolProbe.class.getResourceAsStream("large.bin").readAllBytes());
    }
}
