import java.io.DataOutputStream;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;

// Generate minimal classes with a single malformed declaration or method body.
// Only the generated files go into the probe JAR.
public class ClassFormatCases {
    private final Path directory;

    private ClassFormatCases(Path directory) {
        this.directory = directory;
    }

    private static void header(DataOutputStream out, String name, int major, int poolCount) throws IOException {
        out.writeInt(0xcafebabe);
        out.writeInt(major);
        out.writeShort(poolCount);
        out.writeByte(1);
        out.writeUTF("format/" + name);
        out.writeByte(7);
        out.writeShort(1);
        out.writeByte(1);
        out.writeUTF("java/lang/Object");
        out.writeByte(7);
        out.writeShort(3);
    }

    private void code(String name, int length, int[] handler, String attribute,
                      int... values) throws IOException {
        codeWithAttributes(name, 52, length, handler, attribute, attribute.isEmpty() ? 0 : 1, values);
    }

    private void codeWithAttributes(String name, int major, int length, int[] handler,
                                    String attribute, int copies, int... values) throws IOException {
        try (DataOutputStream out = new DataOutputStream(
                Files.newOutputStream(directory.resolve(name + ".class")))) {
            header(out, name, major, 12);
            for (String value : new String[]{"run", "()V", "Code", attribute, "data", "I", "J"}) {
                out.writeByte(1);
                out.writeUTF(value);
            }
            for (int value : new int[]{32, 2, 4, 0, 0, 1, 9, 5, 6, 1, 7}) out.writeShort(value);
            int nested = copies * (6 + 2 * values.length);
            out.writeInt(12 + length + 2 * handler.length + nested);
            out.writeShort(1);
            out.writeShort(1);
            out.writeInt(length);
            if (length > 0) {
                out.write(new byte[length - 1]);
                out.writeByte(177);
            }
            out.writeShort(handler.length / 4);
            for (int value : handler) out.writeShort(value);
            out.writeShort(copies);
            for (int i = 0; i < copies; i++) {
                out.writeShort(8);
                out.writeInt(2 * values.length);
                for (int value : values) out.writeShort(value);
            }
            out.writeShort(0);
        }
        System.out.println(name);
    }

    private void annotationCases(int version) throws IOException {
        for (String attr : new String[]{"RuntimeVisibleAnnotations", "RuntimeVisibleTypeAnnotations",
                                       "RuntimeInvisibleAnnotations", "RuntimeInvisibleTypeAnnotations"}) {
            if (version >= 17) {
                hierarchy("Record" + attr, 60, 32, 4, new int[0], new String[]{"Record", attr},
                          new int[]{1, 11, 9, 2, 12, 0, 2, 0, 12, 0, 2, 0}, new int[]{0});
            }
            attribute("Field" + attr, "I", 1, attr, 2, 0, 0);
            attribute("Method" + attr, "()V", 265, attr, 2, 0, 0);
            hierarchy("Class" + attr, 52, 32, 4, new int[0], new String[]{attr, attr},
                      new int[]{0}, new int[]{0});
        }
        hierarchy("LegacyAnnotations", 48, 32, 4, new int[0],
                  new String[]{"RuntimeVisibleAnnotations", "RuntimeVisibleAnnotations"},
                  new int[]{0}, new int[]{0});
        attribute("VisibleParameters", "()V", 265, "RuntimeVisibleParameterAnnotations", 2, 0);
        attribute("InvisibleParameters", "()V", 265, "RuntimeInvisibleParameterAnnotations", 2, 0);
        attribute("DefaultValue", "()I", 265, "AnnotationDefault", 2, 'I', 0, 10);
        attribute("EmptyParameters", "()V", 265, "MethodParameters", 1);
        codeWithAttributes("DuplicateTypeAnnotations", 52, 1, new int[0], "RuntimeVisibleTypeAnnotations", 2, 0);
    }

