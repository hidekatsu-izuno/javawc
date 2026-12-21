import java.lang.classfile.*;
import java.lang.classfile.attribute.RecordAttribute;
import java.lang.classfile.attribute.UnknownAttribute;
import java.lang.classfile.constantpool.Utf8Entry;
import java.util.List;

public class CustomAttributeProbe {
    record Sample(List<String> items) {}

    static class Payload extends CustomAttribute<Payload> {
        final AttributedElement parent;
        final int value;

        Payload(Mapper mapper, AttributedElement parent, int value) {
            super(mapper);
            this.parent = parent;
            this.value = value;
        }
    }

    static class Mapper implements AttributeMapper<Payload> {
        final String name;
        int calls;
        ClassReader reader;
        Mapper(String name) { this.name = name; }
        public String name() { return name; }
        public AttributeStability stability() { return AttributeStability.CP_REFS; }
        public Payload readAttribute(AttributedElement owner, ClassReader cf, int pos) {
            calls++;
            reader = cf;
            if (!cf.readEntry(pos - 6, Utf8Entry.class).equalsString(name)) throw new AssertionError();
            System.out.println("offset " + pos + " length " + cf.readInt(pos - 4));
            return new Payload(this, owner, cf.readU2(pos));
        }
        public void writeAttribute(BufWriter writer, Payload attr) {
            writer.writeIndex(attr.attributeName());
            writer.writeInt(2);
            writer.writeU2(attr.value);
        }
    }

    static void check(AttributedElement owner, Mapper mapper, ClassReader reader) {
        Payload a = owner.findAttribute(mapper).orElseThrow();
        System.out.println(a + " " + a.value + " " + a.attributeName().stringValue());
        System.out.println((a.parent == owner) + " " + (a.parent == null) + " " + (mapper.reader == reader) + " "
                + (a.attributeMapper() == mapper) + " " + (a == owner.findAttributes(mapper).get(0)));
    }

    public static void main(String[] args) throws Exception {
        byte[] bytes;
        try (var in = CustomAttributeProbe.class.getResourceAsStream("/custom.bin")) {
            bytes = in.readAllBytes();
        }
        Mapper source = new Mapper("MyAttrName");
        Mapper signature = new Mapper("MyPayload");
        Mapper lines = new Mapper("MyLineNumberTab");
        ClassFile cf = ClassFile.of(ClassFile.AttributeMapperOption.of(name -> {
            if (name.equalsString(source.name)) return source;
            if (name.equalsString(signature.name)) return signature;
            if (name.equalsString(lines.name)) return lines;
            throw new AssertionError(name.stringValue());
        }));
        ClassModel model = cf.parse(bytes);
        ClassReader reader = (ClassReader) model.constantPool();
        System.out.println("before " + source.calls);
        check(model, source, reader);
        check(model.fields().get(0), signature, reader);
        MethodModel init = model.methods().get(0);
        check(init, signature, reader);
        check(init.code().orElseThrow(), lines, reader);
        RecordAttribute record = model.findAttribute(Attributes.record()).orElseThrow();
        check(record.components().get(0), signature, reader);
        System.out.println("after " + source.calls + "/" + signature.calls + "/" + lines.calls);
        ClassModel raw = ClassFile.of().parse(bytes);
        for (Attribute<?> attr : raw.attributes()) {
            if (attr instanceof UnknownAttribute unknown) {
                System.out.println("unmapped " + attr.attributeName().stringValue() + " " + unknown.contents().length);
            }
        }
        Mapper missing = new Mapper("MyAttrName") {
            @Override public Payload readAttribute(AttributedElement owner, ClassReader cf, int pos) {
                return null;
            }
        };
        ClassModel invalid = ClassFile.of(ClassFile.AttributeMapperOption.of(n -> missing)).parse(bytes);
        try {
            invalid.attributes();
            throw new AssertionError("null attribute");
        } catch (NullPointerException expected) {
            System.out.println("null result rejected");
        }
    }
}
