import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class FinalOverrideProbe {
    private static final int PUBLIC = 1, PRIVATE = 2, PROTECTED = 4;
    private static final int STATIC = 8, FINAL = 16, NATIVE = 256;

    // Generate class files javac would reject at source level.
    private static byte[] bytes(String name, String parent, String contract,
            int access, String descriptor) {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        DataOutputStream out = new DataOutputStream(bytes);
        try {
            out.writeInt(0xcafebabe);
            out.writeShort(0);
            out.writeShort(52);
            out.writeShort(contract == null ? 7 : 9);
            type(out, name, 1);
            type(out, parent, 3);
            boolean isInterface = name.equals("p.BadInterface");
            boolean overridesObject = isInterface || name.equals("p.BadObject");
            utf8(out, overridesObject ? "notify" : "mark");
            utf8(out, descriptor);
            if (contract != null) {
                type(out, contract, 7);
            }
            out.writeShort(isInterface ? 0x0601 : 0x0021);
            out.writeShort(2);
            out.writeShort(4);
            out.writeShort(contract == null ? 0 : 1);
            if (contract != null) {
                out.writeShort(8);
            }
            out.writeShort(0);
            out.writeShort(access < 0 ? 0 : 1);
            if (access >= 0) {
                out.writeShort(isInterface ? 0x0401 : access | NATIVE);
                out.writeShort(5);
                out.writeShort(6);
                out.writeShort(0);
            }
            out.writeShort(0);
            return bytes.toByteArray();
        } catch (IOException e) {
            throw new AssertionError(e);
        }
    }

    private static void utf8(DataOutputStream out, String value) throws IOException {
        out.writeByte(1);
        out.writeUTF(value);
    }

    private static void type(DataOutputStream out, String name, int text) throws IOException {
        utf8(out, name.replace('.', '/'));
        out.writeByte(7);
        out.writeShort(text);
    }

    public static class LinkedParent {
        public final native Object mark();
    }

    private static final class Loader extends ClassLoader {
        Loader(ClassLoader parent) {
            super(parent);
        }

        Class<?> define(String name, String parent, String contract, int access, String descriptor) {
            byte[] data = bytes(name, parent, contract, access, descriptor);
            return defineClass(name, data, 0, data.length);
        }

        @Override
        protected Class<?> findClass(String name) throws ClassNotFoundException {
            System.out.println("lookup=" + name);
            return super.findClass(name);
        }
    }

    private static void expect(String label, Loader loader, String name, String parent,
            String contract, int access, String descriptor) {
        try {
            Class<?> defined = loader.define(name, parent, contract, access, descriptor);
            System.out.println(label + "=" + defined.getName());
        } catch (LinkageError e) {
            System.out.println(label + "=" + e.getClass().getSimpleName() + "|" + e.getMessage());
        }
    }

    public static void main(String[] args) {
        Loader isolated = new Loader(FinalOverrideProbe.class.getClassLoader());
        expect("objectFinal", isolated, "p.BadObject", "java.lang.Object", null, PUBLIC, "()V");
        expect("interfaceObjectFinal", isolated, "p.BadInterface", "java.lang.Object", null, PUBLIC, "()V");
        expect("linkedFinal", isolated, "p.LinkedChild", LinkedParent.class.getName(), null,
                PUBLIC, "()Ljava/lang/Object;");
        isolated.define("p.Public", "java.lang.Object", null, PUBLIC | FINAL, "()Ljava/lang/Object;");
        isolated.define("p.Protected", "java.lang.Object", null, PROTECTED | FINAL, "()Ljava/lang/Object;");
        isolated.define("p.Package", "java.lang.Object", null, FINAL, "()Ljava/lang/Object;");
        isolated.define("p.Private", "java.lang.Object", null, PRIVATE | FINAL, "()Ljava/lang/Object;");
        isolated.define("p.Static", "java.lang.Object", null, PUBLIC | STATIC | FINAL, "()Ljava/lang/Object;");
        isolated.define("q.Middle", "p.Package", null, -1, "()V");
        isolated.define("q.PublicMiddle", "p.Public", null, -1, "()V");
        isolated.define("q.NonInherited", "p.Package", null, PUBLIC, "()Ljava/lang/Object;");
        expect("public", isolated, "p.PublicChild", "p.Public", null, PUBLIC, "()Ljava/lang/Object;");
        expect("retry", isolated, "p.PublicChild", "p.Public", null, -1, "()Ljava/lang/Object;");
        expect("privateChild", isolated, "p.Hidden", "p.Public", null, PRIVATE, "()Ljava/lang/Object;");
        expect("inheritedPublic", isolated, "p.ChildTwo", "q.PublicMiddle", null, PROTECTED, "()Ljava/lang/Object;");
        expect("protected", isolated, "q.Child", "p.Protected", null, PUBLIC, "()Ljava/lang/Object;");
        expect("staticChild", isolated, "p.StaticChild", "p.Public", null, PUBLIC | STATIC, "()Ljava/lang/Object;");
        expect("staticTarget", isolated, "p.InstanceChild", "p.Static", null, PUBLIC, "()Ljava/lang/Object;");
        expect("hideStatic", isolated, "p.HideStatic", "p.Static", null, PUBLIC | STATIC, "()Ljava/lang/Object;");
        expect("packageSame", isolated, "p.Same", "p.Package", null, PUBLIC, "()Ljava/lang/Object;");
        expect("packageByGrandparent", isolated, "p.SameAgain", "q.Middle", null, PUBLIC, "()Ljava/lang/Object;");
        expect("packageViaMatchingMiddle", isolated, "p.SameThird", "q.NonInherited", null, PUBLIC, "()Ljava/lang/Object;");
        expect("otherPackage", isolated, "q.Other", "p.Package", null, PUBLIC, "()Ljava/lang/Object;");
        expect("privateTarget", isolated, "p.Other", "p.Private", null, PUBLIC, "()Ljava/lang/Object;");
        expect("differentResult", isolated, "p.Covariant", "p.Public", null, PUBLIC, "()Ljava/lang/String;");
        Loader foreign = new Loader(isolated);
        expect("otherLoader", foreign, "p.Independent", "p.Package", null, PUBLIC, "()Ljava/lang/Object;");
        expect("publicAcrossLoader", foreign, "p.Cross", "p.Public", null, PUBLIC, "()Ljava/lang/Object;");
        expect("missingInterface", isolated, "p.MissingInterface", "p.Public", "Missing", PUBLIC, "()Ljava/lang/Object;");
    }
}
