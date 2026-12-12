import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.lang.reflect.Method;
import java.util.Map;

public final class DeclaredMemberClassesProbe {
    public static class ArchiveBase {
        public static class Shared {}
        public static class BasePublic {}
        protected static class BaseProtected {}
    }

    public interface ArchiveContract { class FromInterface {} }
    public interface SubContract extends ArchiveContract { class Own {} }

    private static final class Loader extends ClassLoader {
        int retryLookups;
        boolean lateAvailable;

        @Override protected Class<?> findClass(String name) throws ClassNotFoundException {
            if (name.equals("MemberClassRetry$PrivateMember")) {
                retryLookups++;
                if (!lateAvailable) throw new ClassNotFoundException(name);
            }
            try (InputStream input = DeclaredMemberClassesProbe.class.getResourceAsStream("/" + name + ".bin")) {
                if (input == null) throw new ClassNotFoundException(name);
                ByteArrayOutputStream data = new ByteArrayOutputStream();
                byte[] buffer = new byte[4096];
                int count;
                while ((count = input.read(buffer)) != -1) data.write(buffer, 0, count);
                byte[] bytes = data.toByteArray();
                return defineClass(name, bytes, 0, bytes.length);
            } catch (java.io.IOException failure) {
                throw new ClassNotFoundException(name, failure);
            }
        }
    }

    private static int count;

    public static void initialized() { count++; }

    private static String names(Class<?>[] types) {
        StringBuilder result = new StringBuilder();
        for (Class<?> type : types) {
            if (result.length() != 0) result.append(',');
            result.append(type.getName());
        }
        return result.toString();
    }

    private static void unavailable(Class<?> type, boolean inherited) {
        try {
            if (inherited) type.getClasses();
            else type.getDeclaredClasses();
            throw new AssertionError("expected unresolved member");
        } catch (NoClassDefFoundError expected) {
            System.out.println("unavailable:" + expected.getMessage() + ":" + (expected.getCause() != null));
        }
    }

    public static void main(String[] args) throws Exception {
        Loader loader = new Loader();
        Class<?> outer = loader.loadClass("MemberClassFixture");
        Class<?>[] declared = outer.getDeclaredClasses();
        System.out.println("archive:" + names(ArchiveBase.class.getDeclaredClasses()));
        System.out.println("declared:" + names(declared));
        System.out.println("public:" + names(outer.getClasses()));
        System.out.println("interfaces:" + names(ArchiveContract.class.getDeclaredClasses())
                + ":" + names(SubContract.class.getClasses()));

        Class<?> cold = null;
        for (Class<?> member : declared) {
            if (member.getSimpleName().equals("Cold")) cold = member;
            if (member.getDeclaringClass() != outer) throw new AssertionError(member.getName());
        }
        if (cold == null) throw new AssertionError("cold member not found");
        Class<?> original = declared[0];
        declared[0] = null;
        System.out.println("fresh:" + (outer.getDeclaredClasses()[0] == original)
                + ":" + (cold == loader.loadClass(cold.getName())) + ":" + count);
        Class<?> other = new Loader().loadClass("MemberClassFixture");
        Class<?> otherMember = other.getDeclaredClasses()[0];
        System.out.println("loaders:" + (otherMember != original) + ":" + (otherMember.getDeclaringClass() == other));
        Class.forName(cold.getName(), true, loader);
        System.out.println("initialized:" + count);
        Method fromRuntime = outer.getDeclaredMethod("sees", Class.class);
        fromRuntime.setAccessible(true);
        System.out.println("cross-image:" + fromRuntime.invoke(null, ArchiveBase.BasePublic.class));

        System.out.println("empty:" + Object.class.getClasses().length + ":" + int.class.getDeclaredClasses().length
                + ":" + void.class.getClasses().length + ":" + outerArray().getDeclaredClasses().length);
        System.out.println("platform:" + names(Map.class.getClasses()));

        Class<?> retry = loader.loadClass("MemberClassRetry");
        unavailable(retry, true);
        unavailable(retry, false);
        loader.lateAvailable = true;
        Class<?> late = loader.loadClass("MemberClassRetry$PrivateMember");
        System.out.println("loaded:" + late.getName() + ":" + loader.retryLookups);
        unavailable(retry, false);
    }

    private static Class<?> outerArray() { return ArchiveBase[].class; }
}

class MemberClassFixture extends DeclaredMemberClassesProbe.ArchiveBase
        implements DeclaredMemberClassesProbe.ArchiveContract {
    static { DeclaredMemberClassesProbe.initialized(); }

    public static class Shared {}
    public static class Cold { static { DeclaredMemberClassesProbe.initialized(); } }
    static class PackageMember {}
    protected static class ProtectedMember {}
    private static class PrivateMember {}
    public class InstanceMember {}
    public interface Face {}

    public static boolean sees(Class<?> expected) {
        for (Class<?> member : DeclaredMemberClassesProbe.ArchiveBase.class.getDeclaredClasses()) {
            if (member == expected) return true;
        }
        return false;
    }
}

class MemberClassRetry { private static class PrivateMember {} }