    private void codeCases() throws IOException {
        int[] none = {};
        member("ShortCodeAttribute", 32, true, 9, "run", "()V", 1, 1, 0, 12);
        member("LongCodeAttribute", 32, true, 9, "run", "()V", 1, 1, 0, 14);
        codeWithAttributes("LegacyStackMap", 49, 1, none, "StackMapTable", 2, 0);
        codeWithAttributes("DuplicateStackMap", 50, 1, none, "StackMapTable", 2, 0);
        code("EmptyCode", 0, none, "");
        code("LargeCode", 65536, none, "");
        code("EmptyRange", 2, new int[]{0, 0, 1, 0}, "");
        code("ReversedRange", 2, new int[]{1, 0, 0, 0}, "");
        code("LongRange", 2, new int[]{0, 3, 1, 0}, "");
        code("BadHandler", 2, new int[]{0, 1, 2, 0}, "");
        code("CatchText", 2, new int[]{0, 1, 1, 1}, "");
        code("CatchMissing", 2, new int[]{0, 1, 1, 100}, "");
        code("LineStart", 2, none, "LineNumberTable", 1, 2, 1);
        code("LineLength", 2, none, "LineNumberTable", 0, 1, 1);
        code("LineShort", 2, none, "LineNumberTable", 2, 1, 1);
        for (String table : new String[]{"LocalVariableTable", "LocalVariableTypeTable"}) {
            code(table + "Start", 2, none, table, 1, 2, 0, 9, 10, 0);
            code(table + "Span", 2, none, table, 1, 1, 2, 9, 10, 0);
            code(table + "Slot", 2, none, table, 1, 0, 1, 9, 10, 1);
            code(table + "Name", 2, none, table, 1, 0, 1, 2, 10, 0);
            code(table + "Type", 2, none, table, 1, 0, 1, 9, 2, 0);
            code(table + "Length", 2, none, table, 0, 0, 1, 9, 10, 0);
        }
        code("BadLocal", 2, none, "LocalVariableTable", 1, 0, 1, 9, 6, 0);
        code("WideLocal", 2, none, "LocalVariableTable", 1, 0, 1, 9, 11, 0);
        code("DuplicateLocal", 2, none, "LocalVariableTable", 2, 0, 1, 9, 10, 0, 0, 1, 9, 10, 0);
    }

    private void member(String name, int owner, boolean method, int flags, String member,
                        String descriptor, int copies, int codeCount, int locals) throws IOException {
        member(name, owner, method, flags, member, descriptor, copies, codeCount, locals, 13);
    }

    private void member(String name, int owner, boolean method, int flags, String member,
                        String descriptor, int copies, int codeCount, int locals,
                        int declaredLength) throws IOException {
        try (DataOutputStream out = new DataOutputStream(
                Files.newOutputStream(directory.resolve(name + ".class")))) {
            header(out, name, 52, 8);
            for (String value : new String[]{member, descriptor, "Code"}) {
                out.writeByte(1);
                out.writeUTF(value);
            }
            for (int value : new int[]{owner, 2, 4, 0}) out.writeShort(value);
            if (method) out.writeShort(0);
            out.writeShort(copies);
            for (int n = 0; n < copies; n++) {
                for (int value : new int[]{flags, 5, 6, codeCount}) out.writeShort(value);
                for (int i = 0; i < codeCount; i++) {
                    out.writeShort(7);
                    out.writeInt(declaredLength);
                    out.writeShort(0);
                    out.writeShort(locals);
                    out.writeInt(1);
                    out.writeByte(177);
                    out.writeInt(0);
                    for (int j = 13; j < declaredLength; j++) out.writeByte(0);
                }
            }
            if (!method) out.writeShort(0);
            out.writeShort(0);
        }
        System.out.println(name);
    }

    private void hierarchy(String name, int self, int parent, int... interfaces) throws IOException {
        try (DataOutputStream out = new DataOutputStream(
                Files.newOutputStream(directory.resolve(name + ".class")))) {
            header(out, name, 52, 5);
            out.writeShort(32);
            out.writeShort(self);
            out.writeShort(parent);
            out.writeShort(interfaces.length);
            for (int i : interfaces) out.writeShort(i);
            out.writeShort(0);
            out.writeInt(0);
        }
        System.out.println(name);
    }

