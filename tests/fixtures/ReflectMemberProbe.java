import java.lang.reflect.AccessibleObject;
import java.lang.reflect.Constructor;
import java.lang.reflect.Executable;
import java.lang.reflect.Field;
import java.lang.reflect.Member;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;

public final class ReflectMemberProbe {
    public interface Reader<T> {
        T read();
    }

    public static final class Target implements Reader<String> {
        public static final int CONSTANT = 21;
        protected volatile long value;

        private Target() {}

        public Target(String... arguments) {}

        @Override public String read() {
            return "value";
        }

        public class Inner {
            public Target outer() {
                return Target.this;
            }
        }
    }

    public static class StrictTarget {
        public static strictfp double twice(double input) {
            return input + input;
        }
    }

    public static final class Manual implements Member {
        @Override public Class<?> getDeclaringClass() {
            return Manual.class;
        }

        @Override public String getName() {
            return "manual";
        }

        @Override public int getModifiers() {
            return Modifier.PROTECTED;
        }

        @Override public boolean isSynthetic() {
            return true;
        }
    }

    private static void describe(Member member) {
        System.out.println(member.getDeclaringClass().getSimpleName() + " " + member.getName()
                + " " + member.getModifiers() + " " + member.isSynthetic()
                + " " + (member instanceof Executable));
    }

    private static String interfaces(Class<?> type) {
        StringBuilder names = new StringBuilder();
        for (Class<?> iface : type.getInterfaces()) {
            if (names.length() != 0) {
                names.append(",");
            }
            names.append(iface.getSimpleName());
        }
        return names.toString();
    }

    public static void main(String[] args) throws Exception {
        Class<Member> type = Member.class;
        System.out.println("constants " + Member.PUBLIC + " " + Member.DECLARED + " "
                + type.getField("PUBLIC").getInt(null) + " "
                + type.getField("DECLARED").getInt(null) + " " + type.getDeclaredFields().length);
        System.out.println("hierarchy " + type.isInterface() + " " + (type.getSuperclass() == null)
                + " " + type.isAssignableFrom(Field.class) + " " + type.isAssignableFrom(Method.class)
                + " " + type.isAssignableFrom(Constructor.class) + " "
                + type.isAssignableFrom(AccessibleObject.class));
        System.out.println("interfaces " + interfaces(Field.class) + " " + interfaces(Executable.class)
                + " " + interfaces(Method.class).isEmpty() + " " + interfaces(Constructor.class).isEmpty());
        int abstractMethods = 0;
        Method[] methods = type.getDeclaredMethods();
        for (Method declaration : methods) {
            if ((declaration.getModifiers() & Modifier.ABSTRACT) != 0) {
                abstractMethods++;
            }
        }
        System.out.println("declared " + methods.length + " " + abstractMethods + " "
                + Executable.class.getDeclaredMethod("getDeclaringClass").getModifiers()
                + " " + Executable.class.getDeclaredMethod("isSynthetic").getModifiers()
                + " " + Field.class.getDeclaredMethod("isSynthetic").getModifiers());
        Member[] members = {
                Target.class.getField("CONSTANT"),
                Target.class.getDeclaredField("value"),
                Target.Inner.class.getDeclaredField("this$0"),
                Target.class.getDeclaredConstructor(),
                Target.class.getDeclaredConstructor(String[].class),
                Target.class.getDeclaredMethod("read"),
                new Manual()
        };
        for (Member member : members) {
            describe(type.cast(member));
        }
        for (Method method : Target.class.getDeclaredMethods()) {
            if (method.isBridge()) {
                describe(method);
            }
        }
    }
}
