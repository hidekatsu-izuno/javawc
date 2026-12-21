import java.lang.classfile.*;
import java.lang.classfile.attribute.*;
import java.lang.classfile.constantpool.*;
import java.lang.classfile.instruction.LocalVariable;
import java.lang.classfile.instruction.LocalVariableType;
import java.util.List;

public class AttributePoolProbe {
    sealed interface Parent<T> permits Sample, Other {
        T read() throws java.io.IOException, ReflectiveOperationException;
    }
    record Sample<T>(List<T> items) implements Parent<T> {
        public T read() throws java.io.IOException {
            T item = items.get(0);
            if (item == null) throw new java.io.IOException();
            return item;
        }
    }
    final static class Other implements Parent<Integer> {
        public Integer read() { return 1; }
    }

    static void check(ConstantPool pool, PoolEntry entry) {
        if (entry.constantPool() != pool || pool.entryByIndex(entry.index()) != entry)
            throw new AssertionError();
        System.out.println(entry.index() + " " + entry.tag());
    }

    static void inspect(ConstantPool pool, List<Attribute<?>> attributes) {
        for (var a : attributes) {
            check(pool, a.attributeName());
            System.out.println(a.attributeName().stringValue());
            if (a instanceof SourceFileAttribute source) check(pool, source.sourceFile());
            if (a instanceof SignatureAttribute sig) check(pool, sig.signature());
            if (a instanceof NestHostAttribute host) check(pool, host.nestHost());
            if (a instanceof NestMembersAttribute members)
                for (var c : members.nestMembers()) check(pool, c);
            if (a instanceof PermittedSubclassesAttribute permitted)
                for (var c : permitted.permittedSubclasses()) check(pool, c);
            if (a instanceof ExceptionsAttribute exceptions)
                for (var c : exceptions.exceptions()) check(pool, c);
            if (a instanceof RecordAttribute record)
                for (var part : record.components()) inspect(pool, part.attributes());
            if (a instanceof InnerClassesAttribute classes) {
                for (var inner : classes.classes()) {
                    check(pool, inner.innerClass());
                    if (inner.outerClass().isPresent()) check(pool, inner.outerClass().get());
                    if (inner.innerName().isPresent()) check(pool, inner.innerName().get());
                }
            }
            if (a instanceof MethodParametersAttribute params) {
                for (var param : params.parameters())
                    if (param.name().isPresent()) check(pool, param.name().get());
            }
            if (a instanceof LocalVariableTableAttribute vars) {
                for (var v : vars.localVariables()) {
                    check(pool, v.name());
                    check(pool, v.type());
                }
            }
            if (a instanceof LocalVariableTypeTableAttribute types) {
                for (var v : types.localVariableTypes()) {
                    check(pool, v.name());
                    check(pool, v.signature());
                }
            }
            if (a instanceof CodeAttribute code) {
                inspect(pool, code.attributes());
                for (var e : code.elementList()) {
                    if (e instanceof LocalVariable v) {
                        check(pool, v.name());
                        check(pool, v.type());
                    }
                    if (e instanceof LocalVariableType v) {
                        check(pool, v.name());
                        check(pool, v.signature());
                    }
                }
            }
        }
    }

    static void read(String path) throws Exception {
        var bytes = AttributePoolProbe.class.getResourceAsStream(path).readAllBytes();
        var model = ClassFile.of().parse(bytes);
        var attrs = model.attributes();
        var pool = model.constantPool();
        inspect(pool, attrs);
        for (var f : model.fields()) inspect(pool, f.attributes());
        for (var m : model.methods()) inspect(pool, m.attributes());
    }

    public static void main(String[] args) throws Exception {
        read("parent.bin");
        read("sample.bin");
        read("outer.bin");
        read("duplicate.bin");
    }
}