    // Entries 6 and 8 deliberately denote the same interface via distinct constants.
    private void hierarchy(String name, int major, int flags, int parent, int[] interfaces,
                           String[] attributes, int[]... contents) throws IOException {
        try (DataOutputStream out = new DataOutputStream(
                Files.newOutputStream(directory.resolve(name + ".class")))) {
            header(out, name, major, 11 + attributes.length);
            int utfIndex = 5;
            for (String type : new String[] {"java/lang/Runnable", "java/lang/Runnable", "[I"}) {
                out.writeByte(1);
                out.writeUTF(type);
                out.writeByte(7);
                out.writeShort(utfIndex);
                utfIndex += 2;
            }
            for (String attr : attributes) {
                out.writeByte(1);
                out.writeUTF(attr);
            }
            out.writeShort(flags);
            out.writeShort(2);
            out.writeShort(parent);
            out.writeShort(interfaces.length);
            for (int index : interfaces) out.writeShort(index);
            out.writeShort(0);
            out.writeShort(0);
            out.writeShort(attributes.length);
            for (int i = 0; i < attributes.length; i++) {
                out.writeShort(11 + i);
                out.writeInt(2 * contents[i].length);
                for (int value : contents[i]) out.writeShort(value);
            }
        }
        System.out.println(name);
    }

    private void attribute(String name, String descriptor, int flags, String attribute,
                           int copies, int... bytes) throws IOException {
        boolean method = descriptor.startsWith("(");
        try (DataOutputStream out = new DataOutputStream(
                Files.newOutputStream(directory.resolve(name + ".class")))) {
            header(out, name, 52, 12);
            for (String text : new String[]{"value", descriptor, attribute, "[I"}) {
                out.writeByte(1);
                out.writeUTF(text);
            }
            out.writeByte(7); out.writeShort(8); // #9 int[]
            out.writeByte(3); out.writeInt(258); // #10 Integer
            out.writeByte(8); out.writeShort(5); // #11 String
            for (int word : new int[]{32, 2, 4, 0}) out.writeShort(word);
            if (method) out.writeShort(0);
            for (int word : new int[]{1, flags, 5, 6, copies}) out.writeShort(word);
            for (int i = 0; i < copies; i++) {
                out.writeShort(7);
                out.writeInt(bytes.length);
                for (int b : bytes) out.writeByte(b);
            }
            if (!method) out.writeShort(0);
            out.writeShort(0);
        }
        System.out.println(name);
    }

    private void memberAttributes() throws IOException {
        String cv = "ConstantValue";
        attribute("ConstantIndex", "I", 25, cv, 1, 0, 99);
        attribute("ConstantZero", "I", 25, cv, 1, 0, 0);
        attribute("ConstantLength", "I", 25, cv, 1, 0, 10, 0);
        attribute("DuplicateConstant", "I", 25, cv, 2, 0, 10);
        attribute("ConstantType", "I", 25, cv, 1, 0, 11);
        attribute("ConstantFloat", "F", 25, cv, 1, 0, 10);
        attribute("ConstantLong", "J", 25, cv, 1, 0, 10);
        attribute("ConstantDouble", "D", 25, cv, 1, 0, 10);
        attribute("ConstantObject", "Ljava/lang/Object;", 25, cv, 1, 0, 11);
        attribute("ConstantString", "Ljava/lang/String;", 25, cv, 1, 0, 10);
        attribute("ConstantArray", "[I", 25, cv, 1, 0, 10);
        attribute("NonFinal", "I", 9, cv, 1, 0, 11);
        attribute("StaticByte", "B", 9, cv, 1, 0, 10);
        attribute("StaticText", "Ljava/lang/String;", 9, cv, 1, 0, 11);
        attribute("Instance", "I", 1, cv, 1, 0, 11);
        attribute("ExceptionsLength", "()V", 265, "Exceptions", 1, 0, 0, 0, 4);
        attribute("ExceptionsShort", "()V", 265, "Exceptions", 1, 0, 1);
        attribute("ExceptionsIndex", "()V", 265, "Exceptions", 1, 0, 1, 0, 5);
        attribute("ExceptionsArray", "()V", 265, "Exceptions", 1, 0, 1, 0, 9);
        attribute("DuplicateExceptions", "()V", 265, "Exceptions", 2, 0, 0);
        attribute("ParametersLength", "()V", 265, "MethodParameters", 1, 0, 0);
        attribute("ParametersShort", "(I)V", 265, "MethodParameters", 1, 1);
        attribute("DuplicateParameters", "(I)V", 265, "MethodParameters", 2, 1, 0, 5, 0, 0);
        attribute("FieldSignatureIndex", "I", 1, "Signature", 1, 0, 2);
        attribute("FieldSignatureLength", "I", 1, "Signature", 1, 0, 6, 0);
        attribute("DuplicateFieldSignature", "I", 1, "Signature", 2, 0, 6);
        attribute("MethodSignatureIndex", "()V", 265, "Signature", 1, 0, 2);
        attribute("MethodSignatureLength", "()V", 265, "Signature", 1, 0, 6, 0);
        attribute("DuplicateMethodSignature", "()V", 265, "Signature", 2, 0, 6);
    }

