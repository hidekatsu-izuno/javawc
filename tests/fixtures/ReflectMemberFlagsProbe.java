import java.io.InputStream;
import java.lang.reflect.AccessFlag;
import java.lang.reflect.Member;
import java.lang.reflect.Method;
import java.util.Set;

public final class ReflectMemberFlagsProbe {
    private static final class Loader extends ClassLoader {
        Class<?> define(byte[] bytes) {
            return defineClass(null, bytes, 0, bytes.length);
        }
    }

    private static void flags(String label, Member member) {
        try {
            Set<AccessFlag> flags = member.accessFlags();
            System.out.println(label + " " + flags);
            try {
                flags.add(AccessFlag.FINAL);
                System.out.println("mutable");
            } catch (UnsupportedOperationException expected) {
                System.out.println("immutable");
            }
        } catch (IllegalArgumentException | UnsupportedOperationException expected) {
            System.out.println(label + " " + expected.getClass().getSimpleName());
        }
    }

    public static void main(String[] args) throws Exception {
        flags("field", ReflectMemberProbe.Target.class.getDeclaredField("value"));
        flags("synthetic field", ReflectMemberProbe.Target.Inner.class.getDeclaredField("this$0"));
        flags("constructor", ReflectMemberProbe.Target.class.getConstructor(String[].class));
        flags("default", new ReflectMemberProbe.Manual());
        for (Method method : ReflectMemberProbe.Target.class.getDeclaredMethods()) {
            if (method.isBridge()) {
                flags("bridge", method);
            }
        }
        flags("strict", ReflectMemberProbe.StrictTarget.class.getMethod("twice", double.class));
        System.out.println("current strict locations " + AccessFlag.STRICT.locations());
        // Package the original Java 8 StrictTarget classfile under this resource name.
        try (InputStream stream = ReflectMemberFlagsProbe.class
                .getResourceAsStream("/reflect-member-strict.classdata")) {
            Class<?> loaded = new Loader().define(stream.readAllBytes());
            Member member = loaded.getMethod("twice", double.class);
            System.out.println("dynamic owner " + (member.getDeclaringClass() == loaded) + " "
                    + member.getName() + " " + member.getModifiers() + " " + member.isSynthetic());
            flags("dynamic strict", member);
        }
    }
}
