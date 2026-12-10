import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.lang.reflect.Array;
import java.lang.reflect.Modifier;
import java.util.Map;

public final class ClassModifiersProbe {
    static class PackageMember {}
    private static final class PrivateStatic {}
    protected abstract class ProtectedInner {}
    public interface Contract {}
    public @interface Mark {}
    public enum Choice { ONE }

    private static final class Loader extends ClassLoader {
        Class<?> definition(String name) throws Exception {
            try (InputStream input = ClassModifiersProbe.class.getResourceAsStream("/" + name + ".bin")) {
                ByteArrayOutputStream output = new ByteArrayOutputStream();
                byte[] buffer = new byte[512];
                for (int read; (read = input.read(buffer)) >= 0;) output.write(buffer, 0, read);
                byte[] bytes = output.toByteArray();
                return defineClass(name, bytes, 0, bytes.length);
            }
        }
    }

    private static void show(String label, Class<?> type) {
        int modifiers = type.getModifiers();
        System.out.println(label + " " + modifiers + " [" + Modifier.toString(modifiers) + "]");
    }

    private static void utility() throws Exception {
        int flags = Modifier.PUBLIC | Modifier.STATIC | Modifier.NATIVE | Modifier.FINAL;
        System.out.println("tests " + Modifier.isPublic(flags) + " " + Modifier.isPrivate(flags)
                + " " + Modifier.isProtected(flags) + " " + Modifier.isStatic(flags)
                + " " + Modifier.isFinal(flags) + " " + Modifier.isSynchronized(flags)
                + " " + Modifier.isVolatile(flags) + " " + Modifier.isTransient(flags)
                + " " + Modifier.isNative(flags) + " " + Modifier.isInterface(flags)
                + " " + Modifier.isAbstract(flags) + " " + Modifier.isStrict(flags));

        System.out.println("masks " + Modifier.classModifiers() + " " + Modifier.interfaceModifiers()
                + " " + Modifier.constructorModifiers() + " " + Modifier.methodModifiers()
                + " " + Modifier.fieldModifiers() + " " + Modifier.parameterModifiers());
        System.out.println("format [" + Modifier.toString(0) + "] ["
                + Modifier.toString(0x7000) + "] [" + Modifier.toString(-1) + "]");
        varConstants();
        varConstructor();
    }

    private static void varConstants() throws Exception {
        String[] names = {"PUBLIC", "PRIVATE", "PROTECTED", "STATIC", "FINAL",
                "SYNCHRONIZED", "VOLATILE", "TRANSIENT", "NATIVE", "INTERFACE", "ABSTRACT", "STRICT"};
        int bits = 0;
        for (String name : names) bits |= Modifier.class.getField(name).getInt(null);
        System.out.println("constants " + bits + " " + Modifier.class.getFields().length
                + " " + Modifier.class.getDeclaredFields().length + " "
                + Modifier.class.getDeclaredMethods().length);
    }

    private static void varConstructor() throws Exception {
        int access = Modifier.class.getDeclaredConstructor().getModifiers();
        Object instance = Modifier.isPublic(access) ? Modifier.class.getConstructor().newInstance() : null;
        System.out.println("constructor " + access + " " + (instance == null || instance.getClass() == Modifier.class));
    }

    public static void main(String[] args) throws Exception {
        utility();
        show("modifier", Modifier.class);
        show("class", ClassModifiersProbe.class);
        show("package", PackageModifiersTarget.class);
        show("package member", PackageMember.class);
        show("private static", PrivateStatic.class);
        show("protected inner", ProtectedInner.class);
        show("interface", Contract.class);
        show("annotation", Mark.class);
        show("enum", Choice.class);
        final class Local {}
        show("local", Local.class);
        show("anonymous", new Object() {}.getClass());
        show("primitive", long.class);
        show("void", void.class);
        show("primitive array", int[][].class);
        show("private array", PrivateStatic[][].class);
        show("protected array", ProtectedInner[].class);
        show("package array", PackageModifiersTarget[].class);
        show("interface array", Contract[].class);
        show("platform member", Map.Entry.class);
        System.out.println("reflective " + Class.class.getMethod("getModifiers").invoke(PrivateStatic.class));

        Loader first = new Loader();
        Class<?> outer = first.definition("LoadedModifiers");
        Class<?> member = first.definition("LoadedModifiers$Member");
        Class<?> local = first.definition("LoadedModifiers$1Local");
        Class<?> anonymous = first.definition("LoadedModifiers$1");
        show("defined", outer);
        show("defined member", member);
        show("defined local", local);
        show("defined anonymous", anonymous);
        show("defined member array", Array.newInstance(member, 0, 0).getClass());
        show("defined local array", Array.newInstance(local, 0).getClass());
    }
}

abstract class PackageModifiersTarget {}

class LoadedModifiers {
    private static final class Member {}

    static Object create() {
        final class Local {}
        new Local();
        return new Object() {};
    }
}