    private void hierarchyCases(int version) throws IOException {
        int[] none = {};
        String[] empty = {};
        hierarchy("DuplicateSignature", 52, 32, 4, none, new String[]{"Signature", "Signature"}, new int[]{1}, new int[]{1});
        hierarchy("SignatureIndex", 52, 32, 4, none, new String[]{"Signature"}, new int[]{2});
        hierarchy("SignatureLength", 52, 32, 4, none, new String[]{"Signature"}, new int[]{1, 1});
        hierarchy("ArrayParent", 52, 32, 10, none, empty);
        hierarchy("ArrayInterface", 52, 32, 4, new int[]{10}, empty);
        hierarchy("WrongParent", 52, 0x600, 6, none, empty);
        hierarchy("SameInterface", 52, 32, 4, new int[]{6, 6}, empty);
        hierarchy("AliasInterface", 52, 32, 4, new int[]{6, 8}, empty);
        hierarchy("DuplicateSource", 52, 32, 4, none, new String[]{"SourceFile", "SourceFile"}, new int[]{1}, new int[]{1});
        hierarchy("SourceLength", 52, 32, 4, none, new String[]{"SourceFile"}, new int[]{1, 1});
        hierarchy("SourceIndex", 52, 32, 4, none, new String[]{"SourceFile"}, new int[]{2});
        hierarchy("DuplicateInner", 52, 32, 4, none, new String[]{"InnerClasses", "InnerClasses"}, new int[]{0}, new int[]{0});
        hierarchy("InnerLength", 52, 32, 4, none, new String[]{"InnerClasses"}, new int[]{0, 1});
        hierarchy("InnerIndex", 52, 32, 4, none, new String[]{"InnerClasses"}, new int[]{1, 1, 4, 3, 1});
        hierarchy("OuterIndex", 52, 32, 4, none, new String[]{"InnerClasses"}, new int[]{1, 2, 1, 3, 1});
        hierarchy("InnerName", 52, 32, 4, none, new String[]{"InnerClasses"}, new int[]{1, 4, 2, 4, 1});
        hierarchy("InnerSelf", 52, 32, 4, none, new String[]{"InnerClasses"}, new int[]{1, 2, 2, 3, 1});
        hierarchy("InnerTwice", 52, 32, 4, none, new String[]{"InnerClasses"}, new int[]{2, 2, 4, 3, 1, 2, 4, 3, 1});
        hierarchy("EnclosingLength", 52, 32, 4, none, new String[]{"EnclosingMethod"}, new int[]{4});
        hierarchy("EnclosingExtra", 52, 32, 4, none, new String[]{"EnclosingMethod"}, new int[]{4, 0, 0});
        hierarchy("EnclosingClass", 52, 32, 4, none, new String[]{"EnclosingMethod"}, new int[]{3, 0});
        hierarchy("EnclosingMethodIndex", 52, 32, 4, none, new String[]{"EnclosingMethod"}, new int[]{4, 2});
        hierarchy("DuplicateEnclosing", 52, 32, 4, none, new String[]{"EnclosingMethod", "EnclosingMethod"}, new int[]{4, 0}, new int[]{4, 0});
        if (version >= 11) {
            hierarchy("HostLength", 55, 32, 4, none, new String[]{"NestHost"}, new int[]{4, 4});
            hierarchy("HostIndex", 55, 32, 4, none, new String[]{"NestHost"}, new int[]{3});
            hierarchy("DuplicateHost", 55, 32, 4, none, new String[]{"NestHost", "NestHost"}, new int[]{4}, new int[]{4});
            hierarchy("MembersLength", 55, 32, 4, none, new String[]{"NestMembers"}, new int[]{0, 4});
            hierarchy("MembersIndex", 55, 32, 4, none, new String[]{"NestMembers"}, new int[]{1, 3});
            hierarchy("DuplicateMembers", 55, 32, 4, none, new String[]{"NestMembers", "NestMembers"}, new int[]{0}, new int[]{0});
            hierarchy("HostMembers", 55, 32, 4, none, new String[]{"NestHost", "NestMembers"}, new int[]{4}, new int[]{0});
            hierarchy("MembersHost", 55, 32, 4, none, new String[]{"NestMembers", "NestHost"}, new int[]{0}, new int[]{4});
        }
        if (version >= 17) {
            hierarchy("DuplicateRecord", 60, 32, 4, none, new String[]{"Record", "Record"}, new int[]{0}, new int[]{0});
            hierarchy("RecordLength", 60, 32, 4, none, new String[]{"Record"}, new int[]{0, 1});
            hierarchy("RecordName", 60, 32, 4, none, new String[]{"Record"}, new int[]{1, 2, 9, 0});
            hierarchy("RecordType", 60, 32, 4, none, new String[]{"Record"}, new int[]{1, 11, 2, 0});
            hierarchy("RecordDescriptor", 60, 32, 4, none, new String[]{"Record"}, new int[]{1, 11, 1, 0});
            hierarchy("RecordBadName", 60, 32, 4, none, new String[]{"Record"}, new int[]{1, 1, 9, 0});
            hierarchy("FinalSealed", 61, 48, 4, none, new String[]{"PermittedSubclasses"}, new int[]{1, 6});
            hierarchy("PermittedIndex", 61, 32, 4, none, new String[]{"PermittedSubclasses"}, new int[]{1, 3});
            hierarchy("PermittedLength", 61, 32, 4, none, new String[]{"PermittedSubclasses"}, new int[]{0, 6});
            hierarchy("DuplicatePermitted", 61, 32, 4, none, new String[]{"PermittedSubclasses", "PermittedSubclasses"}, new int[]{0}, new int[]{0});
        }
    }

