import java.lang.classfile.AnnotationValue;
import java.lang.classfile.attribute.NestHostAttribute;
import java.lang.classfile.attribute.SourceFileAttribute;
import java.lang.classfile.constantpool.*;
import java.lang.constant.ConstantDescs;

public class TemporaryPoolProbe {
    static void check(ConstantPool expected, PoolEntry entry) {
        if (entry.constantPool() != expected) throw new AssertionError();
        System.out.println(entry.tag() + " " + entry.index() + " " + entry.width());
    }

    public static void main(String[] args) {
        var source = SourceFileAttribute.of("Sample.java");
        var pool = (ConstantPoolBuilder) source.sourceFile().constantPool();
        System.out.println(pool.getClass().getName());
        check(pool, source.attributeName());
        check(pool, source.sourceFile());
        check(pool, NestHostAttribute.of(ConstantDescs.CD_String).nestHost());
        var name = pool.utf8Entry("value");
        if (name == pool.utf8Entry("value")) throw new AssertionError();
        check(pool, name);
        check(pool, pool.intEntry(42));
        check(pool, pool.longEntry(123456789123L));
        check(pool, pool.floatEntry(1.5f));
        check(pool, pool.doubleEntry(2.5d));
        check(pool, AnnotationValue.ofBoolean(true).constant());
        check(pool, AnnotationValue.ofInt(-1).constant());
        check(pool, AnnotationValue.ofLong(4000000000L).constant());
        check(pool, AnnotationValue.ofFloat(1.5f).constant());
        check(pool, AnnotationValue.ofDouble(2.5d).constant());
        check(pool, pool.stringEntry(name));
        check(pool, pool.packageEntry(pool.utf8Entry("java/lang")));
        check(pool, pool.moduleEntry(pool.utf8Entry("java.base")));
        var self = pool.classEntry(pool.utf8Entry("Sample"));
        check(pool, self);
        var field = pool.nameAndTypeEntry(name, pool.utf8Entry("I"));
        check(pool, field);
        check(pool, pool.fieldRefEntry(self, field));
        var method = pool.nameAndTypeEntry(name, pool.utf8Entry("()I"));
        check(pool, pool.methodRefEntry(self, method));
        check(pool, pool.interfaceMethodRefEntry(self, method));
        System.out.println(pool.canWriteDirect(pool));
        try { pool.size(); throw new AssertionError(); }
        catch (UnsupportedOperationException expected) { System.out.println("no size"); }
        try { pool.entryByIndex(1); throw new AssertionError(); }
        catch (UnsupportedOperationException expected) { System.out.println("no lookup"); }
        try { pool.methodTypeEntry(method.type()); throw new AssertionError(); }
        catch (UnsupportedOperationException expected) { System.out.println("no method type"); }
    }
}
