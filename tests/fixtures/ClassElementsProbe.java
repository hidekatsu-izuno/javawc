import java.lang.classfile.*;
import java.lang.classfile.attribute.*;
import java.util.List;

public class ClassElementsProbe {
    @Deprecated
    static class Sample<T> implements Runnable {
        static final int N = 4;
        List<T> values;
        static class Named {}
        Runnable anonymous = new Runnable() { public void run() {} };
        public void run() { System.out.println("size=" + values.size()); }
        public void fail() throws Exception { throw new Exception(); }
    }

    static void show(ClassFileElement e) {
        if (e instanceof AccessFlags f) System.out.println("flags " + f.flagsMask());
        if (e instanceof ClassFileVersion v) System.out.println(v.majorVersion() + "." + v.minorVersion());
        if (e instanceof Superclass s) System.out.println(s.superclassEntry().asInternalName());
        if (e instanceof Interfaces i) System.out.println(i.interfaces().get(0).asInternalName());
        if (e instanceof FieldModel f) {
            System.out.println(f.fieldName().stringValue() + ":" + f.fieldTypeSymbol().displayName());
            f.forEach(ClassElementsProbe::show);
        }
        if (e instanceof MethodModel m) {
            System.out.println(m.methodName().stringValue() + m.methodTypeSymbol().displayDescriptor());
            for (MethodElement entry : m) show(entry);
        }
        if (e instanceof Attribute<?> a) System.out.println(a.attributeName().stringValue());
        if (e instanceof SourceFileAttribute s) System.out.println(s.sourceFile().stringValue());
        if (e instanceof SignatureAttribute s) System.out.println(s.signature().stringValue());
        if (e instanceof InnerClassesAttribute nested) {
            for (InnerClassInfo entry : nested.classes()) {
                System.out.println("inner " + entry.innerClass().asInternalName() + " "
                        + entry.flagsMask() + " " + entry.flags().size() + " "
                        + entry.has(java.lang.reflect.AccessFlag.STATIC));
                if (entry.outerClass().isPresent())
                    System.out.println(entry.outerClass().get().asInternalName());
                if (entry.innerName().isPresent())
                    System.out.println(entry.innerName().get().stringValue());
            }
        }
        if (e instanceof CodeAttribute c) {
            System.out.println(c.maxStack() + "/" + c.maxLocals() + "/" + c.codeLength());
        }
    }

    public static void main(String[] args) throws Exception {
        byte[] bytes = ClassElementsProbe.class.getResourceAsStream("/sample.bin").readAllBytes();
        ClassModel model = ClassFile.of().parse(bytes);
        System.out.println(model.thisClass().asSymbol().descriptorString());
        for (Attribute<?> a : model.attributes()) System.out.println("attr " + a.attributeName().stringValue());
        var source = model.findAttribute(Attributes.sourceFile()).orElseThrow();
        System.out.println(source.sourceFile().stringValue());
        System.out.println(source.attributeMapper() == Attributes.sourceFile());
        System.out.println(Attributes.signature().name() + "/" + Attributes.signature().allowMultiple());
        System.out.println(Attributes.deprecated().name() + "/" + Attributes.deprecated().allowMultiple());
        System.out.println(model.findAttribute(Attributes.code()).isEmpty());
        System.out.println(model.findAttributes(Attributes.sourceFile()).get(0) == source);
        System.out.println(model.findAttributes(Attributes.code()).size());
        for (FieldModel f : model.fields())
            System.out.println(f.findAttribute(Attributes.signature()).isPresent());
        for (MethodModel m : model.methods())
            System.out.println(m.findAttribute(Attributes.code()).orElseThrow().codeLength());
        try {
            model.findAttributes(Attributes.sourceFile()).clear();
        } catch (UnsupportedOperationException expected) { System.out.println("immutable attributes"); }
        try {
            model.findAttribute(null);
        } catch (NullPointerException expected) { System.out.println("null mapper"); }
        // Rename a UTF-8 entry without changing the constant pool layout.
        byte[] marker = "SourceFile".getBytes(java.nio.charset.StandardCharsets.UTF_8);
        for (int i = 0; i <= bytes.length - marker.length; i++) {
            int j = 0;
            while (j < marker.length && bytes[i + j] == marker[j]) j++;
            if (j == marker.length) {
                bytes[i] = 'X';
                break;
            }
        }
        var modified = ClassFile.of().parse(bytes);
        System.out.println(modified.findAttribute(Attributes.sourceFile()).isEmpty());
        for (Attribute<?> attribute : modified.attributes()) {
            if (attribute instanceof UnknownAttribute unknown) {
                System.out.println(unknown.attributeName().stringValue());
                System.out.println(unknown.attributeMapper().name());
                System.out.println(unknown.attributeMapper() == unknown.attributeMapper());
            }
        }
        model.elementStream().forEach(ClassElementsProbe::show);
        System.out.println(model.elementList().size());
        System.out.println(model.elementStream().count());
        System.out.println(model.elementList().get(4) == model.fields().get(0));
        try {
            model.elementList().clear();
        } catch (UnsupportedOperationException expected) { System.out.println("immutable"); }
    }
}