    private void symbol(String name, int tag, String member, String descriptor, int kind) throws IOException {
        try (DataOutputStream out = new DataOutputStream(
                Files.newOutputStream(directory.resolve(name + ".class")))) {
            boolean single = tag == 7 || tag == 16;
            header(out, name, tag == 17 ? 55 : 52, single ? 7 : kind == 0 ? 9 : 10);
            out.writeByte(1);
            out.writeUTF(member);
            if (single) {
                out.writeByte(tag);
                out.writeShort(5);
            } else {
                out.writeByte(1);
                out.writeUTF(descriptor);
                out.writeByte(12);
                out.writeShort(5);
                out.writeShort(6);
                out.writeByte(tag);
                out.writeShort(tag == 17 || tag == 18 ? 0 : 4);
                out.writeShort(7);
                if (kind != 0) {
                    out.writeByte(15);
                    out.writeByte(kind);
                    out.writeShort(8);
                }
            }
            for (int value : new int[] {32, 2, 4, 0, 0, 0, 0}) out.writeShort(value);
        }
        System.out.println(name);
    }

    private void bootstrap(String name, int copies, int... words) throws IOException {
        try (DataOutputStream out = new DataOutputStream(
                Files.newOutputStream(directory.resolve(name + ".class")))) {
            header(out, name, 52, 12);
            out.writeByte(1);
            out.writeUTF("run");
            out.writeByte(1);
            out.writeUTF("()V");
            out.writeByte(12); // #7 NameAndType
            out.writeShort(5);
            out.writeShort(6);
            out.writeByte(18); // #8 InvokeDynamic
            out.writeShort(0);
            out.writeShort(7);
            out.writeByte(1);
            out.writeUTF("BootstrapMethods");
            out.writeByte(10); // #10 Methodref
            out.writeShort(2);
            out.writeShort(7);
            out.writeByte(15); // #11 REF_invokeStatic
            out.writeByte(6);
            out.writeShort(10);
            for (int value : new int[] {32, 2, 4, 0, 0, 0}) out.writeShort(value);
            out.writeShort(copies);
            for (int i = 0; i < copies; i++) {
                out.writeShort(9);
                out.writeInt(2 * words.length);
                for (int word : words) out.writeShort(word);
            }
        }
        System.out.println(name);
    }

    private void emit(String name, int major, int flags, int... entry) throws IOException {
        try (DataOutputStream out = new DataOutputStream(
                Files.newOutputStream(directory.resolve(name + ".class")))) {
            header(out, name, major, entry.length == 0 ? 5 : 6);
            for (int value : entry) out.writeByte(value);
            out.writeShort(flags);
            out.writeShort(2);
            out.writeShort(4);
            out.writeLong(0); // No interfaces, fields, methods or attributes.
        }
        System.out.println(name);
    }

