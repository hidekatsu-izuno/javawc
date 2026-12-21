import java.lang.classfile.*;
import java.lang.classfile.attribute.SourceFileAttribute;
import java.lang.classfile.constantpool.*;

public class ModelPoolProbe {
    record Sample(String text, int count) implements java.io.Serializable, Cloneable {
        int size() { return text.length() * count; }
    }

    static void check(ClassModel model, PoolEntry entry) {
        var pool = model.constantPool();
        if (entry.constantPool() != pool || pool.entryByIndex(entry.index()) != entry)
            throw new AssertionError();
        System.out.println(entry.index() + " " + entry.tag());
    }

    static void inspect(String resource) throws Exception {
        var bytes = ModelPoolProbe.class.getResourceAsStream(resource).readAllBytes();
        var model = ClassFile.of().parse(bytes);
        var record = model.findAttribute(Attributes.record());
        if (record.isPresent()) {
            for (var part : record.get().components()) {
                check(model, part.name());
                check(model, part.descriptor());
                System.out.println(part.descriptorSymbol().displayName());
            }
        }
        check(model, model.thisClass());
        check(model, model.thisClass().name());
        System.out.println(model.thisClass().asInternalName());
        var name = model.thisClass().name();
        var copy = SourceFileAttribute.of(name.stringValue()).sourceFile();
        if (name.getClass() != copy.getClass() || !name.equals(copy) || !copy.equals(name)
                || name.hashCode() != copy.hashCode()) throw new AssertionError();
        System.out.println(name.getClass().getName() + " " + model.thisClass().getClass().getName());
        if (model.superclass().isPresent()) check(model, model.superclass().get());
        else System.out.println("no parent");
        for (var itf : model.interfaces()) check(model, itf);
        for (var f : model.fields()) {
            check(model, f.fieldName());
            check(model, f.fieldType());
            System.out.println(f.fieldName().stringValue() + " " + f.fieldTypeSymbol().descriptorString());
        }
        for (var m : model.methods()) {
            check(model, m.methodName());
            check(model, m.methodType());
            System.out.println(m.methodName().stringValue() + " " + m.methodTypeSymbol().descriptorString());
        }
    }

    public static void main(String[] args) throws Exception {
        inspect("sample.bin");
        inspect("duplicate.bin");
        inspect("object.bin");
    }
}
