import java.lang.classfile.*;
import java.lang.classfile.constantpool.*;
import java.util.function.IntUnaryOperator;

public class BootstrapAttributeProbe {
    static class Sample {
        static final long L = -5000000001L;
        static final double D = -2.75;
        static final float F = -1.5f;
        static final int I = 1234567;
        static final String S = "日本語\u0000";
        static String join(int x) { return "prefix " + x + " suffix"; }
        static IntUnaryOperator plus(int x) { return y -> x + y; }
    }

    static void inspect(byte[] bytes, boolean attributeFirst) {
        var model = ClassFile.of().parse(bytes);
        var attr = model.findAttribute(Attributes.bootstrapMethods()).orElseThrow();
        if (attributeFirst) System.out.println(attr.bootstrapMethods().size());
        var pool = model.constantPool();
        System.out.println(pool.size() + " " + pool.bootstrapMethodCount() + " " + attr.bootstrapMethodsSize());
        if (attr.bootstrapMethodsSize() != pool.bootstrapMethodCount()) throw new AssertionError();
        for (var method : attr.bootstrapMethods()) {
            var handle = method.bootstrapMethod();
            var ref = handle.reference();
            System.out.println(method.bsmIndex() + " " + handle.index() + " " + handle.kind()
                    + " " + ref.owner().asInternalName() + " " + ref.name().stringValue()
                    + " " + ref.type().stringValue());
            var pooled = pool.bootstrapMethodEntry(method.bsmIndex());
            System.out.println("same wrapper " + (pooled == method));
            if (pooled.bootstrapMethod() != handle || pooled.arguments() != method.arguments()
                    || method.constantPool() != pool
                    || pool.entryByIndex(handle.index(), MethodHandleEntry.class) != handle)
                throw new AssertionError();
            for (var arg : method.arguments()) {
                if (pool.entryByIndex(arg.index()) != arg) throw new AssertionError();
                System.out.println("argument " + arg.index() + " " + arg.tag());
                if (arg instanceof MethodTypeEntry t) System.out.println(t.descriptor().stringValue());
                if (arg instanceof MethodHandleEntry h) System.out.println(h.reference().name().stringValue());
                if (arg instanceof StringEntry s) System.out.println(s.stringValue());
            }
        }
        int index = 1;
        for (var entry : pool) {
            if (entry.index() != index || entry.constantPool() != pool) throw new AssertionError();
            System.out.println(index + " " + entry.tag());
            if (entry instanceof InvokeDynamicEntry indy) {
                if (indy.bootstrap() != pool.bootstrapMethodEntry(indy.bootstrapMethodIndex()))
                    throw new AssertionError();
                System.out.println(indy.nameAndType().name().stringValue());
            }
            if (entry instanceof IntegerEntry n) System.out.println(n.intValue());
            if (entry instanceof FloatEntry n) System.out.println(n.floatValue());
            if (entry instanceof LongEntry n) System.out.println(n.longValue());
            if (entry instanceof DoubleEntry n) System.out.println(n.doubleValue());
            if (entry instanceof StringEntry s) System.out.println(s.stringValue());
            index += entry.width();
            if (entry.width() == 2) invalid(pool, index - 1);
        }
        if (index != pool.size()) throw new AssertionError();
        invalid(pool, 0);
        invalid(pool, pool.size());
    }

    static void invalid(ConstantPool pool, int index) {
        try {
            pool.entryByIndex(index);
            throw new AssertionError();
        } catch (ConstantPoolException expected) {
            System.out.println("reserved " + index);
        }
    }

    public static void main(String[] args) throws Exception {
        var bytes = BootstrapAttributeProbe.class.getResourceAsStream("sample.bin").readAllBytes();
        inspect(bytes, false);
        inspect(bytes, true);
        var original = BootstrapAttributeProbe.class.getResourceAsStream("cycle.bin").readAllBytes();
        var cycle = ClassFile.of().parse(original);
        var method = cycle.findAttribute(Attributes.bootstrapMethods()).orElseThrow().bootstrapMethods().get(0);
        var arg = cycle.constantPool().entryByIndex(11, ConstantDynamicEntry.class);
        if (arg.bootstrap() != cycle.constantPool().bootstrapMethodEntry(0) || method.arguments().get(0) != arg) throw new AssertionError();
        var derived = ConstantPoolBuilder.of(cycle);
        if (derived.entryByIndex(11) != arg
                || derived.constantDynamicEntry(arg.bootstrap(), arg.nameAndType()) != arg
                || derived.bsmEntry(method.bootstrapMethod(), method.arguments()) != arg.bootstrap()
                || derived.size() != cycle.constantPool().size()
                || derived.bootstrapMethodCount() != 1) throw new AssertionError();
        // Reusing a parent table must preserve cycles without resolving the constant.
        var rebuilt = ClassFile.of().build(cycle.thisClass(), derived, b -> {});
        if (!java.util.Arrays.equals(original, rebuilt)) throw new AssertionError("changed cycle");
        System.out.println(arg.nameAndType().name().stringValue());
    }
}
