import java.lang.classfile.*;
import java.lang.classfile.constantpool.*;
import java.lang.classfile.instruction.*;
import java.util.function.IntUnaryOperator;

public class InstructionPoolProbe {
    static class Sample {
        static final long BIG = -5000000001L;
        static final String TEXT = "文字列";
        Object value;

        Object run(Object arg, int n) {
            try {
                IntUnaryOperator add = x -> x + n;
                value = new String(TEXT);
                if (arg instanceof String) return ((String) arg).trim() + add.applyAsInt(n);
                if (n == 0) return new String[n];
                if (n == 1) return new Object[n][n];
                if (n == 2) return String.class;
                if (n == 3) return BIG;
                return value;
            } catch (IllegalArgumentException ex) {
                return ex;
            } finally {
                value = null;
            }
        }
    }

    static void check(ConstantPool pool, PoolEntry entry) {
        if (entry.constantPool() != pool || pool.entryByIndex(entry.index()) != entry)
            throw new AssertionError();
        System.out.println(entry.index() + " " + entry.tag());
    }

    static void inspect(ClassModel model, boolean poolFirst) {
        var pool = poolFirst ? model.constantPool() : null;
        for (var method : model.methods()) {
            var elements = method.code().orElseThrow().elementList();
            if (pool == null) pool = model.constantPool();
            for (var e : elements) {
                if (e instanceof FieldInstruction f) check(pool, f.field());
                if (e instanceof InvokeInstruction i) check(pool, i.method());
                if (e instanceof InvokeDynamicInstruction d) {
                    var entry = d.invokedynamic();
                    check(pool, entry);
                    check(pool, entry.nameAndType());
                    var bootstrap = entry.bootstrap();
                    if (bootstrap != pool.bootstrapMethodEntry(entry.bootstrapMethodIndex()))
                        throw new AssertionError();
                    check(pool, bootstrap.bootstrapMethod());
                    for (var arg : bootstrap.arguments()) check(pool, arg);
                }
                if (e instanceof ConstantInstruction.LoadConstantInstruction l) check(pool, l.constantEntry());
                if (e instanceof NewObjectInstruction o) check(pool, o.className());
                if (e instanceof NewReferenceArrayInstruction a) check(pool, a.componentType());
                if (e instanceof NewMultiArrayInstruction m) check(pool, m.arrayType());
                if (e instanceof TypeCheckInstruction t) check(pool, t.type());
                if (e instanceof ExceptionCatch h) {
                    if (h.catchType().isPresent()) check(pool, h.catchType().get());
                    else System.out.println("catch all");
                }
            }
        }
        for (var field : model.fields()) {
            var attr = field.findAttribute(Attributes.constantValue());
            if (attr.isPresent()) check(pool, attr.get().constant());
        }
    }

    public static void main(String[] args) throws Exception {
        var bytes = InstructionPoolProbe.class.getResourceAsStream("sample.bin").readAllBytes();
        inspect(ClassFile.of().parse(bytes), false);
        inspect(ClassFile.of().parse(bytes), true);
        var loads = InstructionPoolProbe.class.getResourceAsStream("loads.bin").readAllBytes();
        inspect(ClassFile.of().parse(loads), false);
    }
}