    public static void main(String[] args) throws Exception {
        ClassFormatCases cases = new ClassFormatCases(Paths.get(args[0]));
        cases.memberAttributes();
        cases.hierarchyCases(Integer.parseInt(args[1]));
        cases.codeCases();
        cases.annotationCases(Integer.parseInt(args[1]));
        cases.symbol("DottedClass", 7, "java.lang.String", "", 0);
        if (Integer.parseInt(args[1]) >= 11) cases.symbol("EmptySegment", 7, "java//lang", "", 0);
        cases.symbol("VoidArray", 7, "[V", "", 0);
        cases.symbol("BadType", 16, "(V)V", "", 0);
        cases.symbol("FieldNameRef", 9, "bad/name", "I", 0);
        cases.symbol("FieldTypeRef", 9, "x", "V", 0);
        cases.symbol("MethodNameRef", 10, "bad.name", "()V", 0);
        cases.symbol("MethodTypeRef", 10, "x", "(V)V", 0);
        cases.symbol("MethodInitRef", 10, "<init>", "()I", 0);
        cases.symbol("MethodClinitRef", 10, "<clinit>", "()V", 0);
        cases.symbol("FieldMethodRef", 9, "x", "()V", 0);
        cases.symbol("MethodFieldRef", 10, "x", "I", 0);
        cases.symbol("InvokeType", 18, "x", "I", 0);
        cases.symbol("StaticInitHandle", 10, "<init>", "()V", 6);
        cases.symbol("WeirdMethod", 11, "<foo>", "()V", 0);
        cases.symbol("BadFieldType", 9, "x", "(V)V", 0);
        cases.symbol("BadMethodVoid", 10, "x", "V", 0);
        cases.symbol("FieldEmpty", 9, "x", "", 0);
        cases.symbol("InvalidClass", 7, "a/b;", "", 0);
        cases.symbol("EmptyClassName", 7, "", "", 0);
        cases.symbol("EmptyFieldName", 9, "", "I", 0);
        cases.symbol("EmptyMethodType", 16, "", "", 0);
        cases.symbol("NewHandle", 10, "x", "()V", 8);
        cases.member("FieldVisibility", 32, false, 3, "value", "I", 1, 0, 0);
        cases.member("FinalVolatile", 32, false, 0x50, "value", "I", 1, 0, 0);
        cases.member("InterfaceField", 0x600, false, 1, "value", "I", 1, 0, 0);
        cases.member("TransientField", 0x600, false, 0x99, "value", "I", 1, 0, 0);
        cases.member("BadFieldName", 32, false, 1, "a.b", "I", 1, 0, 0);
        cases.member("VoidField", 32, false, 1, "value", "V", 1, 0, 0);
        cases.member("ArrayField", 32, false, 1, "value", "[V", 1, 0, 0);
        cases.member("DuplicateField", 32, false, 1, "value", "I", 2, 0, 0);
        cases.member("MethodVisibility", 32, true, 3, "run", "()V", 1, 1, 1);
        cases.member("AbstractStatic", 32, true, 0x409, "run", "()V", 1, 0, 0);
        cases.member("InterfaceMethod", 0x600, true, 0x404, "run", "()V", 1, 0, 0);
        cases.member("StaticConstructor", 32, true, 9, "<init>", "()V", 1, 1, 1);
        cases.member("BadMethodName", 32, true, 1, "<run>", "()V", 1, 1, 1);
        cases.member("BadMethodType", 32, true, 1, "run", "(V)V", 1, 1, 1);
        cases.member("ConstructorType", 32, true, 1, "<init>", "()I", 1, 1, 1);
        cases.member("DuplicateMethod", 32, true, 1, "run", "()V", 2, 1, 1);
        cases.member("MissingCode", 32, true, 1, "run", "()V", 1, 0, 0);
        cases.member("DuplicateCode", 32, true, 1, "run", "()V", 1, 2, 1);
        cases.member("NativeCode", 32, true, 0x101, "run", "()V", 1, 1, 1);
        cases.member("FewLocals", 32, true, 1, "run", "(J[D)V", 1, 1, 3);
        cases.member("ManyParams", 32, true, 0x101, "run", "(" + new String(new char[128]).replace('\0', 'J') + ")V", 1, 0, 0);
        cases.member("BridgeConstructor", 32, true, 0x41, "<init>", "()V", 1, 1, 1);
        cases.member("PrivateAbstract", 32, true, 0x402, "run", "()V", 1, 0, 1);
        String array = new String(new char[256]).replace('\0', '[') + "I";
        cases.symbol("DeepClass", 7, array, "", 0);
        cases.symbol("DeepFieldRef", 9, "value", array, 0);
        cases.member("TooDeep", 32, false, 1, "value", array, 1, 0, 0);
        cases.member("DeepParameter", 32, true, 0x101, "run", "(" + array + ")V", 1, 0, 0);
        if (Integer.parseInt(args[1]) >= 11) {
            cases.member("BadClinit", 32, true, 0, "<clinit>", "()V", 1, 1, 1);
            cases.member("ClinitArgs", 32, true, 8, "<clinit>", "(I)V", 1, 1, 1);
            cases.member("IntfInit", 0x600, true, 1, "<init>", "()V", 1, 1, 1);
        }
        cases.hierarchy("BadSelf", 1, 4);
        cases.hierarchy("BadParent", 2, 1);
        cases.hierarchy("MissingParent", 2, 0);
        cases.hierarchy("BadInterface", 2, 4, 1);
        cases.bootstrap("MissingBootstrap", 0);
        cases.bootstrap("EmptyBootstrap", 1, 0);
        cases.bootstrap("WrongBootstrap", 1, 1, 3, 1, 2);
        cases.bootstrap("WrongArgument", 1, 1, 11, 1, 1);
        cases.bootstrap("MissingArgument", 1, 1, 11, 1, 99);
        cases.bootstrap("DuplicateBootstrap", 2, 1, 11, 1, 2);
        cases.bootstrap("LongBootstrap", 1, 1, 11, 1, 2, 0);
        cases.bootstrap("ShortBootstrap", 1, 1, 11, 1);
        cases.bootstrap("ShortMethods", 1, 2, 11, 0);
        cases.bootstrap("NoMethods", 1);
        cases.emit("EarlyHandle", 50, 32, 15, 1, 0, 2);
        cases.emit("EarlyMethodType", 50, 32, 16, 0, 1);
        cases.emit("EarlyInvokeDynamic", 50, 32, 18, 0, 0, 0, 2);
        cases.emit("EarlyDynamic", 52, 32, 17, 0, 0, 0, 2);
        cases.emit("EarlyModule", 52, 32, 19, 0, 1);
        cases.emit("EarlyPackage", 52, 32, 20, 0, 1);
        if (Integer.parseInt(args[1]) >= 11) {
            cases.emit("ModuleInClass", 53, 32, 19, 0, 1);
            cases.emit("PackageInClass", 53, 32, 20, 0, 1);
            cases.emit("DynamicIndex", 55, 32, 17, 0, 0, 0, 2);
            cases.symbol("DynamicType", 17, "value", "()V", 0);
            cases.symbol("DynamicName", 17, "bad/name", "I", 0);
        }
        cases.emit("ClassIndex", 52, 32, 7, 0, 99);
        cases.emit("StringIndex", 52, 32, 8, 0, 2);
        cases.emit("FieldOwner", 52, 32, 9, 0, 0, 0, 1);
        cases.emit("MethodIndex", 52, 32, 10, 0, 2, 0, 4);
        cases.emit("InterfaceOwner", 52, 32, 11, 0, 1, 0, 4);
        cases.emit("DescriptorIndex", 52, 32, 12, 0, 1, 0, 2);
        cases.emit("HandleKind", 52, 32, 15, 10, 0, 2);
        cases.emit("HandleIndex", 52, 32, 15, 1, 0, 99);
        cases.emit("HandleField", 52, 32, 15, 1, 0, 2);
        cases.emit("HandleMethod", 52, 32, 15, 5, 0, 2);
        cases.emit("HandleInterface", 52, 32, 15, 9, 0, 2);
        cases.emit("MethodTypeIndex", 52, 32, 16, 0, 2);
        cases.emit("InvokeDynamicIndex", 52, 32, 18, 0, 0, 0, 2);
        cases.emit("AbstractFinal", 52, 0x410);
        cases.emit("AnnotationClass", 52, 0x2000);
        cases.emit("ConcreteInterface", 50, 0x200);
        cases.emit("EnumInterface", 52, 0x4600);
        cases.emit("SuperInterface", 52, 0x620);
        cases.emit("OldFinalInterface", 49, 0x210);
    }
}
